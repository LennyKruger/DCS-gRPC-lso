//! V/STOL grading by episodes (AV-8B NA on the LHA Tarawa): the production V/STOL grade since
//! `project-derived-v8` (user decision of 21 December 2026). `Track::finish` takes its grade,
//! points and reason; the report keeps the whole assessment (`vstol_assessment`) and, for
//! comparison, the former mean of the three gates plus the spot bonus (`VstolGateGrade`).
//! Points follow the grade, as in NAVAIR 00-80T-111 §16.7 (`_OK_` 5, `OK` 4, `(OK)` 3, `--` 2,
//! `WO` 1, `C` 0), with no spot bonus.
//!
//! The groove is graded by the CATOBAR episode engine (glideslope and lineup, peak, zone,
//! correction, convention table, worst episode), from the roll-out or the straight-in arrival
//! to abeam the spot, or to the start of the hover, the cross or the descent when one comes
//! first. Its lineup is measured from the approach axis the aircraft flew, offset to port or over
//! the stern on the tramline (`ApproachAxisChoice`, `project-derived-v9`), and its slope from the
//! one of that approach (`GrooveSlope`, `project-derived-v10`): over the stern the groove ends at
//! the ramp. The hover, the cross and the vertical descent found by `crate::vstol_phases`, or,
//! over the stern, the level flight over the deck, the hover over the spot and the vertical
//! descent, are then graded by the same engine on their own measures, in metres, and the touchdown
//! by three single readings. The worst of all decides. User decisions of 21 and 28 December 2026;
//! every value below is `PROJECT-DERIVED`, set equal to the CATOBAR one where one exists, and
//! waits for human flights.
//! No grading value is taken from NAVAIR 00-80T-111: its heights (300 to 350 ft groove, 120 ft
//! hover, 50 ft cross, eye 50 ft above the deck over the stern) are the references the deviations
//! are measured from, not tolerances.

use serde::Serialize;

use crate::data::{AirplaneInfo, CarrierInfo, CarrierRecovery, AV8B_PILOT_EYE_ABOVE_ORIGIN_M};
use crate::grading::{
    apply_dcs_waveoff_initiator, build_axis_episodes, classify_catobar_episodes, danger_cut_reason,
    grade_from_episode_set, is_amplitude_perfect, oscillation_detail, severity_word,
    trend_worsening_detail, ApproachZone, AxisObservation, CatobarGradingPolicy,
    CorrectionDeadlines, CutLimits, DeviationSizes, EpisodeSeverity, GradingAxis, GradingEpisode,
    PassGrade, PerfectLimits,
};
use crate::track::{
    lineup_angle_deg, replay_vstol_groove, slope_angle_deg, FinalCoverage, GateDeviations, Grading,
    GrooveEntryEvidence, ReplaySample, TrajectoryDeviation, GATE_QUARTER_NM,
    VSTOL_GROOVE_CEILING_FT,
};

/// Name of this grading, written in the report.
/// v2: the lineup reference is the axis flown, port or tramline.
/// v3: over the stern, the slope comes down to the ramp, and the level flight over the deck and the
/// hover over the spot are graded.
/// v4: the slope flown settles the axis of an aircraft that held neither.
/// v5: a final flown above 500 ft all the way is graded, `--` at best.
/// v6: the whole groove is graded whatever its height, a last turn finished above 600 ft is found,
/// and an unsteady hover, or one held away from its station, is graded.
pub const VSTOL_GRADING_POLICY: &str = "vstol-episodes-v6";

const FT: f64 = 0.3048;

/// Lowest altitude of the level groove that counts as on reference before the glide slope is
/// met: the bottom of the 300 to 350 ft groove of NAVAIR 00-80T-111 §6.3. The reference is the
/// manual's; letting the whole band down to it read as no deviation is `PROJECT-DERIVED`.
const GROOVE_FLOOR_FT: f64 = 300.0;

/// Height of the cross above the deck, NAVAIR 00-80T-111 §6.3 (reference, not a tolerance).
const CROSS_HEIGHT_ABOVE_DECK_FT: f64 = 50.0;

/// Height of the pilot's eye above the deck over the stern, at the ramp then over the spot,
/// NAVAIR 00-80T-111 §6.5.2.1 and §6.5.2.4 (reference, not a tolerance).
const EYE_HEIGHT_ABOVE_DECK_FT: f64 = crate::vstol_phases::MANUAL_EYE_HEIGHT_ABOVE_DECK_FT;

/// Groove episode engine: the CATOBAR production policy without the `RAMP` zone (the groove ends
/// abeam the spot, in the air), without the physical-touchdown cut (it ends before the deck) and
/// without AoA (decision 4). Sizes, deadlines, swing, Cut and `_OK_` limits are the CATOBAR
/// compiled values (decision 8): a separate constant, so that V/STOL can later move alone.
pub const GROOVE_POLICY: CatobarGradingPolicy = CatobarGradingPolicy {
    series_ends_at_physical_touchdown: false,
    ramp_distance_m: 0.0,
    glideslope_sizes: DeviationSizes::GLIDESLOPE,
    lineup_sizes: DeviationSizes::LINEUP,
    correction_deadlines: CorrectionDeadlines::COMPILED,
    cut: CutLimits::COMPILED,
    perfect: PerfectLimits::COMPILED,
    ..CatobarGradingPolicy::CONVENTION
};

/// Hover, cross and level flight episode engine. The pilot decides when to leave them, so
/// a deviation still there at the end of the phase was not corrected: it is not given the
/// benefit of the doubt of a touchdown. Five seconds to correct (`start`), a swing of one metre
/// for an oscillation. `PROJECT-DERIVED`.
const HOLD_PHASE_POLICY: CatobarGradingPolicy = CatobarGradingPolicy {
    touchdown_ends_correction_assessment: false,
    correction_deadlines: CorrectionDeadlines {
        start: 5.0,
        middle: 5.0,
        in_close: 3.0,
        ramp: 3.0,
    },
    oscillation_min_swing_deg: 1.0,
    ..GROOVE_POLICY
};

/// Descent episode engine: the descent ends at the contact, so a drift still open there had no
/// time left to be corrected (`in_close`, three seconds). `PROJECT-DERIVED`.
const DESCENT_POLICY: CatobarGradingPolicy = CatobarGradingPolicy {
    touchdown_ends_correction_assessment: true,
    ..HOLD_PHASE_POLICY
};

/// Sizes of the phase deviations, in metres, `PROJECT-DERIVED`.
pub const HOVER_HEIGHT_SIZES_M: DeviationSizes = DeviationSizes {
    small: 3.0,
    moderate: 6.0,
    gross: 12.0,
};
pub const HOVER_FORE_AFT_SIZES_M: DeviationSizes = DeviationSizes {
    small: 5.0,
    moderate: 10.0,
    gross: 20.0,
};
pub const HOVER_LATERAL_SIZES_M: DeviationSizes = DeviationSizes {
    small: 5.0,
    moderate: 10.0,
    gross: 15.0,
};
pub const CROSS_HEIGHT_SIZES_M: DeviationSizes = DeviationSizes {
    small: 3.0,
    moderate: 6.0,
    gross: 12.0,
};
pub const CROSS_FORE_AFT_SIZES_M: DeviationSizes = DeviationSizes {
    small: 5.0,
    moderate: 10.0,
    gross: 20.0,
};
pub const DESCENT_DRIFT_SIZES_M: DeviationSizes = DeviationSizes {
    small: 2.0,
    moderate: 4.0,
    gross: 8.0,
};

/// Touchdown readings, `PROJECT-DERIVED`: sink rate at the contact (m/s), drift over the deck at
/// the contact (m/s), distance from the spot (m, the steps of the spot letters A/B/C/D).
pub const CONTACT_SINK_RATE_SIZES_MPS: DeviationSizes = DeviationSizes {
    small: 2.0,
    moderate: 3.0,
    gross: 4.0,
};
pub const CONTACT_DRIFT_SIZES_MPS: DeviationSizes = DeviationSizes {
    small: 0.5,
    moderate: 1.0,
    gross: 2.0,
};
pub const SPOT_DISTANCE_SIZES_M: DeviationSizes = DeviationSizes {
    small: 1.0,
    moderate: 3.0,
    gross: 5.0,
};
/// A landing this hard is a Cut (decision 7). `PROJECT-DERIVED`, to be set on human flights.
pub const HARD_LANDING_CUT_SINK_RATE_MPS: f64 = 5.0;

/// Every V/STOL tolerance: the compiled ones above, or those of the `[grading.vstol]` tables of
/// `lso.toml`. What decides the phases (`crate::vstol_phases`), the approach axis and the
/// references of height and slope is compiled, and so are the deadlines, the Cut and the `_OK_`
/// limits of the groove.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VstolGradingPolicy {
    pub groove: CatobarGradingPolicy,
    /// Hover and cross, and over the stern level flight and hover over the spot.
    pub hold: CatobarGradingPolicy,
    pub descent: CatobarGradingPolicy,
    pub hover_height_m: DeviationSizes,
    pub hover_fore_aft_m: DeviationSizes,
    pub hover_lateral_m: DeviationSizes,
    pub cross_height_m: DeviationSizes,
    pub cross_fore_aft_m: DeviationSizes,
    pub descent_drift_m: DeviationSizes,
    pub contact_sink_rate_mps: DeviationSizes,
    pub contact_drift_mps: DeviationSizes,
    pub spot_distance_m: DeviationSizes,
    pub hard_landing_cut_mps: f64,
}

impl VstolGradingPolicy {
    pub const COMPILED: Self = Self {
        groove: GROOVE_POLICY,
        hold: HOLD_PHASE_POLICY,
        descent: DESCENT_POLICY,
        hover_height_m: HOVER_HEIGHT_SIZES_M,
        hover_fore_aft_m: HOVER_FORE_AFT_SIZES_M,
        hover_lateral_m: HOVER_LATERAL_SIZES_M,
        cross_height_m: CROSS_HEIGHT_SIZES_M,
        cross_fore_aft_m: CROSS_FORE_AFT_SIZES_M,
        descent_drift_m: DESCENT_DRIFT_SIZES_M,
        contact_sink_rate_mps: CONTACT_SINK_RATE_SIZES_MPS,
        contact_drift_mps: CONTACT_DRIFT_SIZES_MPS,
        spot_distance_m: SPOT_DISTANCE_SIZES_M,
        hard_landing_cut_mps: HARD_LANDING_CUT_SINK_RATE_MPS,
    };

    /// With the compiled settings this is exactly `COMPILED`.
    pub fn from_settings(settings: &crate::config::VstolSettings) -> Self {
        let correction_deadlines = CorrectionDeadlines {
            start: settings.corrections.hold_deadline_s,
            middle: settings.corrections.hold_deadline_s,
            in_close: settings.corrections.descent_deadline_s,
            ramp: settings.corrections.descent_deadline_s,
        };
        let oscillation_min_swing_deg = settings.corrections.oscillation_swing_m;
        Self {
            groove: CatobarGradingPolicy {
                glideslope_sizes: settings.glideslope.sizes(),
                lineup_sizes: settings.lineup.sizes(),
                ..GROOVE_POLICY
            },
            hold: CatobarGradingPolicy {
                correction_deadlines,
                oscillation_min_swing_deg,
                ..HOLD_PHASE_POLICY
            },
            descent: CatobarGradingPolicy {
                correction_deadlines,
                oscillation_min_swing_deg,
                ..DESCENT_POLICY
            },
            hover_height_m: settings.hover_height.sizes(),
            hover_fore_aft_m: settings.hover_fore_aft.sizes(),
            hover_lateral_m: settings.hover_lateral.sizes(),
            cross_height_m: settings.cross_height.sizes(),
            cross_fore_aft_m: settings.cross_fore_aft.sizes(),
            descent_drift_m: settings.descent_drift.sizes(),
            contact_sink_rate_mps: settings.touchdown_sink_rate.sizes(),
            contact_drift_mps: settings.touchdown_drift.sizes(),
            spot_distance_m: settings.spot_distance.sizes(),
            hard_landing_cut_mps: settings.cut.touchdown_sink_rate_mps,
        }
    }

    // Over the stern, the two phases take the sizes of the two they replace, so that the same
    // error reads the same on either approach: the heights those of the cross and of the hover
    // abeam, the distances from the tramline and from the spot those of the lateral position of
    // the hover abeam. No value of their own.
    fn level_height_m(&self) -> DeviationSizes {
        self.cross_height_m
    }
    fn level_lateral_m(&self) -> DeviationSizes {
        self.hover_lateral_m
    }
    fn spot_hover_height_m(&self) -> DeviationSizes {
        self.hover_height_m
    }
    fn spot_hover_drift_m(&self) -> DeviationSizes {
        self.hover_lateral_m
    }
}

/// The longest capture gap inside a graded phase: the 300 ms of a gate bracket and of the
/// groove coverage. `crate::vstol_phases` already drops a phase holding a gap over 1 s.
const MAX_PHASE_GAP_S: f64 = 0.3;

/// Where the approach axis is judged, in metres astern of abeam the spot. Outside 1/4 NM the two
/// axes read alike (0.85° apart at 3/4 NM, 2.6° at 1/4 NM) and an aided pilot may still be moving
/// to port after the "Ball" call. Inside 50 m the aircraft may already be crossing: NAVAIR
/// 00-80T-111 §6.3 allows an early cross from a 45° position off the spot by day, a 60° bearing by
/// night, 21 and 36 m astern on the port axis. `PROJECT-DERIVED`.
const AXIS_JUDGED_FROM_M: f64 = GATE_QUARTER_NM;
const AXIS_JUDGED_TO_M: f64 = 50.0;
/// A groove sample farther than this from an axis is not graded from it.
const GROOVE_MAX_LINEUP_DEG: f64 = 10.0;
/// An axis this far off at worst was not held: a gross lineup error as compiled, whatever
/// `lso.toml` calls gross, so that a tolerance never changes the approach read.
const AXIS_NOT_HELD_DEG: f64 = DeviationSizes::LINEUP.gross;

/// Whether a sample `x` metres astern of abeam the spot and `y` metres off an axis is graded
/// from that axis.
pub(crate) fn within_groove_lineup(y: f64, x: f64) -> bool {
    y.atan2(x).to_degrees().abs() <= GROOVE_MAX_LINEUP_DEG
}

/// Whether a sample `y` metres to starboard of the port axis says which axis was flown: where it
/// is judged, and graded from one axis at least.
fn judges_the_axis(x: f64, y: f64, tramline_starboard_of_port_axis_m: f64) -> bool {
    (AXIS_JUDGED_TO_M..=AXIS_JUDGED_FROM_M).contains(&x)
        && (within_groove_lineup(y, x)
            || within_groove_lineup(y - tramline_starboard_of_port_axis_m, x))
}

/// The larger of two signed angles, sign kept.
fn larger(kept: f64, angle: f64) -> f64 {
    if angle.abs() > kept.abs() {
        angle
    } else {
        kept
    }
}

/// The lateral reference of the V/STOL groove. NAVAIR 00-80T-111 knows both approaches: offset to
/// port one plane width from the deck edge (§6.3, §6.5.2, §6.6), or over the stern on the tramline
/// (§6.3, §6.5.2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApproachAxis {
    PortOffset,
    Tramline,
}

impl ApproachAxis {
    fn flown(self) -> &'static str {
        match self {
            ApproachAxis::PortOffset => "offset to port",
            ApproachAxis::Tramline => "over the stern on the tramline",
        }
    }
}

/// The axis the groove lineup is measured from, and why. LSO reads it from the trajectory flown:
/// it cannot know whether the pilot wears NVGs, so neither the night nor the ordered case decides,
/// and neither axis is penalised (user decision of 28 December 2026).
///
/// The axis kept is the one the aircraft strayed the least from between `judged_from_m` and
/// `judged_to_m`: the smallest worst lineup angle, computed as the grade computes it. The port
/// axis wins a tie, and stands when nothing was measured there. An aircraft that stayed between
/// the two, or changed axis late, is graded from the nearest one: there is no third reference.
/// Only when it held neither axis, a gross lineup error from both, does the slope decide
/// (`settled_by_slope`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ApproachAxisChoice {
    pub axis: ApproachAxis,
    /// `smallest_worst_lineup`, `nearest_slope_neither_axis_held`, or
    /// `port_by_default_nothing_measured_there`.
    pub basis: &'static str,
    pub reason: String,
    pub judged_from_m: f64,
    pub judged_to_m: f64,
    pub sample_count: usize,
    /// Worst lineup angle from each axis over that stretch (positive to starboard of it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worst_lineup_from_port_axis_deg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worst_lineup_from_tramline_deg: Option<f64>,
    /// Worst slope error from the slope of each approach over that stretch, up to the ramp
    /// (positive high). Only when neither axis was held.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worst_slope_from_port_deg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worst_slope_from_over_the_stern_deg: Option<f64>,
    /// How far the tramline approach is to starboard of the port axis, for the aircraft origin.
    /// The gates, `trajectory_deviations` and `datums` of the report stay measured from the port
    /// axis whatever the axis kept: subtract this to read them from the tramline.
    pub tramline_starboard_of_port_axis_m: f64,
}

impl ApproachAxisChoice {
    /// `positions`: metres astern of abeam the spot and metres to starboard of the port axis.
    pub fn from_positions(
        positions: impl IntoIterator<Item = (f64, f64)>,
        tramline_starboard_of_port_axis_m: f64,
    ) -> Self {
        let mut sample_count = 0;
        let mut worst: Option<(f64, f64)> = None;
        for (x, y) in positions {
            if !judges_the_axis(x, y, tramline_starboard_of_port_axis_m) {
                continue;
            }
            sample_count += 1;
            let (from_port, from_tramline) = worst.unwrap_or((0.0, 0.0));
            worst = Some((
                larger(from_port, lineup_angle_deg(y, x)),
                larger(
                    from_tramline,
                    lineup_angle_deg(y - tramline_starboard_of_port_axis_m, x),
                ),
            ));
        }
        let (axis, basis, reason) = match worst {
            Some((from_port, from_tramline)) => {
                let axis = if from_tramline.abs() < from_port.abs() {
                    ApproachAxis::Tramline
                } else {
                    ApproachAxis::PortOffset
                };
                (
                    axis,
                    "smallest_worst_lineup",
                    format!(
                        "Flown {}: from {AXIS_JUDGED_FROM_M:.0} to {AXIS_JUDGED_TO_M:.0} m \
                         astern of the spot, at most {:.1}° off the port axis and {:.1}° off the \
                         tramline.",
                        axis.flown(),
                        from_port.abs(),
                        from_tramline.abs()
                    ),
                )
            }
            None => (
                ApproachAxis::PortOffset,
                "port_by_default_nothing_measured_there",
                format!(
                    "Port axis by default: no groove sample within {GROOVE_MAX_LINEUP_DEG:.0}° of \
                     either axis from {AXIS_JUDGED_FROM_M:.0} to {AXIS_JUDGED_TO_M:.0} m astern of \
                     the spot."
                ),
            ),
        };
        Self {
            axis,
            basis,
            reason,
            judged_from_m: AXIS_JUDGED_FROM_M,
            judged_to_m: AXIS_JUDGED_TO_M,
            sample_count,
            worst_lineup_from_port_axis_deg: worst.map(|(from_port, _)| from_port),
            worst_lineup_from_tramline_deg: worst.map(|(_, from_tramline)| from_tramline),
            worst_slope_from_port_deg: None,
            worst_slope_from_over_the_stern_deg: None,
            tramline_starboard_of_port_axis_m,
        }
    }

    /// Lets the slope decide for an aircraft that held neither axis. A gross lineup error from
    /// both does not say which approach was flown, and the slopes are 5 m apart at the ramp: read
    /// from the wrong one, a pass that followed its own slope was a cut. `samples`: metres astern
    /// of abeam the spot, metres to starboard of the port axis, altitude of the aircraft origin.
    /// `PROJECT-DERIVED`, tried on simulated passes only.
    pub fn settled_by_slope(
        mut self,
        samples: impl IntoIterator<Item = (f64, f64, f64)>,
        reference: &VstolReference,
    ) -> Self {
        let (Some(from_port), Some(from_tramline)) = (
            self.worst_lineup_from_port_axis_deg,
            self.worst_lineup_from_tramline_deg,
        ) else {
            return self;
        };
        if from_port.abs().min(from_tramline.abs()) < AXIS_NOT_HELD_DEG {
            return self;
        }
        let (port, stern) = (reference.port_slope(), reference.over_the_stern_slope());
        let mut worst: Option<(f64, f64)> = None;
        for (x, y, alt) in samples {
            if x < stern.foot_astern_of_spot_m
                || !judges_the_axis(x, y, self.tramline_starboard_of_port_axis_m)
            {
                continue;
            }
            let (kept_port, kept_stern) = worst.unwrap_or((0.0, 0.0));
            worst = Some((
                larger(kept_port, slope_angle_deg(port.height_error_m(alt, x), x)),
                larger(kept_stern, slope_angle_deg(stern.height_error_m(alt, x), x)),
            ));
        }
        let Some((slope_port, slope_stern)) = worst else {
            return self;
        };
        self.axis = if slope_stern.abs() < slope_port.abs() {
            ApproachAxis::Tramline
        } else {
            ApproachAxis::PortOffset
        };
        self.basis = "nearest_slope_neither_axis_held";
        self.reason = format!(
            "Held neither axis: from {AXIS_JUDGED_FROM_M:.0} to {AXIS_JUDGED_TO_M:.0} m astern of \
             the spot, up to {:.1}° off the port axis and {:.1}° off the tramline. Read {}, whose \
             slope was the nearest: at most {:.1}° off the port slope and {:.1}° off the one over \
             the stern.",
            from_port.abs(),
            from_tramline.abs(),
            self.axis.flown(),
            slope_port.abs(),
            slope_stern.abs()
        );
        self.worst_slope_from_port_deg = Some(slope_port);
        self.worst_slope_from_over_the_stern_deg = Some(slope_stern);
        self
    }

    /// How far the axis kept is to starboard of the port axis.
    pub fn starboard_of_port_axis_m(&self) -> f64 {
        match self.axis {
            ApproachAxis::PortOffset => 0.0,
            ApproachAxis::Tramline => self.tramline_starboard_of_port_axis_m,
        }
    }

    pub fn over_the_stern(&self) -> bool {
        self.axis == ApproachAxis::Tramline
    }
}

/// Height reference of the groove, for the aircraft origin: a glide slope down to `foot_altitude_m`
/// at `foot_astern_of_spot_m`, level from there on. Between the lowest and the highest slope, and
/// in level flight at or above `floor_m` until the slope is met, no deviation is read; an aircraft
/// above the highest slope is high wherever it is.
///
/// Offset to port, one slope: 3 degrees to 120 ft abeam the spot (user decision of 21 December
/// 2026, reading NAVAIR 00-80T-111 §6.3: groove at 300 to 350 ft, then a 3° glide slope to abeam
/// the landing spot). Over the stern, to the pilot's eye 50 ft above the deck at the ramp
/// (§6.5.2.1), and two slopes because the sources disagree: 3 degrees in the manual, 3.5 degrees
/// for the ball of the DCS Tarawa. They are 12 m apart at 3/4 NM, 3.5 m at 1/4 NM and meet at the
/// ramp: a pilot who follows either one is on reference. The floor and the band are
/// `PROJECT-DERIVED`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GrooveSlope {
    pub reference: &'static str,
    pub foot_altitude_m: f64,
    pub foot_astern_of_spot_m: f64,
    pub lowest_deg: f64,
    pub highest_deg: f64,
    pub floor_m: f64,
}

impl GrooveSlope {
    fn at(&self, glide_slope_deg: f64, x: f64) -> f64 {
        self.foot_altitude_m
            + (x - self.foot_astern_of_spot_m).max(0.0) * glide_slope_deg.to_radians().tan()
    }

    /// Altitude above which the aircraft is high, `x` metres astern of abeam the spot.
    pub fn highest_m(&self, x: f64) -> f64 {
        self.at(self.highest_deg, x)
    }

    /// Height error in metres, positive high.
    pub fn height_error_m(&self, alt_m: f64, x: f64) -> f64 {
        let highest_m = self.highest_m(x);
        let lowest_m = self.at(self.lowest_deg, x).min(self.floor_m);
        if alt_m > highest_m {
            alt_m - highest_m
        } else if alt_m >= lowest_m {
            0.0
        } else {
            alt_m - lowest_m
        }
    }
}

/// One phase as `crate::vstol_phases` found it.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct PhaseWindow {
    pub start_time_dcs: f64,
    pub end_time_dcs: f64,
    #[serde(default)]
    pub end_basis: String,
    pub max_sample_gap_s: f64,
}

/// One sample of the V/STOL series, in the ship's frame, origin at the spot.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct PhaseSample {
    pub time_dcs: f64,
    pub altitude_msl_m: f64,
    pub height_above_deck_m: f64,
    pub forward_of_spot_m: f64,
    pub starboard_of_spot_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct ContactInput {
    pub sink_rate_mps: f64,
    pub drift_along_tramline_mps: f64,
    pub drift_across_tramline_mps: f64,
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct TouchdownInput {
    /// The touchdown position (the event, or the contact read from the deck).
    pub event: PhaseSample,
    pub contact_time_dcs: f64,
    #[serde(default)]
    pub before_contact: Option<ContactInput>,
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct AbsentPhaseInput {
    pub phase: String,
    pub reason: String,
}

/// What the grading reads of `vstol_phases`. Deserialized from the report block, live from its
/// serialization (`from_report`) and offline from the JSON (`lso grade-ab`), so both read the
/// same thing.
#[derive(Debug, Clone, PartialEq, Default, serde::Deserialize)]
pub struct PhaseInput {
    #[serde(default)]
    pub approach: Option<PhaseWindow>,
    #[serde(default)]
    pub hover_abeam: Option<PhaseWindow>,
    #[serde(default)]
    pub cross: Option<PhaseWindow>,
    #[serde(default)]
    pub level_over_deck: Option<PhaseWindow>,
    #[serde(default)]
    pub hover_over_spot: Option<PhaseWindow>,
    #[serde(default)]
    pub vertical_descent: Option<PhaseWindow>,
    #[serde(default)]
    pub touchdown: Option<TouchdownInput>,
    #[serde(default)]
    pub absent_phases: Vec<AbsentPhaseInput>,
    #[serde(default)]
    pub series: Vec<PhaseSample>,
}

impl PhaseInput {
    pub fn from_report(report: &crate::vstol_phases::VstolPhaseReport) -> Self {
        serde_json::to_value(report)
            .and_then(serde_json::from_value)
            .unwrap_or_default()
    }

    /// End of the groove when a hover, cross or descent began before abeam the spot. The level
    /// flight over the deck is not one of them: over the stern the groove ends at the ramp by
    /// itself (`replay_vstol_groove`), and on the port axis the ramp ends nothing.
    pub(crate) fn groove_end_time(&self) -> Option<f64> {
        let approach = self.approach.as_ref()?;
        match approach.end_basis.as_str() {
            "hover_start" | "cross_start" | "spot_hover_start" | "descent_start" => {
                Some(approach.end_time_dcs)
            }
            "level_start" => [
                &self.hover_abeam,
                &self.cross,
                &self.hover_over_spot,
                &self.vertical_descent,
            ]
            .into_iter()
            .flatten()
            .map(|phase| phase.start_time_dcs)
            .min_by(f64::total_cmp),
            _ => None,
        }
    }

    /// The phases graded on the approach flown, besides the vertical descent.
    fn holds(&self, over_the_stern: bool) -> [(&'static str, Option<&PhaseWindow>); 2] {
        if over_the_stern {
            [
                ("level_over_deck", self.level_over_deck.as_ref()),
                ("hover_over_spot", self.hover_over_spot.as_ref()),
            ]
        } else {
            [
                ("hover_abeam", self.hover_abeam.as_ref()),
                ("cross", self.cross.as_ref()),
            ]
        }
    }
}

/// Geometry of the pass that does not come from the report.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VstolReference {
    pub hover_altitude_m: f64,
    pub glide_slope_deg: f64,
    /// `starboard_of_spot_m` of an aircraft on the approach axis: where the hover is held.
    pub approach_axis_starboard_of_spot_m: f64,
    pub deck_altitude_m: f64,
    pub ramp_astern_of_spot_m: f64,
    pub ols_glide_slope_deg: f64,
    pub eye_above_origin_m: f64,
    pub eye_above_contact_plane_m: f64,
}

impl VstolReference {
    /// `None` for an arrested recovery. The approach axis is given for the aircraft origin; the
    /// series is measured at `AirplaneInfo::landing_reference`, so its lateral offset is taken
    /// in, whatever its value (a probable wrong axis is open in the roadmap, left untouched).
    pub fn for_pass(carrier: &CarrierInfo, plane: &AirplaneInfo) -> Option<Self> {
        let CarrierRecovery::Vstol {
            landing_point,
            approach_axis_port_m,
            target_altitude_ft,
            ramp_astern_of_spot_m,
            ols_glide_slope_deg,
        } = &carrier.recovery
        else {
            return None;
        };
        Some(Self {
            hover_altitude_m: target_altitude_ft * FT,
            glide_slope_deg: plane.glide_slope,
            approach_axis_starboard_of_spot_m: -approach_axis_port_m - landing_point.x
                + plane.landing_reference.x,
            deck_altitude_m: landing_point.y,
            ramp_astern_of_spot_m: *ramp_astern_of_spot_m,
            ols_glide_slope_deg: *ols_glide_slope_deg,
            eye_above_origin_m: AV8B_PILOT_EYE_ABOVE_ORIGIN_M,
            eye_above_contact_plane_m: AV8B_PILOT_EYE_ABOVE_ORIGIN_M - plane.landing_reference.y,
        })
    }

    /// Slope of the approach offset to port.
    pub fn port_slope(&self) -> GrooveSlope {
        GrooveSlope {
            reference: "to_120_ft_abeam_the_spot",
            foot_altitude_m: self.hover_altitude_m,
            foot_astern_of_spot_m: 0.0,
            lowest_deg: self.glide_slope_deg,
            highest_deg: self.glide_slope_deg,
            floor_m: GROOVE_FLOOR_FT * FT,
        }
    }

    /// Slope of the approach over the stern.
    pub fn over_the_stern_slope(&self) -> GrooveSlope {
        GrooveSlope {
            reference: "to_the_eye_50_ft_above_the_deck_at_the_ramp",
            foot_altitude_m: self.deck_altitude_m + EYE_HEIGHT_ABOVE_DECK_FT * FT
                - self.eye_above_origin_m,
            foot_astern_of_spot_m: self.ramp_astern_of_spot_m,
            lowest_deg: self.glide_slope_deg.min(self.ols_glide_slope_deg),
            highest_deg: self.glide_slope_deg.max(self.ols_glide_slope_deg),
            floor_m: GROOVE_FLOOR_FT * FT,
        }
    }

    /// How far to starboard of the port axis an aircraft flies the tramline: straight in to the
    /// spot, where the spot distance reads zero.
    pub fn tramline_starboard_of_port_axis_m(&self) -> f64 {
        -self.approach_axis_starboard_of_spot_m
    }
}

pub struct VstolGradingInput<'a> {
    pub grading: &'a Grading,
    pub dcs_grading: Option<&'a str>,
    /// The recorded approach samples (`datums`), in the approach frame.
    pub samples: Vec<ReplaySample>,
    pub reference: VstolReference,
    pub phases: Option<PhaseInput>,
    pub spot_distance_m: Option<f64>,
    /// A telemetry cause that makes the pass ungradable (`telemetry_gap`, `invalid_telemetry`,
    /// `buffer_limit`); the production `insufficient_gates` is not one here.
    pub blocking_cause: Option<&'static str>,
    /// `EffectiveConfig::vstol_policy` of the pass, or `VstolGradingPolicy::COMPILED`.
    pub policy: VstolGradingPolicy,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VstolGrooveSummary {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<GrooveEntryEvidence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time_dcs: Option<f64>,
    pub end_basis: &'static str,
    pub sample_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coverage: Option<FinalCoverage>,
    pub floor_ft: f64,
    pub ceiling_ft: f64,
    /// Flown above `ceiling_ft` all the way: graded on those samples, `--` at best.
    pub flown_above_ceiling: bool,
    /// The slope reference of the approach flown.
    pub slope: GrooveSlope,
}

/// A single touchdown measure, sized like an episode that ended with the pass: small `OK`,
/// moderate `(OK)`, gross `--`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TouchdownReading {
    pub measure: &'static str,
    pub value: f64,
    pub unit: &'static str,
    pub size: EpisodeSeverity,
    pub small: f64,
    pub moderate: f64,
    pub gross: f64,
}

impl TouchdownReading {
    fn new(measure: &'static str, value: f64, unit: &'static str, sizes: DeviationSizes) -> Self {
        Self {
            measure,
            value,
            unit,
            size: sizes.severity(value),
            small: sizes.small,
            moderate: sizes.moderate,
            gross: sizes.gross,
        }
    }

    fn grade(&self) -> PassGrade {
        match self.size {
            EpisodeSeverity::None | EpisodeSeverity::Small => PassGrade::Ok,
            EpisodeSeverity::Medium => PassGrade::OkParentheses,
            EpisodeSeverity::Large => PassGrade::NoGrade,
        }
    }

    fn words(&self) -> &'static str {
        match self.measure {
            "contact_sink_rate" => "posé trop dur",
            "contact_drift" => "dérive au posé",
            _ => "posé loin du spot",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VstolAssessment {
    pub policy: &'static str,
    pub verdict_effect: &'static str,
    pub grade: &'static str,
    /// `grade`, typed, for the production grade.
    #[serde(skip)]
    pub pass_grade: PassGrade,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<f64>,
    pub points_eligible: bool,
    pub reason: String,
    /// `graded`, or what kept the pass from points.
    pub cause: String,
    /// The lateral reference of the groove. Absent without a groove entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approach_axis: Option<ApproachAxisChoice>,
    pub groove: VstolGrooveSummary,
    /// Phases graded after the groove: `hover_abeam` and `cross`, or `level_over_deck` and
    /// `hover_over_spot` over the stern, then `vertical_descent`.
    pub graded_phases: Vec<&'static str>,
    pub episodes: Vec<GradingEpisode>,
    pub touchdown_readings: Vec<TouchdownReading>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_reason: Option<String>,
}

impl VstolAssessment {
    /// Whether part of the groove was measured, at whatever altitude it was flown.
    pub fn groove_measured(&self) -> bool {
        self.groove.sample_count > 0
    }

    /// Whether what kept the pass from points is that the pass itself was not observed well
    /// enough (groove, phases, contact or spot not measured), rather than its outcome or a
    /// telemetry cause the track already carries. `Track::finish` records it as
    /// `insufficient_coverage`; `cause` keeps the precise reason.
    pub fn lacks_coverage(&self) -> bool {
        !matches!(
            self.cause.as_str(),
            "graded"
                | "dcs_lso_waveoff"
                | "dcs_own_waveoff"
                | "go_around_initiator_unknown"
                | "outcome_unknown"
                | "no_recognised_approach"
                | "telemetry_gap"
                | "invalid_telemetry"
                | "buffer_limit"
        )
    }
}

/// The V/STOL grade up to `project-derived-v7`: mean of the three gate scores plus the spot
/// bonus (A 1.00, B 0.75, C 0.50, D 0), capped at 5.0, the grade read from the points.
/// Written beside the production grade for comparison; nothing reads it. `PROJECT-DERIVED`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct VstolGateGrade {
    pub policy: &'static str,
    pub verdict_effect: &'static str,
    /// Grade of the gates alone.
    pub approach_grade: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approach_points: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spot_bonus_points: Option<f64>,
    pub grade: &'static str,
    /// Before any rule that withholds points (incomplete telemetry, outcome unknown).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<f64>,
}

/// Name of the former gate grading, written in `VstolGateGrade`.
pub const VSTOL_GATE_GRADE_POLICY: &str = "gate-average-plus-spot-bonus-v7";

const fn rank(grade: PassGrade) -> u8 {
    match grade {
        PassGrade::Perfect => 0,
        PassGrade::Ok => 1,
        PassGrade::OkParentheses => 2,
        PassGrade::NoGrade => 3,
        _ => 4,
    }
}

/// Observations of one phase measure, from the samples of `window`.
fn phase_observations(
    series: &[PhaseSample],
    window: &PhaseWindow,
    zone: ApproachZone,
    sizes: DeviationSizes,
    error: impl Fn(&PhaseSample) -> f64,
    positive: &'static str,
    negative: &'static str,
) -> Vec<AxisObservation> {
    series
        .iter()
        .filter(|sample| {
            sample.time_dcs >= window.start_time_dcs && sample.time_dcs <= window.end_time_dcs
        })
        .map(|sample| {
            let value = error(sample);
            AxisObservation {
                time: sample.time_dcs,
                zone,
                value,
                normalized_error: value,
                severity: sizes.severity(value),
                classification: if value >= 0.0 { positive } else { negative },
            }
        })
        .collect()
}

/// Episodes of the phases of the approach flown, and the phases they come from.
fn phase_episodes(
    phases: &PhaseInput,
    reference: &VstolReference,
    over_the_stern: bool,
    policy: &VstolGradingPolicy,
) -> (Vec<GradingEpisode>, Vec<&'static str>) {
    let series = &phases.series;
    let mut episodes = Vec::new();
    let mut graded: Vec<&'static str> = phases
        .holds(over_the_stern)
        .into_iter()
        .filter_map(|(name, phase)| phase.map(|_| name))
        .collect();
    let mut add = |axis: GradingAxis, observations: Vec<AxisObservation>, engine| {
        episodes.extend(build_axis_episodes(axis, &observations, true, None, engine));
    };
    // Height error of the pilot's eye over the stern.
    let eye_height_error_m = |sample: &PhaseSample| {
        sample.height_above_deck_m + reference.eye_above_contact_plane_m
            - EYE_HEIGHT_ABOVE_DECK_FT * FT
    };
    if let Some(level) = phases.level_over_deck.as_ref().filter(|_| over_the_stern) {
        let zone = ApproachZone::Level;
        add(
            GradingAxis::LevelHeight,
            phase_observations(
                series,
                level,
                zone,
                policy.level_height_m(),
                eye_height_error_m,
                "high",
                "low",
            ),
            &policy.hold,
        );
        add(
            GradingAxis::LevelLateral,
            phase_observations(
                series,
                level,
                zone,
                policy.level_lateral_m(),
                |sample| sample.starboard_of_spot_m,
                "right",
                "left",
            ),
            &policy.hold,
        );
    }
    if let Some(hover) = phases.hover_over_spot.as_ref().filter(|_| over_the_stern) {
        let zone = ApproachZone::Hover;
        add(
            GradingAxis::SpotHoverHeight,
            phase_observations(
                series,
                hover,
                zone,
                policy.spot_hover_height_m(),
                eye_height_error_m,
                "high",
                "low",
            ),
            &policy.hold,
        );
        add(
            GradingAxis::SpotHoverDrift,
            phase_observations(
                series,
                hover,
                zone,
                policy.spot_hover_drift_m(),
                |sample| sample.forward_of_spot_m.hypot(sample.starboard_of_spot_m),
                "off_spot",
                "off_spot",
            ),
            &policy.hold,
        );
    }
    if let Some(hover) = phases.hover_abeam.as_ref().filter(|_| !over_the_stern) {
        let zone = ApproachZone::Hover;
        add(
            GradingAxis::HoverHeight,
            phase_observations(
                series,
                hover,
                zone,
                policy.hover_height_m,
                |sample| sample.altitude_msl_m - reference.hover_altitude_m,
                "high",
                "low",
            ),
            &policy.hold,
        );
        add(
            GradingAxis::HoverForeAft,
            phase_observations(
                series,
                hover,
                zone,
                policy.hover_fore_aft_m,
                |sample| sample.forward_of_spot_m,
                "forward",
                "aft",
            ),
            &policy.hold,
        );
        add(
            GradingAxis::HoverLateral,
            phase_observations(
                series,
                hover,
                zone,
                policy.hover_lateral_m,
                // Positive further to port than the approach axis, away from the ship.
                |sample| reference.approach_axis_starboard_of_spot_m - sample.starboard_of_spot_m,
                "wide",
                "close",
            ),
            &policy.hold,
        );
    }
    if let Some(cross) = phases.cross.as_ref().filter(|_| !over_the_stern) {
        let zone = ApproachZone::Cross;
        add(
            GradingAxis::CrossHeight,
            phase_observations(
                series,
                cross,
                zone,
                policy.cross_height_m,
                |sample| sample.height_above_deck_m - CROSS_HEIGHT_ABOVE_DECK_FT * FT,
                "high",
                "low",
            ),
            &policy.hold,
        );
        add(
            GradingAxis::CrossForeAft,
            phase_observations(
                series,
                cross,
                zone,
                policy.cross_fore_aft_m,
                |sample| sample.forward_of_spot_m,
                "forward",
                "aft",
            ),
            &policy.hold,
        );
    }
    if let (Some(descent), Some(touchdown)) = (&phases.vertical_descent, &phases.touchdown) {
        graded.push("vertical_descent");
        let landing = touchdown.event;
        add(
            GradingAxis::DescentDrift,
            phase_observations(
                series,
                descent,
                ApproachZone::Descent,
                policy.descent_drift_m,
                |sample| {
                    (sample.forward_of_spot_m - landing.forward_of_spot_m)
                        .hypot(sample.starboard_of_spot_m - landing.starboard_of_spot_m)
                },
                "off_spot",
                "off_spot",
            ),
            &policy.descent,
        );
    }
    (episodes, graded)
}

/// What keeps a recovered pass's final phases from points, if anything.
fn phase_coverage_problem(phases: &PhaseInput, over_the_stern: bool) -> Option<&'static str> {
    if phases
        .absent_phases
        .iter()
        .any(|absent| absent.reason == "capture_gap_inside_the_phase")
    {
        return Some("phase_hidden_by_a_capture_gap");
    }
    if phases
        .holds(over_the_stern)
        .into_iter()
        .filter_map(|(_, phase)| phase)
        .chain(&phases.vertical_descent)
        .any(|window| window.max_sample_gap_s > MAX_PHASE_GAP_S + 1.0e-6)
    {
        return Some("phase_capture_gap_over_300_ms");
    }
    None
}

/// Grade a V/STOL pass by episodes. Pure: the live recording and `lso grade-ab` call it with the
/// same inputs.
pub fn assess(input: VstolGradingInput<'_>) -> VstolAssessment {
    let VstolGradingInput {
        grading,
        dcs_grading,
        samples,
        reference,
        phases,
        spot_distance_m,
        blocking_cause,
        policy,
    } = input;
    let groove = replay_vstol_groove(
        samples,
        &reference,
        phases.as_ref().and_then(PhaseInput::groove_end_time),
    );
    let over_the_stern = groove
        .approach_axis
        .as_ref()
        .is_some_and(ApproachAxisChoice::over_the_stern);
    let series: &[TrajectoryDeviation] = &groove.series;
    let coverage = groove.coverage;
    let summary = VstolGrooveSummary {
        entry: groove.entry.clone(),
        end_time_dcs: groove.end_time_dcs,
        end_basis: groove.end_basis,
        sample_count: series.len(),
        coverage,
        floor_ft: GROOVE_FLOOR_FT,
        ceiling_ft: VSTOL_GROOVE_CEILING_FT,
        flown_above_ceiling: groove.above_ceiling,
        slope: groove.slope,
    };
    let mut assessment = VstolAssessment {
        policy: VSTOL_GRADING_POLICY,
        verdict_effect: "production_grade",
        grade: PassGrade::Incomplete.label(),
        pass_grade: PassGrade::Incomplete,
        points: None,
        points_eligible: false,
        reason: String::new(),
        cause: String::new(),
        approach_axis: groove.approach_axis.clone(),
        groove: summary,
        graded_phases: Vec::new(),
        episodes: Vec::new(),
        touchdown_readings: Vec::new(),
        cut_reason: None,
    };
    let mut finish = |grade: PassGrade, reason: String, problem: Option<String>| {
        assessment.grade = grade.label();
        assessment.pass_grade = grade;
        assessment.points_eligible = problem.is_none() && grade.points().is_some();
        assessment.points = grade.points().filter(|_| assessment.points_eligible);
        assessment.reason = reason;
        assessment.cause = problem.unwrap_or_else(|| "graded".to_string());
    };

    let groove_problem = if let Some(cause) = blocking_cause {
        Some(cause.to_string())
    } else if groove.entry.is_none() {
        Some("no_groove_entry".to_string())
    } else {
        match coverage {
            None => Some("no_groove_sample".to_string()),
            Some(coverage) if !coverage.covered => Some(format!("groove_{}", coverage.reason)),
            Some(_) => None,
        }
    };

    match grading {
        Grading::Unknown => {
            finish(
                PassGrade::Incomplete,
                "NC: no recognisable approach.".to_string(),
                Some("no_recognised_approach".to_string()),
            );
            return assessment;
        }
        Grading::WaveoffUnknown => {
            let grade = apply_dcs_waveoff_initiator(PassGrade::WaveoffUnknown, dcs_grading);
            let reason = crate::grading::dcs_waveoff_reason(grade)
                .unwrap_or("WO?: waveoff or go-around, initiator unknown.");
            let cause = match grade {
                PassGrade::Waveoff => "dcs_lso_waveoff",
                PassGrade::OwnWaveoff => "dcs_own_waveoff",
                _ => "go_around_initiator_unknown",
            };
            // As in CATOBAR: the cause names the waveoff when nothing else kept it from points.
            let problem =
                groove_problem.or_else(|| grade.points().is_none().then(|| cause.to_string()));
            finish(grade, reason.to_string(), problem);
            if assessment.cause == "graded" {
                assessment.cause = cause.to_string();
            }
            return assessment;
        }
        _ => {}
    }
    if groove.entry.is_none() {
        finish(
            PassGrade::Incomplete,
            "NC: no roll-out or straight-in groove entry.".to_string(),
            groove_problem,
        );
        return assessment;
    }
    // Nothing of the groove was measured (off the approach axis all the way): no grade can be read
    // from it, favourable or not.
    if series.is_empty() {
        finish(
            PassGrade::Incomplete,
            format!(
                "NC: no groove sample within {GROOVE_MAX_LINEUP_DEG:.0}° of the approach axis."
            ),
            groove_problem,
        );
        return assessment;
    }

    let mut episodes = classify_catobar_episodes(series, &[], None, false, &policy.groove);
    let cut = danger_cut_reason(&GateDeviations::default(), series, &policy.groove.cut);
    let recovered = matches!(grading, Grading::Recovered { .. });
    let mut problem = groove_problem;
    let mut readings = Vec::new();
    let mut hard_landing = None;
    if recovered {
        match &phases {
            Some(phases) => {
                let (phase_episodes, graded) =
                    phase_episodes(phases, &reference, over_the_stern, &policy);
                episodes.extend(phase_episodes);
                assessment.graded_phases = graded;
                if problem.is_none() {
                    problem = phase_coverage_problem(phases, over_the_stern).map(str::to_string);
                }
                let contact = phases
                    .touchdown
                    .as_ref()
                    .and_then(|touchdown| touchdown.before_contact);
                match contact {
                    Some(contact) => {
                        readings.push(TouchdownReading::new(
                            "contact_sink_rate",
                            contact.sink_rate_mps,
                            "m/s",
                            policy.contact_sink_rate_mps,
                        ));
                        // A rolling landing has no descent: its forward speed at the contact is
                        // the landing it is, not a drift (decision 5).
                        if phases.vertical_descent.is_some() {
                            readings.push(TouchdownReading::new(
                                "contact_drift",
                                contact
                                    .drift_along_tramline_mps
                                    .hypot(contact.drift_across_tramline_mps),
                                "m/s",
                                policy.contact_drift_mps,
                            ));
                        }
                        if contact.sink_rate_mps >= policy.hard_landing_cut_mps {
                            hard_landing = Some(format!(
                                "C: landed at {:.1} m/s of sink rate — a hard landing.",
                                contact.sink_rate_mps
                            ));
                        }
                    }
                    None => {
                        problem.get_or_insert_with(|| "contact_not_measured".to_string());
                    }
                }
            }
            None => {
                problem.get_or_insert_with(|| "no_phase_report".to_string());
            }
        }
        match spot_distance_m {
            Some(distance_m) => readings.push(TouchdownReading::new(
                "spot_distance",
                distance_m,
                "m",
                policy.spot_distance_m,
            )),
            None => {
                problem.get_or_insert_with(|| "spot_distance_not_measured".to_string());
            }
        }
    }
    episodes.sort_by(|left, right| left.started_at_dcs.total_cmp(&right.started_at_dcs));
    assessment.episodes = episodes;
    assessment.touchdown_readings = readings;

    let cut_reason = cut.or(hard_landing);
    if let Some(reason) = &cut_reason {
        assessment.cut_reason = Some(reason.clone());
        let reason = reason.clone();
        finish(PassGrade::Cut, reason, problem);
        return assessment;
    }

    let (mut grade, mut reason) = grade_from_episode_set(&assessment.episodes);
    if groove.above_ceiling {
        grade = PassGrade::NoGrade;
        let lowest_m = series
            .iter()
            .map(|sample| sample.alt_m)
            .fold(f64::INFINITY, f64::min);
        reason = format!(
            "{}: finale volée entièrement au-dessus de {VSTOL_GROOVE_CEILING_FT:.0} ft (au plus \
             bas {:.0} ft).",
            grade.label(),
            lowest_m / FT
        );
    }
    // The touchdown readings come last: a reading as bad as the worst episode decides.
    if let Some(worst) = assessment
        .touchdown_readings
        .iter()
        .filter(|reading| reading.size > EpisodeSeverity::Small)
        .max_by_key(|reading| rank(reading.grade()))
    {
        if rank(worst.grade()) >= rank(grade) {
            grade = worst.grade();
            reason = format!(
                "{}: {} ({:.1} {}), écart {}.",
                grade.label(),
                worst.words(),
                worst.value,
                worst.unit,
                severity_word(worst.size)
            );
        }
    }
    let scoring_episode = assessment
        .episodes
        .iter()
        .any(|episode| episode.affects_grade);
    let readings_clean = assessment
        .touchdown_readings
        .iter()
        .all(|reading| reading.size == EpisodeSeverity::None);
    if grade == PassGrade::Ok
        && recovered
        && !scoring_episode
        && readings_clean
        && is_amplitude_perfect(&GateDeviations::default(), series, &policy.groove.perfect)
        && trend_worsening_detail(series).is_none()
        && oscillation_detail(series, policy.groove.oscillation_min_swing_deg).is_none()
    {
        grade = PassGrade::Perfect;
        // Only the phases recognised are named: a rolling landing has neither hover nor cross.
        let mut flown = if over_the_stern {
            "groove over the stern".to_string()
        } else {
            "groove".to_string()
        };
        for (phase, words) in [
            ("hover_abeam", ", hover"),
            ("cross", ", cross"),
            ("level_over_deck", ", level flight over the deck"),
            ("hover_over_spot", ", hover over the spot"),
        ] {
            if assessment.graded_phases.contains(&phase) {
                flown.push_str(words);
            }
        }
        reason = format!("_OK_: {flown} and landing without any deviation, on the spot.");
    }
    match grading {
        Grading::TouchAndGo { .. } | Grading::Bolter => {
            if grade == PassGrade::Perfect {
                grade = PassGrade::Ok;
            }
            reason = format!("Groove only (left the deck): {reason}");
        }
        Grading::ApproachOnly => {
            reason = format!("Approach only (outcome unknown): {reason}");
            problem.get_or_insert_with(|| "outcome_unknown".to_string());
        }
        _ => {}
    }
    finish(grade, reason, problem);
    assessment
}

/// Zone of a groove sample, for the tests: the V/STOL groove has no `RAMP`.
#[cfg(test)]
pub(crate) fn groove_zone(distance_m: f64) -> ApproachZone {
    crate::grading::approach_zone(distance_m, GROOVE_POLICY.ramp_distance_m)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 27.24 m to the port axis, less 3.10 m to the spot and 3.43 m to the pilot reference.
    const TRAMLINE_M: f64 = 20.71;

    #[test]
    fn the_groove_has_no_ramp_zone() {
        assert_eq!(groove_zone(2_000.0), ApproachZone::Start);
        assert_eq!(groove_zone(700.0), ApproachZone::Middle);
        assert_eq!(groove_zone(100.0), ApproachZone::InClose);
        assert_eq!(groove_zone(3.0), ApproachZone::InClose);
    }

    #[test]
    fn the_level_groove_reads_no_deviation_down_to_300_ft() {
        let height_error =
            |alt_ft: f64, x: f64| tarawa().port_slope().height_error_m(alt_ft * FT, x);
        // At 3/4 NM the 3 degree slope towards 120 ft passes at 359 ft.
        assert_eq!(height_error(350.0, 1_389.0), 0.0);
        assert_eq!(height_error(300.0, 1_389.0), 0.0);
        assert!((height_error(290.0, 1_389.0) + 10.0 * FT).abs() < 1.0e-9);
        assert!(height_error(400.0, 1_389.0) > 12.0);
        // Under 300 ft, the slope alone is the reference.
        let on_slope_ft = 120.0 + 500.0 * 3.0_f64.to_radians().tan() / FT;
        assert!(height_error(on_slope_ft, 500.0).abs() < 1.0e-9);
        assert!(height_error(on_slope_ft - 20.0, 500.0) < -6.0);
    }

    fn tarawa() -> VstolReference {
        VstolReference::for_pass(
            CarrierInfo::by_type("LHA_Tarawa").unwrap(),
            AirplaneInfo::by_type("AV8BNA").unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn over_the_stern_both_published_slopes_are_on_reference_down_to_the_ramp() {
        let slope = tarawa().over_the_stern_slope();
        let ramp_m = 59.29;
        // Eye 50 ft above a deck at 19.95 m, 0.703 m above the aircraft origin.
        let at_the_ramp_m = 19.95 + 50.0 * FT - 0.703;
        assert!((slope.foot_altitude_m - at_the_ramp_m).abs() < 1.0e-9);
        assert_eq!((slope.lowest_deg, slope.highest_deg), (3.0, 3.5));
        let on = |deg: f64, x: f64| at_the_ramp_m + (x - ramp_m) * deg.to_radians().tan();
        for x in [ramp_m, 100.0, 463.0, 926.0, 1_389.0] {
            for deg in [3.0, 3.25, 3.5] {
                let error_m = slope.height_error_m(on(deg, x), x);
                assert!(error_m.abs() < 1.0e-9, "{deg} at {x}: {error_m}");
            }
            assert!((slope.height_error_m(on(3.5, x) + 2.0, x) - 2.0).abs() < 1.0e-9);
        }
        assert!((slope.height_error_m(on(3.0, 463.0) - 2.0, 463.0) + 2.0).abs() < 1.0e-9);
        // The level groove counts as on reference down to 300 ft, as on the port axis.
        assert_eq!(slope.height_error_m(300.0 * FT, 1_389.0), 0.0);
        // Aimed at 120 ft over the spot, the habit of the other approach: 5 m high at the ramp.
        let aimed_at_the_spot_m = 120.0 * FT + ramp_m * 3.0_f64.to_radians().tan();
        assert!((slope.height_error_m(aimed_at_the_spot_m, ramp_m) - 5.19).abs() < 0.01);
    }

    /// A straight run from 5 km to past abeam the spot at `alt_m`, at 20 Hz.
    fn straight_run(start_time: f64, alt_m: f64, speed_mps: f64) -> Vec<ReplaySample> {
        (0..)
            .map(|step| {
                let time = start_time + f64::from(step) * 0.05;
                (time, 5_000.0 - speed_mps * (time - start_time))
            })
            .take_while(|(_, x)| *x > -50.0)
            .map(|(time, x)| ReplaySample {
                time,
                x,
                y: 0.0,
                alt: alt_m,
                valid: true,
                skew_ms: 0.0,
                roll_deg: 0.0,
            })
            .collect()
    }

    #[test]
    fn a_first_pass_over_the_ship_does_not_stand_for_the_final() {
        // As the AI did: straight over the ship at 800 ft, then the final at 300 ft.
        let mut samples = straight_run(0.0, 800.0 * FT, 100.0);
        samples.extend(straight_run(200.0, 300.0 * FT, 60.0));
        let groove = replay_vstol_groove(samples, &tarawa(), None);
        let entry = groove.entry.expect("the final has a groove entry");
        assert_eq!(entry.trigger, "case_iii_straight_in_three_quarter_nm");
        assert!(entry.timestamp_dcs > 200.0, "{}", entry.timestamp_dcs);
        assert_eq!(groove.end_basis, "abeam_the_spot");
        assert!(groove.series.len() > 400, "{}", groove.series.len());
        assert!(groove
            .series
            .iter()
            .all(|sample| sample.timestamp_dcs > 200.0));

        // The first pass, low or high, then a downwind whose final was not recognised: the
        // aircraft flew away since, so nothing stands for the final.
        for alt_ft in [300.0, 800.0] {
            let mut samples = straight_run(0.0, alt_ft * FT, 100.0);
            assert!(replay_vstol_groove(samples.clone(), &tarawa(), None)
                .entry
                .is_some());
            samples.extend((0..200).map(|step| ReplaySample {
                time: 100.0 + f64::from(step) * 0.05,
                x: 10.0 + 3.5 * f64::from(step),
                y: -1_600.0,
                alt: 600.0 * FT,
                valid: true,
                skew_ms: 0.0,
                roll_deg: 0.0,
            }));
            let first_only = replay_vstol_groove(samples, &tarawa(), None);
            assert_eq!(first_only.end_basis, "no_groove_entry", "{alt_ft} ft");
            assert!(first_only.entry.is_none());
            assert!(first_only.approach_axis.is_none());
            assert!(first_only.series.is_empty() && first_only.coverage.is_none());
        }
    }

    #[test]
    fn without_a_sample_where_the_axis_is_judged_the_port_one_stands() {
        let choice = ApproachAxisChoice::from_positions([(1_000.0, 0.0)], TRAMLINE_M);
        assert_eq!(choice.axis, ApproachAxis::PortOffset);
        assert_eq!(choice.basis, "port_by_default_nothing_measured_there");
        assert_eq!(choice.sample_count, 0);
        assert_eq!(choice.worst_lineup_from_port_axis_deg, None);
    }

    #[test]
    fn a_sample_captured_twice_does_not_start_the_search_again() {
        let mut samples = straight_run(0.0, 300.0 * FT, 60.0);
        let whole = replay_vstol_groove(samples.clone(), &tarawa(), None);
        let middle = samples.iter().position(|sample| sample.x < 600.0).unwrap();
        samples.insert(middle, samples[middle]);
        let repeated = replay_vstol_groove(samples, &tarawa(), None);
        assert_eq!(repeated.series, whole.series);
        assert!(repeated.coverage.unwrap().covered);
    }

    #[test]
    fn only_what_was_not_captured_is_a_hole_in_the_groove() {
        let run = || straight_run(0.0, 300.0 * FT, 60.0);
        // Half a second more than 10 degrees off the axis, and half a second going back: the
        // samples are there, they are not graded.
        let mut wide = run();
        for sample in wide.iter_mut().filter(|sample| sample.x < 60.0) {
            sample.y = if sample.x > 30.0 { 15.0 } else { 0.0 };
        }
        let groove = replay_vstol_groove(wide, &tarawa(), None);
        let jump_s = groove
            .series
            .windows(2)
            .map(|pair| pair[1].timestamp_dcs - pair[0].timestamp_dcs)
            .fold(0.0, f64::max);
        assert!(jump_s > 0.3, "{jump_s}");
        assert!(groove.coverage.unwrap().covered);
        // The same half second never captured.
        let holed = run()
            .into_iter()
            .filter(|sample| !(30.0..60.0).contains(&sample.x));
        let coverage = replay_vstol_groove(holed, &tarawa(), None).coverage;
        assert_eq!(coverage.unwrap().reason, "capture_gap_over_300_ms");
        // Nor when they were captured but invalid.
        let mut invalid = run();
        for sample in &mut invalid {
            sample.valid = !(30.0..60.0).contains(&sample.x);
        }
        let coverage = replay_vstol_groove(invalid, &tarawa(), None).coverage;
        assert_eq!(coverage.unwrap().reason, "capture_gap_over_300_ms");
    }

    #[test]
    fn a_final_is_above_the_ceiling_unless_it_came_down_to_it() {
        let high = replay_vstol_groove(straight_run(0.0, 520.0 * FT, 60.0), &tarawa(), None);
        assert!(high.above_ceiling);
        assert_eq!(high.end_basis, "abeam_the_spot");
        assert!(high.series.len() > 400, "{}", high.series.len());
        assert!(high.coverage.unwrap().covered);

        // One sample below the ceiling is noise. Either way the whole groove is graded.
        let last_ones_low = |count: usize| {
            let mut samples = straight_run(0.0, 520.0 * FT, 60.0);
            let abeam = samples.iter().position(|sample| sample.x < 3.0).unwrap();
            for sample in &mut samples[abeam - count..] {
                sample.alt = 480.0 * FT;
            }
            replay_vstol_groove(samples, &tarawa(), None)
        };
        assert!(last_ones_low(1).above_ceiling);
        assert!(!last_ones_low(2).above_ceiling);
        assert_eq!(last_ones_low(2).series.len(), high.series.len());
    }

    #[test]
    fn over_the_stern_the_groove_ends_at_the_ramp_without_any_phase() {
        // As in an ACMI replay: no velocity, so no phase to end the groove.
        let run = |y: f64| {
            let mut samples = straight_run(0.0, 300.0 * FT, 60.0);
            for sample in &mut samples {
                sample.y = y;
            }
            replay_vstol_groove(samples, &tarawa(), None)
        };
        let stern = run(TRAMLINE_M);
        assert!(stern.approach_axis.unwrap().over_the_stern());
        assert_eq!(stern.end_basis, "ramp");
        assert_eq!(stern.slope, tarawa().over_the_stern_slope());
        let nearest_m = stern.series.last().unwrap().distance_m;
        assert!((59.29..62.3).contains(&nearest_m), "{nearest_m}");

        let port = run(0.0);
        assert_eq!(port.end_basis, "abeam_the_spot");
        assert_eq!(port.slope, tarawa().port_slope());
        assert!(port.series.last().unwrap().distance_m < 10.0);
    }

    #[test]
    fn the_level_flight_over_the_deck_does_not_end_the_groove_by_itself() {
        let window = |start: f64, end: f64, end_basis: &str| {
            Some(PhaseWindow {
                start_time_dcs: start,
                end_time_dcs: end,
                end_basis: end_basis.to_string(),
                max_sample_gap_s: 0.05,
            })
        };
        let over_the_deck = PhaseInput {
            approach: window(0.0, 100.0, "level_start"),
            level_over_deck: window(100.0, 108.0, "hover_start"),
            hover_over_spot: window(108.0, 111.0, "descent_start"),
            vertical_descent: window(111.0, 120.0, "contact"),
            ..PhaseInput::default()
        };
        assert_eq!(over_the_deck.groove_end_time(), Some(108.0));
        let abeam = PhaseInput {
            approach: window(0.0, 100.0, "hover_start"),
            ..PhaseInput::default()
        };
        assert_eq!(abeam.groove_end_time(), Some(100.0));
    }

    /// `y` at every metre from 1 389 to 3 m astern of abeam the spot.
    fn axis_of(y: impl Fn(f64) -> f64) -> ApproachAxisChoice {
        ApproachAxisChoice::from_positions(
            (3..=1_389).rev().map(|x| (f64::from(x), y(f64::from(x)))),
            TRAMLINE_M,
        )
    }

    #[test]
    fn the_tramline_offset_is_the_one_of_the_tarawa() {
        let reference = tarawa();
        assert!((reference.tramline_starboard_of_port_axis_m() - TRAMLINE_M).abs() < 1.0e-9);
    }

    #[test]
    fn the_axis_is_the_one_the_aircraft_strayed_the_least_from() {
        let port = axis_of(|_| 0.0);
        assert_eq!(port.axis, ApproachAxis::PortOffset);
        assert_eq!(port.starboard_of_port_axis_m(), 0.0);
        assert_eq!(port.worst_lineup_from_port_axis_deg, Some(0.0));
        assert!((port.worst_lineup_from_tramline_deg.unwrap() + 7.86).abs() < 0.01);

        let stern = axis_of(|_| TRAMLINE_M);
        assert_eq!(stern.axis, ApproachAxis::Tramline);
        assert_eq!(stern.starboard_of_port_axis_m(), TRAMLINE_M);
        assert_eq!(stern.basis, "smallest_worst_lineup");
        assert_eq!(stern.sample_count, 414);
        assert_eq!(
            stern.reason,
            "Flown over the stern on the tramline: from 463 to 50 m astern of the spot, at most \
             7.9° off the port axis and 0.0° off the tramline."
        );

        // Between the two, the nearest; in the exact middle, the port axis.
        assert_eq!(axis_of(|_| 10.0).axis, ApproachAxis::PortOffset);
        assert_eq!(axis_of(|_| 10.7).axis, ApproachAxis::Tramline);
        let middle = ApproachAxisChoice::from_positions([(200.0, 10.0)], 20.0);
        assert_eq!(middle.axis, ApproachAxis::PortOffset);
        // Outside of both, the nearest as well.
        assert_eq!(axis_of(|_| -15.0).axis, ApproachAxis::PortOffset);
        assert_eq!(axis_of(|_| 35.0).axis, ApproachAxis::Tramline);
    }

    /// Seen live with a DCS AI: a straight final that turned away to starboard, 600 m off both
    /// axes when it passed the stern, was said to be flown over the stern.
    #[test]
    fn an_aircraft_that_left_both_axes_flew_neither() {
        let turned_away = axis_of(|x| if x > 700.0 { 0.0 } else { 700.0 - x });
        assert_eq!(turned_away.axis, ApproachAxis::PortOffset);
        assert_eq!(turned_away.basis, "port_by_default_nothing_measured_there");
        assert_eq!(turned_away.sample_count, 0);
        assert_eq!(turned_away.worst_lineup_from_tramline_deg, None);
        assert_eq!(
            turned_away.reason,
            "Port axis by default: no groove sample within 10° of either axis from 463 to 50 m \
             astern of the spot."
        );
        // Turned away inside 1/4 NM: judged on what was flown before.
        let late = axis_of(|x| TRAMLINE_M + (200.0 - x).max(0.0));
        assert_eq!(late.axis, ApproachAxis::Tramline);
        assert!(late.worst_lineup_from_tramline_deg.unwrap() <= 10.0);
    }

    #[test]
    fn the_axis_is_judged_neither_far_out_nor_during_the_cross() {
        // On the tramline until 1/4 NM, on the port axis inside.
        let offset_after_the_ball = axis_of(|x| if x > 463.0 { TRAMLINE_M } else { 0.0 });
        assert_eq!(offset_after_the_ball.axis, ApproachAxis::PortOffset);
        assert_eq!(
            offset_after_the_ball.worst_lineup_from_port_axis_deg,
            Some(0.0)
        );
        // Over the spot already 20 m astern of it, after an early cross from 45 m.
        let early_cross = axis_of(|x| TRAMLINE_M * ((45.0 - x) / 25.0).clamp(0.0, 1.0));
        assert_eq!(early_cross.axis, ApproachAxis::PortOffset);
        assert_eq!(early_cross.worst_lineup_from_port_axis_deg, Some(0.0));
    }

    #[test]
    fn a_touchdown_reading_is_sized_like_an_episode_that_ended_with_the_pass() {
        let reading = |value| {
            TouchdownReading::new("spot_distance", value, "m", SPOT_DISTANCE_SIZES_M).grade()
        };
        assert_eq!(reading(0.5), PassGrade::Ok);
        assert_eq!(reading(2.0), PassGrade::Ok);
        assert_eq!(reading(4.0), PassGrade::OkParentheses);
        assert_eq!(reading(140.0), PassGrade::NoGrade);
    }
}
