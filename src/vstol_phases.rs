//! Continuous V/STOL recording in the ship's frame, from groove entry to touchdown, with a
//! phase detector and per-phase measurements.
//!
//! It measures what happens after the last distance gate: deceleration, hover abeam, cross and
//! vertical landing, or, over the stern, level flight over the deck, hover over the spot and
//! vertical landing. The V/STOL grading by episodes (`crate::vstol_grading`) grades the phases
//! it finds; this module grades nothing itself.
//!
//! Frame: the ship's deck axes, origin at the calibrated landing spot. The horizontal position
//! is the one of the aircraft reference that `Track::landed` already measures against the spot
//! (`AirplaneInfo::landing_reference`), so the last position agrees with `spot_distance_m` and
//! carries the same calibration. Everything comes from the raw ship position: the smoothed one
//! used for the approach geometry lags it by several metres on a moving ship.
//!
//! Every threshold is `PROJECT-DERIVED`, chosen on a simulated pass only
//! (`crate::vstol_simulation`) and serialised with the result. They locate phases; none of them
//! says whether a pass is good.

use std::collections::VecDeque;

use serde::Serialize;
use ultraviolet::DVec3;

use crate::data::{AirplaneInfo, CarrierInfo, CarrierRecovery, AV8B_PILOT_EYE_ABOVE_ORIGIN_M};
use crate::telemetry::{AlignmentMethod, TelemetrySample};
use crate::transform::Transform;
use crate::utils::m_to_ft;

/// Upper bound on the recorded series: ten minutes at 20 Hz. The oldest samples are evicted
/// first, because the hover and the landing are at the end.
const MAX_VSTOL_SAMPLES: usize = 12_000;
/// Latest samples kept for `VstolRecorder::holding_near_the_deck`, after the touchdown too:
/// 3 s at 20 Hz.
const RECENT_SAMPLES: usize = 60;
/// Ship displacement beyond which a ship velocity of exactly zero means "not delivered".
const SHIP_MOVED_M: f64 = 5.0;
/// Height of the level cross above the deck in NAVAIR 00-80T-111 section 6.3.
const MANUAL_CROSS_HEIGHT_ABOVE_DECK_FT: f64 = 50.0;
/// Height of the pilot's eye above the deck, over the stern: at the ramp (NAVAIR 00-80T-111
/// section 6.5.2.1), then over the touchdown zone (section 6.5.2.4).
pub const MANUAL_EYE_HEIGHT_ABOVE_DECK_FT: f64 = 50.0;
/// Touchdown established by the first accepted DCS `Land`/`RunwayTouch` event.
pub const TOUCHDOWN_SOURCE_DCS_EVENT: &str = "dcs_event";
/// Touchdown read from the series: DCS sent no event (`VstolRecorder::settled_contact`).
pub const TOUCHDOWN_SOURCE_SETTLED: &str = "settled_on_deck_without_dcs_event";
/// Contact dated where the aircraft reached the deck plane, before DCS let it fall through the
/// deck (AI AV-8Bs on the Tarawa, 21 December 2026: 44 to 53 m under it, put back on the deck 6
/// to 10 s later).
pub const CONTACT_BASIS_DECK_REACHED: &str = "deck_reached_before_falling_through_it";

/// Aircraft velocity minus ship velocity, along the deck axes. The deck landing line (tramline)
/// runs fore and aft, so `forward_mps` is along it and `starboard_mps` across it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DeckVelocity {
    pub forward_mps: f64,
    pub starboard_mps: f64,
    /// Positive when climbing relative to the deck.
    pub up_mps: f64,
}

impl DeckVelocity {
    fn horizontal_mps(self) -> f64 {
        self.forward_mps.hypot(self.starboard_mps)
    }
}

/// One observed aircraft/ship pair in the ship's frame. Nothing here is interpolated.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct VstolSample {
    pub time_dcs: f64,
    /// Altitude of the aircraft origin above the water, as DCS reports it.
    pub altitude_msl_m: f64,
    /// Height of the aircraft's ground-contact plane above the calibrated spot: zero on deck.
    pub height_above_deck_m: f64,
    /// Negative astern of the spot.
    pub forward_of_spot_m: f64,
    /// Negative to port of the spot.
    pub starboard_of_spot_m: f64,
    /// Absent when the source delivered no velocity (`relative_velocity_status`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relative_velocity: Option<DeckVelocity>,
    /// Aircraft heading minus ship heading, -180 to 180, positive nose to starboard.
    pub relative_heading_deg: f64,
    /// Horizontal speed of the aircraft in the world frame, for `touchdown_horizontal_speed_mps`
    /// when the touchdown is read from the series. Not serialized: the series is ship-relative.
    #[serde(skip)]
    pub world_horizontal_speed_mps: f64,
}

impl VstolSample {
    fn observe(
        carrier: &Transform,
        plane: &Transform,
        plane_info: &AirplaneInfo,
        landing_point: DVec3,
    ) -> Self {
        let to_deck = carrier.rotation.reversed();
        let reference = plane.position + plane_info.landing_reference.rotated_by(plane.rotation);
        let from_spot = (reference - carrier.position).rotated_by(to_deck) - landing_point;
        let velocity = (plane.velocity - carrier.velocity).rotated_by(to_deck);
        Self {
            time_dcs: plane.time,
            altitude_msl_m: plane.alt,
            height_above_deck_m: from_spot.y,
            forward_of_spot_m: from_spot.z,
            starboard_of_spot_m: from_spot.x,
            relative_velocity: Some(DeckVelocity {
                forward_mps: velocity.z,
                starboard_mps: velocity.x,
                up_mps: velocity.y,
            }),
            relative_heading_deg: (plane.heading - carrier.heading + 180.0).rem_euclid(360.0)
                - 180.0,
            world_horizontal_speed_mps: plane.velocity.x.hypot(plane.velocity.z),
        }
    }

    fn horizontal_mps(&self) -> Option<f64> {
        self.relative_velocity.map(DeckVelocity::horizontal_mps)
    }

    fn sink_rate_mps(&self) -> Option<f64> {
        self.relative_velocity.map(|velocity| -velocity.up_mps)
    }
}

/// Detection thresholds, all `PROJECT-DERIVED`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct VstolPhaseCriteria {
    pub source: &'static str,
    /// A capture gap longer than this breaks a sustained condition.
    pub max_sustained_gap_s: f64,
    /// A phase containing a longer capture gap is not reported.
    pub max_phase_gap_s: f64,
    /// The hover is held no farther astern of the spot than this (ahead of it, as far as
    /// `holding_max_distance_m`), and an early cross is flown within this distance of it...
    pub abeam_max_fore_aft_m: f64,
    /// ...and between these two distances to port of it. A hover farther to port counts when
    /// there is no other.
    pub abeam_min_port_m: f64,
    pub abeam_max_port_m: f64,
    /// The hover is recognised by a horizontal speed relative to the ship at or below this...
    pub hover_max_relative_speed_mps: f64,
    /// ...held this long. It starts at the slowest sample of that first stretch.
    pub hover_min_duration_s: f64,
    /// The cross is the movement to starboard faster than this that carries the aircraft
    /// through `abeam_min_port_m`.
    pub cross_min_starboard_speed_mps: f64,
    /// Slower for this long ends the cross, or separates it from the hover before it.
    pub cross_pause_min_duration_s: f64,
    /// Over the stern: the level flight over the deck starts at the last crossing of the ramp, no
    /// farther than this from the tramline, half way to the port approach axis...
    pub level_max_lateral_at_ramp_m: f64,
    /// ...and ends at the hover over the spot: the first stop over the deck, held at or below
    /// `hover_max_relative_speed_mps` for `hover_min_duration_s`. An aircraft that never stopped
    /// has its hover within this distance of the spot...
    pub spot_hover_max_distance_m: f64,
    /// ...and starts once the aircraft has all but stopped: a slow creep up to the spot is still
    /// level flight. Without such a sample, at the slowest one.
    pub spot_hover_arrival_speed_mps: f64,
    /// The vertical descent is flown within this distance of the touchdown point...
    pub descent_max_distance_m: f64,
    /// ...at or below this horizontal speed relative to the ship...
    pub descent_max_relative_speed_mps: f64,
    /// ...from at least this height above the deck.
    pub descent_min_height_m: f64,
    /// It has begun once the aircraft is this far below the highest point flown there. Its
    /// start is the last earlier sample sinking no faster than `descent_min_sink_rate_mps`.
    pub descent_height_drop_m: f64,
    pub descent_min_sink_rate_mps: f64,
    /// On deck before the touchdown event: at or below this height...
    pub settled_max_height_m: f64,
    /// ...with no more vertical speed than this, until the event.
    pub settled_max_vertical_speed_mps: f64,
    /// Without a DCS touchdown event, the aircraft has landed once its ground-contact plane has
    /// stayed within `settled_max_height_m` of the deck (above or below), inside a height band
    /// this high, `settled_min_duration_s` long, over the deck: no farther from the ship's
    /// centerline than `deck_max_lateral_from_centerline_m`. The band, not a rate between two
    /// samples, absorbs the 2 to 14 cm steps of an aircraft at rest in DCS positions (AI
    /// landings, 21 December 2026); a descent ending at `v` m/s dates the contact up to
    /// `band / v` early.
    pub settled_height_band_m: f64,
    pub settled_min_duration_s: f64,
    pub deck_max_lateral_from_centerline_m: f64,
    /// Before any outcome, an aircraft still holding near the deck is not leaving, however far
    /// from the spot it has drifted: no higher than `holding_max_height_m` above the deck, no
    /// farther than `holding_max_distance_m` from the spot horizontally, and either slow
    /// (horizontal speed relative to the ship, measured from the positions over
    /// `holding_speed_window_s`, at or below `holding_max_relative_speed_mps`) or getting closer
    /// to the spot over that window, at any speed: an AI AV-8B came back from 365 m to port
    /// of the ship at 59 m/s, reached in one sample, to land (21 December 2026).
    pub holding_max_relative_speed_mps: f64,
    pub holding_speed_window_s: f64,
    pub holding_max_height_m: f64,
    pub holding_max_distance_m: f64,
    /// The contact readings come from the fastest-sinking sample of this last stretch.
    pub contact_window_s: f64,
}

impl Default for VstolPhaseCriteria {
    fn default() -> Self {
        Self {
            source: "PROJECT-DERIVED",
            max_sustained_gap_s: 0.3,
            max_phase_gap_s: 1.0,
            abeam_max_fore_aft_m: 30.0,
            abeam_min_port_m: 10.0,
            abeam_max_port_m: 60.0,
            hover_max_relative_speed_mps: 2.0,
            hover_min_duration_s: 2.0,
            cross_min_starboard_speed_mps: 0.5,
            cross_pause_min_duration_s: 1.0,
            level_max_lateral_at_ramp_m: 10.0,
            spot_hover_max_distance_m: 30.0,
            spot_hover_arrival_speed_mps: 0.5,
            descent_max_distance_m: 10.0,
            descent_max_relative_speed_mps: 5.0,
            descent_min_height_m: 3.0,
            descent_height_drop_m: 1.0,
            descent_min_sink_rate_mps: 0.3,
            settled_max_height_m: 1.0,
            settled_max_vertical_speed_mps: 0.3,
            settled_height_band_m: 0.2,
            settled_min_duration_s: 2.0,
            // DCS Tarawa landing strip: 36 m wide (see `CarrierRecovery::Vstol`).
            deck_max_lateral_from_centerline_m: 18.0,
            holding_max_relative_speed_mps: 10.0,
            holding_speed_window_s: 1.0,
            holding_max_height_m: 60.0,
            holding_max_distance_m: 600.0,
            contact_window_s: 0.5,
        }
    }
}

impl VstolPhaseCriteria {
    /// Within `holding_max_height_m` of the deck and `holding_max_distance_m` of the spot.
    fn near_the_deck(&self, sample: &VstolSample) -> bool {
        sample.height_above_deck_m <= self.holding_max_height_m
            && sample.forward_of_spot_m.hypot(sample.starboard_of_spot_m)
                <= self.holding_max_distance_m
    }
}

/// Heights of NAVAIR 00-80T-111 sections 6.3 and 6.5.2, carried beside the measurements for
/// display only.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct VstolManualReferences {
    pub source: &'static str,
    pub usage: &'static str,
    pub hover_altitude_msl_ft: f64,
    pub cross_height_above_deck_ft: f64,
    /// Over the stern, from the ramp to the hover over the spot: height of the pilot's eye.
    pub over_the_stern_eye_height_above_deck_ft: f64,
}

/// What the phases over the stern need to know of the ship and the aircraft.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct VstolDeckGeometry {
    /// Stern edge of the flight deck, in metres astern of the spot.
    pub ramp_astern_of_spot_m: f64,
    /// Height of the pilot's eye above the ground-contact plane, wings and nose level.
    pub eye_above_contact_plane_m: f64,
}

impl VstolDeckGeometry {
    pub fn new(plane_info: &AirplaneInfo, ramp_astern_of_spot_m: f64) -> Self {
        Self {
            ramp_astern_of_spot_m,
            eye_above_contact_plane_m: AV8B_PILOT_EYE_ABOVE_ORIGIN_M
                - plane_info.landing_reference.y,
        }
    }
}

/// Mean, lowest and highest value over the samples of a phase.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ValueRange {
    pub mean: f64,
    pub min: f64,
    pub max: f64,
}

impl ValueRange {
    fn of(values: impl Iterator<Item = f64> + Clone) -> Self {
        Self {
            mean: values.clone().sum::<f64>() / values.clone().count().max(1) as f64,
            min: values.clone().fold(f64::INFINITY, f64::min),
            max: values.fold(f64::NEG_INFINITY, f64::max),
        }
    }

    fn extent(self) -> f64 {
        self.max - self.min
    }
}

/// Bounds of a phase. `*_basis` names the rule that placed each bound.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PhaseInterval {
    pub start_time_dcs: f64,
    pub end_time_dcs: f64,
    pub duration_s: f64,
    pub start_basis: &'static str,
    pub end_basis: &'static str,
    pub sample_count: usize,
    pub max_sample_gap_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct HoverSummary {
    #[serde(flatten)]
    pub interval: PhaseInterval,
    /// To compare with `manual_references.hover_altitude_msl_ft`.
    pub altitude_msl_ft: ValueRange,
    pub forward_of_spot_m: ValueRange,
    pub starboard_of_spot_m: ValueRange,
    /// Highest minus lowest fore-and-aft position.
    pub fore_aft_excursion_m: f64,
    pub lateral_excursion_m: f64,
    pub max_relative_horizontal_speed_mps: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CrossSummary {
    #[serde(flatten)]
    pub interval: PhaseInterval,
    /// To compare with `manual_references.cross_height_above_deck_ft`.
    pub height_above_deck_ft: ValueRange,
    pub altitude_msl_ft: ValueRange,
    /// Fore-and-aft position at the end minus at the start, positive forward.
    pub fore_aft_drift_m: f64,
    /// Highest minus lowest fore-and-aft position, including drift corrected before the end.
    pub fore_aft_excursion_m: f64,
    pub max_relative_horizontal_speed_mps: f64,
}

/// Level flight over the deck, from the ramp to the hover over the spot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LevelSummary {
    #[serde(flatten)]
    pub interval: PhaseInterval,
    /// To compare with `manual_references.over_the_stern_eye_height_above_deck_ft`.
    pub eye_height_above_deck_ft: ValueRange,
    /// Distance from the tramline, positive to starboard.
    pub starboard_of_tramline_m: ValueRange,
    pub max_relative_horizontal_speed_mps: f64,
}

/// Hover over the spot, before the vertical descent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SpotHoverSummary {
    #[serde(flatten)]
    pub interval: PhaseInterval,
    /// To compare with `manual_references.over_the_stern_eye_height_above_deck_ft`.
    pub eye_height_above_deck_ft: ValueRange,
    pub forward_of_spot_m: ValueRange,
    pub starboard_of_spot_m: ValueRange,
    pub distance_from_spot_m: ValueRange,
    pub max_relative_horizontal_speed_mps: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DescentSummary {
    #[serde(flatten)]
    pub interval: PhaseInterval,
    /// Time between the end of the cross and the start of the descent; absent without a cross.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold_before_descent_s: Option<f64>,
    pub start_height_above_deck_ft: f64,
    pub mean_sink_rate_mps: f64,
    pub max_sink_rate_mps: f64,
    /// Position at the last sample minus at the first.
    pub fore_aft_drift_m: f64,
    pub lateral_drift_m: f64,
}

/// Readings of one real sample just before the wheels took the weight.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ContactReading {
    pub time_dcs: f64,
    pub sink_rate_mps: f64,
    /// Along the tramline, positive forward.
    pub drift_along_tramline_mps: f64,
    /// Across the tramline, positive to starboard.
    pub drift_across_tramline_mps: f64,
    pub relative_heading_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TouchdownSummary {
    /// The pair carried by the first accepted DCS touchdown event.
    pub event: VstolSample,
    /// Horizontal speed relative to the ship at that event. `touchdown_horizontal_speed_mps`
    /// is the same reading in the world frame, where a vertical landing carries the ship's speed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relative_horizontal_speed_mps: Option<f64>,
    /// First sample settled on deck before the event, the sample where the aircraft reached the
    /// deck before falling through it, or the event itself.
    pub contact_time_dcs: f64,
    pub contact_basis: &'static str,
    /// Absent without a measured sample in the contact window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_contact: Option<ContactReading>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct AbsentPhase {
    pub phase: &'static str,
    pub reason: &'static str,
}

/// Phases found in a series. A phase that cannot be determined is absent and named in
/// `absent_phases` with the reason.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VstolPhases {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approach: Option<PhaseInterval>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hover_abeam: Option<HoverSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cross: Option<CrossSummary>,
    /// Over the stern, in place of the hover abeam and the cross.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_over_deck: Option<LevelSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hover_over_spot: Option<SpotHoverSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertical_descent: Option<DescentSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchdown: Option<TouchdownSummary>,
    pub absent_phases: Vec<AbsentPhase>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VstolPhaseReport {
    pub verdict_effect: &'static str,
    pub criteria: VstolPhaseCriteria,
    pub manual_references: VstolManualReferences,
    pub deck_geometry: VstolDeckGeometry,
    /// `measured`, or why every `relative_velocity` is absent.
    pub relative_velocity_status: &'static str,
    /// What established the touchdown: `dcs_event`, or `settled_on_deck_without_dcs_event` when
    /// DCS sent no touchdown event and the series showed the aircraft resting on the deck.
    /// Absent without a touchdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchdown_source: Option<&'static str>,
    /// The aircraft reached the deck, then fell through it. Absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck_fall_through: Option<DeckFallThrough>,
    #[serde(flatten)]
    pub phases: VstolPhases,
    pub series_capacity: usize,
    /// Oldest samples evicted because the series was full.
    pub series_truncated_samples: u64,
    /// Samples left out because their telemetry was invalid, or because one of their two
    /// positions had been extrapolated to line the clocks up.
    pub series_skipped_invalid_samples: u64,
    pub series_skipped_extrapolated_samples: u64,
    /// Largest aircraft/ship clock offset inside one recorded sample.
    pub series_max_skew_ms: f64,
    pub series: Vec<VstolSample>,
}

/// DCS let the aircraft fall through the deck after it reached it (AI AV-8Bs on the Tarawa,
/// 21 December 2026). The contact is dated where it reached the deck plane.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DeckFallThrough {
    pub deck_reached_time_dcs: f64,
    /// Lowest recorded height of the ground-contact plane under the deck (negative).
    pub lowest_height_above_deck_m: f64,
    /// When DCS put the aircraft back on the deck. Absent when a touchdown event came first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub put_back_time_dcs: Option<f64>,
}

/// A landing read from the series without a DCS event (`VstolRecorder::settled_contact`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettledContact {
    /// The first sample of the rest on the deck, or the sample where the aircraft reached the
    /// deck before falling through it.
    pub contact: VstolSample,
    /// Start of the rest on the deck.
    pub rest_start_time_dcs: f64,
    pub fall_through: Option<DeckFallThrough>,
}

/// Index of the sample where the aircraft reached the deck plane, when the samples before `end`
/// (exclusive) finish more than `settled_max_height_m` under the deck: the first sample at or
/// under the deck plane of the continuous stretch that leads to them, provided it lies within
/// `settled_max_height_m` of the deck. `None` otherwise, or when a capture gap hides the moment.
fn deck_reached_before_fall_through<S>(
    series: &S,
    end: usize,
    criteria: &VstolPhaseCriteria,
) -> Option<usize>
where
    S: std::ops::Index<usize, Output = VstolSample> + ?Sized,
{
    let last = end.checked_sub(1)?;
    if series[last].height_above_deck_m >= -criteria.settled_max_height_m {
        return None;
    }
    let mut first = last;
    while first > 0 {
        let previous = &series[first - 1];
        let gap_s = series[first].time_dcs - previous.time_dcs;
        if previous.height_above_deck_m > 0.0
            || gap_s <= 0.0
            || gap_s > criteria.max_sustained_gap_s
        {
            break;
        }
        first -= 1;
    }
    (series[first].height_above_deck_m >= -criteria.settled_max_height_m).then_some(first)
}

/// Collects the series during a V/STOL recovery. Constant work per sample; the phases are
/// looked for once, in `finish`.
#[derive(Debug)]
pub struct VstolRecorder {
    plane_info: &'static AirplaneInfo,
    landing_point: DVec3,
    hover_altitude_msl_ft: f64,
    deck_geometry: VstolDeckGeometry,
    /// Since groove entry. Before it, only a stay near the deck is kept (`observe`).
    recording: bool,
    series: VecDeque<VstolSample>,
    /// The latest samples, kept after the touchdown too.
    recent: VecDeque<VstolSample>,
    truncated: u64,
    skipped_invalid: u64,
    skipped_extrapolated: u64,
    max_skew_ms: f64,
    touchdown: Option<VstolSample>,
    touchdown_source: Option<&'static str>,
    deck_fall_through: Option<DeckFallThrough>,
    /// The touchdown event carried an aircraft velocity of exactly zero, or a ship one.
    touchdown_zero_velocity: bool,
    aircraft_velocity_seen: bool,
    carrier_velocity_seen: bool,
    first_carrier_position: Option<DVec3>,
    ship_moved: bool,
}

impl VstolRecorder {
    /// `None` for an arrested recovery.
    pub fn new(carrier_info: &CarrierInfo, plane_info: &'static AirplaneInfo) -> Option<Self> {
        let CarrierRecovery::Vstol {
            landing_point,
            target_altitude_ft,
            ramp_astern_of_spot_m,
            ..
        } = &carrier_info.recovery
        else {
            return None;
        };
        Some(Self {
            plane_info,
            landing_point: *landing_point,
            hover_altitude_msl_ft: *target_altitude_ft,
            deck_geometry: VstolDeckGeometry::new(plane_info, *ramp_astern_of_spot_m),
            recording: false,
            series: VecDeque::new(),
            recent: VecDeque::with_capacity(RECENT_SAMPLES),
            truncated: 0,
            skipped_invalid: 0,
            skipped_extrapolated: 0,
            max_skew_ms: 0.0,
            touchdown: None,
            touchdown_source: None,
            deck_fall_through: None,
            touchdown_zero_velocity: false,
            aircraft_velocity_seen: false,
            carrier_velocity_seen: false,
            first_carrier_position: None,
            ship_moved: false,
        })
    }

    /// Start the series at groove entry, with the sample that entered it.
    pub fn enter_groove(&mut self, sample: &TelemetrySample) {
        self.recording = true;
        self.observe(sample);
    }

    /// The buffered source can deliver a sample captured before the touchdown after the event
    /// itself, so the capture time decides, not the order of arrival.
    ///
    /// Before groove entry, only a stay near the deck is recorded, and forgotten when the aircraft
    /// leaves it: the live groove starts below 300 ft on the approach axis, so an aircraft whose
    /// final stayed above has its hover, its descent and its contact measured from here.
    pub fn observe(&mut self, sample: &TelemetrySample) {
        if sample.is_valid()
            && sample.method == AlignmentMethod::Direct
            && self
                .recent
                .back()
                .is_none_or(|last| sample.plane.time > last.time_dcs)
        {
            if self.recent.len() == RECENT_SAMPLES {
                self.recent.pop_front();
            }
            self.recent.push_back(VstolSample::observe(
                &sample.carrier,
                &sample.plane,
                self.plane_info,
                self.landing_point,
            ));
        }
        if !self.recording && self.touchdown.is_none() && !self.near_the_deck() {
            self.series.clear();
            (
                self.truncated,
                self.skipped_invalid,
                self.skipped_extrapolated,
            ) = (0, 0, 0);
            self.max_skew_ms = 0.0;
            return;
        }
        let after_touchdown = self
            .touchdown
            .is_some_and(|touchdown| sample.plane.time > touchdown.time_dcs);
        if after_touchdown {
            return;
        }
        if !sample.is_valid() {
            self.skipped_invalid += 1;
            return;
        }
        if sample.method != AlignmentMethod::Direct {
            self.skipped_extrapolated += 1;
            return;
        }
        if self
            .series
            .back()
            .is_some_and(|last| sample.plane.time <= last.time_dcs)
        {
            return;
        }
        self.observe_sources(&sample.carrier, &sample.plane);
        self.max_skew_ms = self.max_skew_ms.max(sample.skew_ms);
        if self.series.len() == MAX_VSTOL_SAMPLES {
            self.series.pop_front();
            self.truncated += 1;
        }
        self.series.push_back(VstolSample::observe(
            &sample.carrier,
            &sample.plane,
            self.plane_info,
            self.landing_point,
        ));
    }

    /// Keep the pair of the first accepted touchdown event.
    pub fn touchdown(&mut self, carrier: &Transform, plane: &Transform) {
        self.touchdown_source = Some(TOUCHDOWN_SOURCE_DCS_EVENT);
        self.observe_sources(carrier, plane);
        self.touchdown_zero_velocity =
            plane.velocity == DVec3::zero() || carrier.velocity == DVec3::zero();
        self.touchdown = Some(VstolSample::observe(
            carrier,
            plane,
            self.plane_info,
            self.landing_point,
        ));
    }

    /// The landing DCS did not report, once the stretch ending with the newest sample shows the
    /// aircraft resting on the deck for `settled_min_duration_s`; its contact is the first
    /// sample of that rest, or, when DCS let the aircraft fall through the deck and put it back
    /// on it, the sample where it reached the deck. `None` before the series starts, after a
    /// touchdown, or while the rest is not shown. Reads positions only, so it also works without
    /// velocities. Each sample of the rest follows the one before it within
    /// `max_sustained_gap_s`.
    pub fn settled_contact(&self) -> Option<SettledContact> {
        if self.touchdown.is_some() {
            return None;
        }
        let criteria = VstolPhaseCriteria::default();
        let series = &self.series;
        let on_deck = |sample: &VstolSample| {
            sample.height_above_deck_m.abs() <= criteria.settled_max_height_m
                && (sample.starboard_of_spot_m + self.landing_point.x).abs()
                    <= criteria.deck_max_lateral_from_centerline_m
        };
        let newest = series.len().checked_sub(1)?;
        if !on_deck(&series[newest]) {
            return None;
        }
        let height = |index: usize| series[index].height_above_deck_m;
        let (mut first, mut lowest, mut highest) = (newest, height(newest), height(newest));
        while first > 0 {
            let sample = &series[first - 1];
            let gap_s = series[first].time_dcs - sample.time_dcs;
            let height = sample.height_above_deck_m;
            if !on_deck(sample)
                || gap_s <= 0.0
                || gap_s > criteria.max_sustained_gap_s
                || highest.max(height) - lowest.min(height) > criteria.settled_height_band_m
            {
                break;
            }
            (first, lowest, highest) = (first - 1, lowest.min(height), highest.max(height));
        }
        let rest = series[first];
        // The tolerance absorbs the rounding of DCS times, which have two decimals.
        if series[newest].time_dcs - rest.time_dcs < criteria.settled_min_duration_s - 1.0e-6 {
            return None;
        }
        // Put back on the deck straight from under it.
        let put_back =
            first > 0 && rest.time_dcs - series[first - 1].time_dcs <= criteria.max_sustained_gap_s;
        let reached = put_back
            .then(|| deck_reached_before_fall_through(series, first, &criteria))
            .flatten();
        Some(match reached {
            Some(reached) => SettledContact {
                contact: series[reached],
                rest_start_time_dcs: rest.time_dcs,
                fall_through: Some(DeckFallThrough {
                    deck_reached_time_dcs: series[reached].time_dcs,
                    lowest_height_above_deck_m: (reached..first)
                        .map(height)
                        .fold(f64::INFINITY, f64::min),
                    put_back_time_dcs: Some(rest.time_dcs),
                }),
            },
            None => SettledContact {
                contact: rest,
                rest_start_time_dcs: rest.time_dcs,
                fall_through: None,
            },
        })
    }

    /// Take the contact of `settled`, from `settled_contact`, as the touchdown.
    pub fn settle_without_event(&mut self, settled: SettledContact) {
        self.touchdown = Some(settled.contact);
        self.touchdown_source = Some(TOUCHDOWN_SOURCE_SETTLED);
        self.deck_fall_through = settled.fall_through;
        self.touchdown_zero_velocity = false;
    }

    /// Whether the aircraft, at `time_dcs`, is still holding near the deck (see
    /// `VstolPhaseCriteria::holding_max_relative_speed_mps`): a V/STOL aircraft hovering or
    /// drifting slowly beside or over the ship, coming back towards the spot, or sitting on its
    /// deck, is not leaving it. The
    /// speed comes from the latest positions, kept after the touchdown too, so it also works
    /// without velocities. `false` without a recent sample or without a measurable speed, which
    /// leaves the departure rule as it is.
    pub fn holding_near_the_deck(&self, time_dcs: f64) -> bool {
        let criteria = VstolPhaseCriteria::default();
        let Some(newest) = self.recent.back() else {
            return false;
        };
        if time_dcs - newest.time_dcs > criteria.max_sustained_gap_s {
            return false;
        }
        let Some(earlier) = self.recent.iter().rev().find(|sample| {
            newest.time_dcs - sample.time_dcs >= criteria.holding_speed_window_s - 1.0e-6
        }) else {
            return false;
        };
        let elapsed_s = newest.time_dcs - earlier.time_dcs;
        if elapsed_s > 2.0 * criteria.holding_speed_window_s {
            return false;
        }
        let speed_mps = (newest.forward_of_spot_m - earlier.forward_of_spot_m)
            .hypot(newest.starboard_of_spot_m - earlier.starboard_of_spot_m)
            / elapsed_s;
        let distance_m =
            |sample: &VstolSample| sample.forward_of_spot_m.hypot(sample.starboard_of_spot_m);
        let getting_closer = distance_m(newest) < distance_m(earlier);
        (speed_mps <= criteria.holding_max_relative_speed_mps || getting_closer)
            && self.near_the_deck()
    }

    /// Whether the latest sample is near the deck, at any speed.
    fn near_the_deck(&self) -> bool {
        self.recent
            .back()
            .is_some_and(|sample| VstolPhaseCriteria::default().near_the_deck(sample))
    }

    /// Whether the source has delivered an aircraft velocity yet: an ACMI replay never does.
    pub fn aircraft_velocity_seen(&self) -> bool {
        self.aircraft_velocity_seen
    }

    fn observe_sources(&mut self, carrier: &Transform, plane: &Transform) {
        self.aircraft_velocity_seen |= plane.velocity != DVec3::zero();
        self.carrier_velocity_seen |= carrier.velocity != DVec3::zero();
        let first = *self.first_carrier_position.get_or_insert(carrier.position);
        self.ship_moved |= (carrier.position - first).mag() > SHIP_MOVED_M;
    }

    pub fn finish(self) -> VstolPhaseReport {
        // An ACMI replay carries no velocity at all. Zero must not be read there as "stopped":
        // an aircraft flying an approach has a velocity, and so has a ship that moved.
        let relative_velocity_status = if !self.aircraft_velocity_seen {
            "unavailable_no_aircraft_velocity"
        } else if self.ship_moved && !self.carrier_velocity_seen {
            "unavailable_no_ship_velocity"
        } else {
            "measured"
        };
        let measured = relative_velocity_status == "measured";
        let mut touchdown = self.touchdown;
        if let Some(touchdown) = &mut touchdown {
            if !measured || (self.ship_moved && self.touchdown_zero_velocity) {
                touchdown.relative_velocity = None;
            }
        }
        let mut series = Vec::from(self.series);
        // Samples delivered before a touchdown event that happened earlier. The sample that
        // reached the deck before falling through it is the touchdown itself and already carries
        // the fall: it is left out of the readings before the contact.
        if let Some(touchdown) = &touchdown {
            let fell_through = self.deck_fall_through.is_some();
            series.retain(|sample| {
                sample.time_dcs < touchdown.time_dcs
                    || (!fell_through && sample.time_dcs == touchdown.time_dcs)
            });
        }
        if !measured {
            for sample in &mut series {
                sample.relative_velocity = None;
            }
        }
        let criteria = VstolPhaseCriteria::default();
        let mut phases = detect_phases(
            &series,
            touchdown,
            self.truncated > 0,
            &self.deck_geometry,
            &criteria,
        );
        let mut deck_fall_through = self.deck_fall_through;
        // Read from the series, the contact is the touchdown sample itself.
        if self.touchdown_source == Some(TOUCHDOWN_SOURCE_SETTLED) {
            if let Some(summary) = &mut phases.touchdown {
                summary.contact_time_dcs = summary.event.time_dcs;
                summary.contact_basis = if deck_fall_through.is_some() {
                    CONTACT_BASIS_DECK_REACHED
                } else {
                    TOUCHDOWN_SOURCE_SETTLED
                };
            }
        }
        // A touchdown event that came while the aircraft was falling through the deck.
        if let Some(summary) = phases
            .touchdown
            .as_ref()
            .filter(|summary| summary.contact_basis == CONTACT_BASIS_DECK_REACHED)
        {
            deck_fall_through.get_or_insert(DeckFallThrough {
                deck_reached_time_dcs: summary.contact_time_dcs,
                lowest_height_above_deck_m: series
                    .iter()
                    .filter(|sample| sample.time_dcs >= summary.contact_time_dcs)
                    .map(|sample| sample.height_above_deck_m)
                    .fold(f64::INFINITY, f64::min),
                put_back_time_dcs: None,
            });
        }
        VstolPhaseReport {
            verdict_effect: "phases_graded_by_vstol_episodes",
            criteria,
            manual_references: VstolManualReferences {
                source: "NAVAIR 00-80T-111 sections 6.3 and 6.5.2",
                usage: "display_only",
                hover_altitude_msl_ft: self.hover_altitude_msl_ft,
                cross_height_above_deck_ft: MANUAL_CROSS_HEIGHT_ABOVE_DECK_FT,
                over_the_stern_eye_height_above_deck_ft: MANUAL_EYE_HEIGHT_ABOVE_DECK_FT,
            },
            deck_geometry: self.deck_geometry,
            relative_velocity_status,
            touchdown_source: self.touchdown_source,
            deck_fall_through,
            phases,
            series_capacity: MAX_VSTOL_SAMPLES,
            series_truncated_samples: self.truncated,
            series_skipped_invalid_samples: self.skipped_invalid,
            series_skipped_extrapolated_samples: self.skipped_extrapolated,
            series_max_skew_ms: self.max_skew_ms,
            series,
        }
    }
}

/// A phase bound: the first or last sample of the phase and the rule that placed it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bound {
    index: usize,
    basis: &'static str,
}

/// Inclusive sample range of a phase.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Span {
    start: Bound,
    end: Bound,
}

/// Find the phases of one recorded series. Pure and deterministic: the same series always gives
/// the same phases, and every bound is a recorded sample or the touchdown event.
///
/// `series` is in time order and stops at the touchdown event.
pub fn detect_phases(
    series: &[VstolSample],
    touchdown: Option<VstolSample>,
    series_truncated: bool,
    deck: &VstolDeckGeometry,
    criteria: &VstolPhaseCriteria,
) -> VstolPhases {
    let mut absent = Vec::new();
    let mut resolve = |phase: &'static str, found: Result<Span, &'static str>, end_time| {
        let found = found.and_then(|span| {
            let interval = interval(series, span, end_time);
            if interval.max_sample_gap_s > criteria.max_phase_gap_s {
                Err("capture_gap_inside_the_phase")
            } else {
                Ok((span, interval))
            }
        });
        match found {
            Ok(found) => Some(found),
            Err(reason) => {
                absent.push(AbsentPhase { phase, reason });
                None
            }
        }
    };

    // Samples before this index are airborne; the rest are already settled on deck.
    let mut airborne_len = touchdown.map_or(series.len(), |_| airborne_samples(series, criteria));
    // The event came while the aircraft was falling through the deck it had reached.
    let deck_reached = touchdown
        .filter(|_| airborne_len == series.len())
        .and_then(|_| deck_reached_before_fall_through(series, series.len(), criteria));
    if let Some(reached) = deck_reached {
        airborne_len = reached;
    }
    let airborne = &series[..airborne_len];
    let contact = touchdown.map(|event| match (deck_reached, series.get(airborne_len)) {
        (Some(_), Some(reached)) => (reached.time_dcs, CONTACT_BASIS_DECK_REACHED),
        (None, Some(settled)) => (settled.time_dcs, "settled_on_deck_before_the_event"),
        (_, None) => (event.time_dcs, "touchdown_event"),
    });
    let contact_time = contact.map(|(time, _)| time);

    let velocity_measured =
        !airborne.is_empty() && airborne.iter().all(|s| s.relative_velocity.is_some());
    let unavailable = if airborne.is_empty() {
        Some("no_airborne_sample")
    } else if !velocity_measured {
        Some("relative_velocity_unavailable")
    } else {
        None
    };
    let checked = |find: &dyn Fn() -> Result<Span, &'static str>| match unavailable {
        Some(reason) => Err(reason),
        None => find(),
    };

    let descent = resolve(
        "vertical_descent",
        checked(&|| find_descent(airborne, touchdown, criteria)),
        contact_time,
    );
    let descent_start = descent.map(|(span, _)| span.start.index);
    let cross = resolve(
        "cross",
        checked(&|| find_cross(airborne, descent_start, touchdown.is_some(), criteria)),
        None,
    );
    let cross_start = cross.map(|(span, _)| span.start.index);
    let hover = resolve(
        "hover_abeam",
        checked(&|| find_hover(airborne, cross_start, criteria)),
        None,
    );
    let ramp = checked(&|| find_ramp_crossing(airborne, deck, criteria));
    let spot_hover = resolve(
        "hover_over_spot",
        ramp.and_then(|ramp| find_spot_hover(airborne, ramp.start.index, descent_start, criteria)),
        None,
    );
    let spot_hover_start = spot_hover.map(|(span, _)| span.start.index);
    let level = resolve(
        "level_over_deck",
        ramp.and_then(|ramp| {
            let end = [
                (spot_hover_start, "hover_start"),
                (descent_start, "descent_start"),
            ]
            .into_iter()
            .find_map(|(start, basis)| start.map(|index| Bound { index, basis }))
            .ok_or("no_hover_or_vertical_descent_over_the_deck")?;
            if end.index <= ramp.start.index {
                return Err("no_level_flight_after_the_ramp");
            }
            Ok(Span {
                start: ramp.start,
                end,
            })
        }),
        None,
    );
    let level_start = level.map(|(span, _)| span.start.index);
    let approach = resolve(
        "approach",
        checked(&|| {
            // The first of them; at the same sample, in this order.
            let next = [
                (hover.map(|(span, _)| span.start.index), "hover_start"),
                (cross_start, "cross_start"),
                (level_start, "level_start"),
                (spot_hover_start, "spot_hover_start"),
                (descent_start, "descent_start"),
            ]
            .into_iter()
            .filter_map(|(start, basis)| start.map(|index| Bound { index, basis }))
            .min_by_key(|bound| bound.index);
            let end = next.unwrap_or(Bound {
                index: airborne.len() - 1,
                basis: if touchdown.is_some() {
                    "touchdown"
                } else {
                    "end_of_series"
                },
            });
            if end.index == 0 {
                return Err("series_starts_in_a_later_phase");
            }
            let start = Bound {
                index: 0,
                basis: if series_truncated {
                    "oldest_retained_sample"
                } else {
                    "groove_entry"
                },
            };
            Ok(Span { start, end })
        }),
        None,
    );
    if touchdown.is_none() {
        absent.push(AbsentPhase {
            phase: "touchdown",
            reason: "no_accepted_touchdown_event",
        });
    }

    VstolPhases {
        approach: approach.map(|(_, interval)| interval),
        hover_abeam: hover.map(|(span, interval)| hover_summary(samples(series, span), interval)),
        cross: cross.map(|(span, interval)| cross_summary(samples(series, span), interval)),
        level_over_deck: level
            .map(|(span, interval)| level_summary(samples(series, span), interval, deck)),
        hover_over_spot: spot_hover
            .map(|(span, interval)| spot_hover_summary(samples(series, span), interval, deck)),
        vertical_descent: descent.map(|(span, interval)| {
            descent_summary(
                samples(series, span),
                interval,
                cross.map(|(_, cross)| cross.end_time_dcs),
            )
        }),
        touchdown: touchdown.zip(contact).map(|(event, (time, basis))| {
            touchdown_summary(airborne, event, time, basis, criteria)
        }),
        absent_phases: absent,
    }
}

fn samples(series: &[VstolSample], span: Span) -> &[VstolSample] {
    &series[span.start.index..=span.end.index]
}

/// `end_time` replaces the time of the last sample when the phase ends on something else (the
/// contact); the gap up to it counts like any other.
fn interval(series: &[VstolSample], span: Span, end_time: Option<f64>) -> PhaseInterval {
    let samples = samples(series, span);
    let start_time_dcs = samples[0].time_dcs;
    let last_time_dcs = samples[samples.len() - 1].time_dcs;
    let end_time_dcs = end_time.unwrap_or(last_time_dcs);
    PhaseInterval {
        start_time_dcs,
        end_time_dcs,
        duration_s: end_time_dcs - start_time_dcs,
        start_basis: span.start.basis,
        end_basis: span.end.basis,
        sample_count: samples.len(),
        max_sample_gap_s: samples
            .windows(2)
            .map(|pair| pair[1].time_dcs - pair[0].time_dcs)
            .fold(end_time_dcs - last_time_dcs, f64::max),
    }
}

/// Number of samples before the aircraft sat on the deck for good. DCS can send the touchdown
/// event after the contact: the samples in between are low and still.
fn airborne_samples(series: &[VstolSample], criteria: &VstolPhaseCriteria) -> usize {
    let mut airborne = series.len();
    while airborne > 0 {
        let sample = &series[airborne - 1];
        let settled = sample.height_above_deck_m <= criteria.settled_max_height_m
            && sample
                .sink_rate_mps()
                .is_some_and(|sink| sink.abs() <= criteria.settled_max_vertical_speed_mps);
        let continuous = series
            .get(airborne)
            .is_none_or(|next| next.time_dcs - sample.time_dcs <= criteria.max_sustained_gap_s);
        if !settled || !continuous {
            break;
        }
        airborne -= 1;
    }
    airborne
}

/// Runs of consecutive samples of `range` that satisfy `condition` without a capture gap, as
/// inclusive index pairs lasting at least `min_duration_s`.
fn sustained_runs<'a>(
    series: &'a [VstolSample],
    range: std::ops::Range<usize>,
    min_duration_s: f64,
    max_gap_s: f64,
    condition: impl Fn(&VstolSample) -> bool + 'a,
) -> impl DoubleEndedIterator<Item = (usize, usize)> + 'a {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut open = false;
    for index in range {
        let holds = condition(&series[index]);
        let continuous =
            index > 0 && series[index].time_dcs - series[index - 1].time_dcs <= max_gap_s;
        match runs.last_mut() {
            Some(run) if holds && open && continuous => run.1 = index,
            _ if holds => runs.push((index, index)),
            _ => {}
        }
        open = holds;
    }
    // The tolerance absorbs the rounding of DCS times, which have two decimals.
    runs.into_iter().filter(move |(start, end)| {
        series[*end].time_dcs - series[*start].time_dcs >= min_duration_s - 1.0e-6
    })
}

/// The last stretch flown slowly near the touchdown point, from where the height starts to go.
fn find_descent(
    airborne: &[VstolSample],
    touchdown: Option<VstolSample>,
    criteria: &VstolPhaseCriteria,
) -> Result<Span, &'static str> {
    let touchdown = touchdown.ok_or("no_accepted_touchdown_event")?;
    let over_landing_point = |sample: &VstolSample| {
        (sample.forward_of_spot_m - touchdown.forward_of_spot_m)
            .hypot(sample.starboard_of_spot_m - touchdown.starboard_of_spot_m)
            <= criteria.descent_max_distance_m
            && sample
                .horizontal_mps()
                .is_some_and(|speed| speed <= criteria.descent_max_relative_speed_mps)
    };
    let last = airborne.len() - 1;
    let first = (0..airborne.len())
        .rev()
        .take_while(|index| over_landing_point(&airborne[*index]))
        .last()
        .ok_or("not_slow_over_the_touchdown_point")?;
    let highest = airborne[first..]
        .iter()
        .map(|sample| sample.height_above_deck_m)
        .fold(f64::NEG_INFINITY, f64::max);
    if highest < criteria.descent_min_height_m {
        return Err("no_height_over_the_touchdown_point");
    }
    let leaves_height = (first..=last)
        .rev()
        .find(|index| {
            airborne[*index].height_above_deck_m >= highest - criteria.descent_height_drop_m
        })
        .unwrap_or(first);
    let start = (first..=leaves_height)
        .rev()
        .find(|index| {
            airborne[*index]
                .sink_rate_mps()
                .is_some_and(|sink| sink <= criteria.descent_min_sink_rate_mps)
        })
        .map_or(
            Bound {
                index: first,
                basis: "already_sinking_on_arrival_over_the_touchdown_point",
            },
            |index| Bound {
                index,
                basis: "sink_start",
            },
        );
    Ok(Span {
        start,
        end: Bound {
            index: last,
            basis: "contact",
        },
    })
}

/// The movement to starboard that takes the aircraft from abeam the spot to over the deck.
fn find_cross(
    airborne: &[VstolSample],
    descent_start: Option<usize>,
    landed: bool,
    criteria: &VstolPhaseCriteria,
) -> Result<Span, &'static str> {
    let to_port = |index: usize| airborne[index].starboard_of_spot_m < -criteria.abeam_min_port_m;
    let near_station =
        |index: usize| airborne[index].forward_of_spot_m.abs() <= criteria.abeam_max_fore_aft_m;
    // Flown past the station, it is still the cross, and a long way from the spot. An early cross
    // is flown astern of it, from the approach: it is left out.
    let past_station = |index: usize| {
        landed
            && airborne[index].forward_of_spot_m > 0.0
            && criteria.near_the_deck(&airborne[index])
    };
    let boundary_at = |there: &dyn Fn(usize) -> bool| {
        (1..airborne.len())
            .rev()
            .find(|index| to_port(index - 1) && !to_port(*index) && there(*index))
    };
    let there: &dyn Fn(usize) -> bool = if boundary_at(&near_station).is_some() {
        &near_station
    } else {
        &past_station
    };
    let boundary = boundary_at(there).ok_or("no_movement_from_abeam_to_over_the_deck")?;
    let port_run_start = (0..boundary)
        .rev()
        .take_while(|index| to_port(*index) && there(*index))
        .last()
        .ok_or("no_movement_from_abeam_to_over_the_deck")?;
    let pauses = |range| {
        sustained_runs(
            airborne,
            range,
            criteria.cross_pause_min_duration_s,
            criteria.max_sustained_gap_s,
            |sample| {
                sample.relative_velocity.is_some_and(|velocity| {
                    velocity.starboard_mps <= criteria.cross_min_starboard_speed_mps
                })
            },
        )
    };
    let start = pauses(port_run_start..boundary).next_back().map_or(
        Bound {
            index: port_run_start,
            basis: "already_crossing_on_arrival_abeam",
        },
        |(_, index)| Bound {
            index,
            basis: "lateral_movement_start",
        },
    );
    let pause = pauses(boundary..airborne.len())
        .next()
        .map(|(index, _)| Bound {
            index,
            basis: "lateral_movement_end",
        });
    let descent = descent_start.map(|index| Bound {
        index,
        basis: "descent_start",
    });
    let end = match (pause, descent) {
        (Some(pause), Some(descent)) if descent.index < pause.index => descent,
        (Some(pause), _) => pause,
        (None, Some(descent)) => descent,
        (None, None) if landed => Bound {
            index: airborne.len() - 1,
            basis: "contact",
        },
        (None, None) => return Err("cross_not_completed"),
    };
    if end.index <= start.index {
        return Err("descent_started_before_the_cross");
    }
    Ok(Span { start, end })
}

/// The first sustained slow stretch beside the ship, no farther astern than abeam the spot, up to
/// the cross or, without a cross, to the last slow stretch there. Held ahead of the spot, it is
/// still the hover flown, and graded as such. Without one, the aircraft slowed down there but never
/// kept still, or it held farther out: a poor hover, not a missing one. A stop farther astern is
/// still the approach.
fn find_hover(
    airborne: &[VstolSample],
    cross_start: Option<usize>,
    criteria: &VstolPhaseCriteria,
) -> Result<Span, &'static str> {
    let limit = cross_start.map_or(airborne.len(), |index| index + 1);
    // Nothing flown over the deck before the last time the aircraft was to port belongs here.
    let from = cross_start.map_or(0, |cross| {
        (0..=cross)
            .rev()
            .take_while(|index| airborne[*index].starboard_of_spot_m < -criteria.abeam_min_port_m)
            .last()
            .unwrap_or(cross)
    });
    let slow = |sample: &VstolSample| {
        sample
            .horizontal_mps()
            .is_some_and(|speed| speed <= criteria.hover_max_relative_speed_mps)
    };
    let slow_beside_the_ship = |sample: &VstolSample| {
        sample.forward_of_spot_m >= -criteria.abeam_max_fore_aft_m
            && sample.starboard_of_spot_m < -criteria.abeam_min_port_m
            && criteria.near_the_deck(sample)
            && slow(sample)
    };
    let slow_abeam = |sample: &VstolSample| {
        sample.starboard_of_spot_m >= -criteria.abeam_max_port_m && slow_beside_the_ship(sample)
    };
    // A run opens while the aircraft is still decelerating. The slowest sample of its first
    // stretch is the arrival, so the deceleration does not count as an excursion of the hover.
    let arrival = |first: usize, end: usize| {
        (first..=end)
            .take_while(|index| {
                airborne[*index].time_dcs - airborne[first].time_dcs
                    <= criteria.hover_min_duration_s
            })
            .min_by(|left, right| {
                let speed =
                    |index: usize| airborne[index].horizontal_mps().unwrap_or(f64::INFINITY);
                speed(*left).total_cmp(&speed(*right))
            })
            .unwrap_or(first)
    };
    let to_the_cross = |last: Bound| {
        cross_start.map_or(last, |index| Bound {
            index,
            basis: "cross_start",
        })
    };
    let mut slow_runs = sustained_runs(
        airborne,
        from..limit,
        criteria.hover_min_duration_s,
        criteria.max_sustained_gap_s,
        slow_abeam,
    );
    if let Some((first, first_end)) = slow_runs.next() {
        return Ok(Span {
            start: Bound {
                index: arrival(first, first_end),
                basis: "slowest_sample_on_arrival_abeam",
            },
            end: to_the_cross(Bound {
                index: slow_runs.next_back().map_or(first_end, |(_, end)| end),
                basis: "last_slow_sample_abeam",
            }),
        });
    }
    let mut slow_samples = (from..limit).filter(|index| slow_abeam(&airborne[*index]));
    if let Some(first) = slow_samples.next() {
        let start = arrival(first, limit - 1);
        let end = to_the_cross(Bound {
            index: slow_samples.next_back().unwrap_or(first),
            basis: "last_slow_sample_abeam",
        });
        if end.index > start
            && airborne[end.index].time_dcs - airborne[start].time_dcs
                >= criteria.hover_min_duration_s - 1.0e-6
        {
            return Ok(Span {
                start: Bound {
                    index: start,
                    basis: "slowed_down_abeam_without_keeping_still",
                },
                end,
            });
        }
    }
    // Farther to port, the last place it held at, from which it went to the deck.
    let (first, end) = sustained_runs(
        airborne,
        from..limit,
        criteria.hover_min_duration_s,
        criteria.max_sustained_gap_s,
        slow_beside_the_ship,
    )
    .next_back()
    .ok_or("never_held_slow_abeam_the_spot")?;
    Ok(Span {
        start: Bound {
            index: arrival(first, end),
            basis: "held_away_from_the_station",
        },
        end: Bound {
            index: end,
            basis: "last_slow_sample_there",
        },
    })
}

/// The last crossing of the ramp over the deck: the first sample at or forward of it, as both
/// bounds. Reads positions only.
fn find_ramp_crossing(
    airborne: &[VstolSample],
    deck: &VstolDeckGeometry,
    criteria: &VstolPhaseCriteria,
) -> Result<Span, &'static str> {
    let astern = |index: usize| airborne[index].forward_of_spot_m < -deck.ramp_astern_of_spot_m;
    let index = (1..airborne.len())
        .rev()
        .find(|index| astern(index - 1) && !astern(*index))
        .ok_or("ramp_not_crossed")?;
    if airborne[index].starboard_of_spot_m.abs() > criteria.level_max_lateral_at_ramp_m {
        return Err("ramp_crossed_away_from_the_tramline");
    }
    let bound = Bound {
        index,
        basis: "ramp",
    };
    Ok(Span {
        start: bound,
        end: bound,
    })
}

/// The first sustained slow stretch over the deck, from where the aircraft has all but stopped to
/// the vertical descent or, without one, to the last slow stretch there. A stop short of the spot
/// is the start of the hover; a slow creep up to it is still level flight. Without a stop, the
/// slowest sample over the spot starts it, and an aircraft that stopped there without keeping
/// still has its hover too.
fn find_spot_hover(
    airborne: &[VstolSample],
    ramp: usize,
    descent_start: Option<usize>,
    criteria: &VstolPhaseCriteria,
) -> Result<Span, &'static str> {
    let limit = descent_start
        .map_or(airborne.len(), |index| index + 1)
        .max(ramp);
    let speed = |index: usize| airborne[index].horizontal_mps().unwrap_or(f64::INFINITY);
    let slow = |sample: &VstolSample| {
        criteria.near_the_deck(sample)
            && sample
                .horizontal_mps()
                .is_some_and(|speed| speed <= criteria.hover_max_relative_speed_mps)
    };
    let slow_over_the_spot = |sample: &VstolSample| {
        sample.forward_of_spot_m.hypot(sample.starboard_of_spot_m)
            <= criteria.spot_hover_max_distance_m
            && slow(sample)
    };
    let stopped = |index: &usize| speed(*index) <= criteria.spot_hover_arrival_speed_mps;
    let held = |place: &dyn Fn(&VstolSample) -> bool| -> Vec<(usize, usize)> {
        sustained_runs(
            airborne,
            ramp..limit,
            criteria.hover_min_duration_s,
            criteria.max_sustained_gap_s,
            place,
        )
        .collect()
    };
    let bound = |index: usize, basis: &'static str| Bound { index, basis };
    let to_the_descent = |last_slow: usize| {
        descent_start.map_or(
            bound(last_slow, "last_slow_sample_over_the_deck"),
            |index| bound(index, "descent_start"),
        )
    };

    let anywhere = held(&slow);
    let stop = anywhere
        .iter()
        .find_map(|(first, end)| (*first..=*end).find(stopped));
    let over_the_spot = held(&slow_over_the_spot);
    let slowest = over_the_spot.first().and_then(|(first, end)| {
        (*first..=*end).min_by(|left, right| speed(*left).total_cmp(&speed(*right)))
    });
    let start = stop
        .map(|index| bound(index, "stopped_over_the_deck"))
        .or_else(|| slowest.map(|index| bound(index, "slowest_sample_over_the_spot")));
    if let (Some(start), Some((_, last_slow))) = (start, anywhere.last()) {
        let end = to_the_descent(*last_slow);
        if end.index <= start.index {
            return Err("never_stopped_before_the_descent");
        }
        return Ok(Span { start, end });
    }
    let mut slow_samples = (ramp..limit).filter(|index| slow_over_the_spot(&airborne[*index]));
    let start = slow_samples
        .find(stopped)
        .ok_or("never_held_slow_over_the_spot")?;
    let end = to_the_descent(slow_samples.next_back().unwrap_or(start));
    let held_s = airborne[end.index].time_dcs - airborne[start].time_dcs;
    if end.index <= start || held_s < criteria.hover_min_duration_s - 1.0e-6 {
        return Err("never_held_slow_over_the_spot");
    }
    Ok(Span {
        start: bound(start, "stopped_without_keeping_still"),
        end,
    })
}

fn max_horizontal_mps(samples: &[VstolSample]) -> f64 {
    samples
        .iter()
        .filter_map(VstolSample::horizontal_mps)
        .fold(0.0, f64::max)
}

fn hover_summary(samples: &[VstolSample], interval: PhaseInterval) -> HoverSummary {
    let forward_of_spot_m = ValueRange::of(samples.iter().map(|s| s.forward_of_spot_m));
    let starboard_of_spot_m = ValueRange::of(samples.iter().map(|s| s.starboard_of_spot_m));
    HoverSummary {
        interval,
        altitude_msl_ft: ValueRange::of(samples.iter().map(|s| m_to_ft(s.altitude_msl_m))),
        forward_of_spot_m,
        starboard_of_spot_m,
        fore_aft_excursion_m: forward_of_spot_m.extent(),
        lateral_excursion_m: starboard_of_spot_m.extent(),
        max_relative_horizontal_speed_mps: max_horizontal_mps(samples),
    }
}

fn cross_summary(samples: &[VstolSample], interval: PhaseInterval) -> CrossSummary {
    CrossSummary {
        interval,
        height_above_deck_ft: ValueRange::of(
            samples.iter().map(|s| m_to_ft(s.height_above_deck_m)),
        ),
        altitude_msl_ft: ValueRange::of(samples.iter().map(|s| m_to_ft(s.altitude_msl_m))),
        fore_aft_drift_m: samples[samples.len() - 1].forward_of_spot_m
            - samples[0].forward_of_spot_m,
        fore_aft_excursion_m: ValueRange::of(samples.iter().map(|s| s.forward_of_spot_m)).extent(),
        max_relative_horizontal_speed_mps: max_horizontal_mps(samples),
    }
}

fn eye_height_ft(samples: &[VstolSample], deck: &VstolDeckGeometry) -> ValueRange {
    ValueRange::of(
        samples
            .iter()
            .map(|s| m_to_ft(s.height_above_deck_m + deck.eye_above_contact_plane_m)),
    )
}

fn level_summary(
    samples: &[VstolSample],
    interval: PhaseInterval,
    deck: &VstolDeckGeometry,
) -> LevelSummary {
    LevelSummary {
        interval,
        eye_height_above_deck_ft: eye_height_ft(samples, deck),
        starboard_of_tramline_m: ValueRange::of(samples.iter().map(|s| s.starboard_of_spot_m)),
        max_relative_horizontal_speed_mps: max_horizontal_mps(samples),
    }
}

fn spot_hover_summary(
    samples: &[VstolSample],
    interval: PhaseInterval,
    deck: &VstolDeckGeometry,
) -> SpotHoverSummary {
    SpotHoverSummary {
        interval,
        eye_height_above_deck_ft: eye_height_ft(samples, deck),
        forward_of_spot_m: ValueRange::of(samples.iter().map(|s| s.forward_of_spot_m)),
        starboard_of_spot_m: ValueRange::of(samples.iter().map(|s| s.starboard_of_spot_m)),
        distance_from_spot_m: ValueRange::of(
            samples
                .iter()
                .map(|s| s.forward_of_spot_m.hypot(s.starboard_of_spot_m)),
        ),
        max_relative_horizontal_speed_mps: max_horizontal_mps(samples),
    }
}

fn descent_summary(
    samples: &[VstolSample],
    interval: PhaseInterval,
    cross_end_time_dcs: Option<f64>,
) -> DescentSummary {
    let (first, last) = (&samples[0], &samples[samples.len() - 1]);
    let sink_rate = ValueRange::of(samples.iter().filter_map(VstolSample::sink_rate_mps));
    DescentSummary {
        interval,
        hold_before_descent_s: cross_end_time_dcs.map(|end| interval.start_time_dcs - end),
        start_height_above_deck_ft: m_to_ft(first.height_above_deck_m),
        mean_sink_rate_mps: sink_rate.mean,
        max_sink_rate_mps: sink_rate.max,
        fore_aft_drift_m: last.forward_of_spot_m - first.forward_of_spot_m,
        lateral_drift_m: last.starboard_of_spot_m - first.starboard_of_spot_m,
    }
}

fn touchdown_summary(
    airborne: &[VstolSample],
    event: VstolSample,
    contact_time_dcs: f64,
    contact_basis: &'static str,
    criteria: &VstolPhaseCriteria,
) -> TouchdownSummary {
    // The landing gear slows the descent for a few samples before the aircraft is settled: the
    // fastest-sinking sample of the window is the one that still reads the arrival.
    let before_contact = airborne
        .iter()
        .rev()
        .take_while(|sample| contact_time_dcs - sample.time_dcs <= criteria.contact_window_s)
        .filter_map(|sample| sample.relative_velocity.map(|velocity| (sample, velocity)))
        .min_by(|(_, left), (_, right)| left.up_mps.total_cmp(&right.up_mps))
        .map(|(sample, velocity)| ContactReading {
            time_dcs: sample.time_dcs,
            sink_rate_mps: -velocity.up_mps,
            drift_along_tramline_mps: velocity.forward_mps,
            drift_across_tramline_mps: velocity.starboard_mps,
            relative_heading_deg: sample.relative_heading_deg,
        });
    TouchdownSummary {
        event,
        relative_horizontal_speed_mps: event.horizontal_mps(),
        contact_time_dcs,
        contact_basis,
        before_contact,
    }
}

/// Without measured velocities, the top view shows the last stretch flown this close to the spot.
const TERMINAL_VIEW_FALLBACK_DISTANCE_M: f64 = 250.0;

/// `12.3 m forward`, `0.4 m port`: a signed value named by its direction.
fn directed(value: f64, positive: &str, negative: &str, unit: &str) -> String {
    let word = if value < 0.0 { negative } else { positive };
    format!("{:.1} {unit} {word}", value.abs())
}

/// `never_held_slow_abeam_the_spot` -> `never held slow abeam the spot`.
fn plain(reason: &str) -> String {
    reason.replace('_', " ")
}

impl VstolPhaseReport {
    /// One line per terminal phase, for Discord and the PNG: what was measured, never a grade.
    /// The heights of `manual_references` are shown beside the values they compare with. The first
    /// two lines are the hover abeam and the cross, or, for a pass graded over the stern, the
    /// level flight over the deck and the hover over the spot.
    pub fn display_lines(&self, over_the_stern: bool) -> Vec<String> {
        let phases = &self.phases;
        let absent = |phase: &str| {
            phases
                .absent_phases
                .iter()
                .find(|absent| absent.phase == phase)
                .map_or_else(
                    || "not identified".to_string(),
                    |absent| format!("not identified ({})", plain(absent.reason)),
                )
        };
        let references = &self.manual_references;
        let mut lines = Vec::with_capacity(4);
        if over_the_stern {
            let eye = |height: &ValueRange| {
                format!(
                    "eye {:.0} ft above deck (ref {:.0} ft, {:.0}-{:.0})",
                    height.mean,
                    references.over_the_stern_eye_height_above_deck_ft,
                    height.min,
                    height.max,
                )
            };
            lines.push(match &phases.level_over_deck {
                Some(level) => format!(
                    "Level over the deck: {:.1} s, {}, off the tramline by {:.1} m at most",
                    level.interval.duration_s,
                    eye(&level.eye_height_above_deck_ft),
                    level
                        .starboard_of_tramline_m
                        .max
                        .abs()
                        .max(level.starboard_of_tramline_m.min.abs()),
                ),
                None => format!("Level over the deck: {}", absent("level_over_deck")),
            });
            lines.push(match &phases.hover_over_spot {
                Some(hover) => format!(
                    "Hover over the spot: {:.1} s, {}, {:.1} to {:.1} m from the spot",
                    hover.interval.duration_s,
                    eye(&hover.eye_height_above_deck_ft),
                    hover.distance_from_spot_m.min,
                    hover.distance_from_spot_m.max,
                ),
                None => format!("Hover over the spot: {}", absent("hover_over_spot")),
            });
        } else {
            lines.push(match &phases.hover_abeam {
                Some(hover) => format!(
                    "Hover abeam: {:.1} s at {:.0} ft MSL (ref {:.0} ft, {:.0}-{:.0}), \
                     moved {:.1} m fore/aft and {:.1} m sideways",
                    hover.interval.duration_s,
                    hover.altitude_msl_ft.mean,
                    references.hover_altitude_msl_ft,
                    hover.altitude_msl_ft.min,
                    hover.altitude_msl_ft.max,
                    hover.fore_aft_excursion_m,
                    hover.lateral_excursion_m,
                ),
                None => format!("Hover abeam: {}", absent("hover_abeam")),
            });
            lines.push(match &phases.cross {
                Some(cross) => format!(
                    "Cross: {:.1} s at {:.0} ft above deck (ref {:.0} ft, {:.0}-{:.0}), drift {}",
                    cross.interval.duration_s,
                    cross.height_above_deck_ft.mean,
                    references.cross_height_above_deck_ft,
                    cross.height_above_deck_ft.min,
                    cross.height_above_deck_ft.max,
                    directed(cross.fore_aft_drift_m, "forward", "aft", "m"),
                ),
                None => format!("Cross: {}", absent("cross")),
            });
        }
        lines.push(match &phases.vertical_descent {
            Some(descent) => format!(
                "Vertical descent: {:.1} s from {:.0} ft above deck, sink {:.1} m/s mean \
                 and {:.1} max, drift {} and {}",
                descent.interval.duration_s,
                descent.start_height_above_deck_ft,
                descent.mean_sink_rate_mps,
                descent.max_sink_rate_mps,
                directed(descent.fore_aft_drift_m, "forward", "aft", "m"),
                directed(descent.lateral_drift_m, "starboard", "port", "m"),
            ),
            None => format!("Vertical descent: {}", absent("vertical_descent")),
        });
        let source = match self.touchdown_source {
            Some(TOUCHDOWN_SOURCE_SETTLED) => "; read on the deck, no DCS touchdown event",
            _ => "",
        };
        lines.push(match &phases.touchdown {
            Some(TouchdownSummary {
                before_contact: Some(contact),
                ..
            }) => format!(
                "Touchdown: sink {:.1} m/s, drift {} and {}, nose {:+.0}\u{00B0} \
                 from the ship's heading{source}",
                contact.sink_rate_mps,
                directed(contact.drift_along_tramline_mps, "forward", "aft", "m/s"),
                directed(
                    contact.drift_across_tramline_mps,
                    "starboard",
                    "port",
                    "m/s"
                ),
                contact.relative_heading_deg,
            ),
            Some(_) => format!("Touchdown: no measured reading before the contact{source}"),
            None => format!("Touchdown: {}", absent("touchdown")),
        });
        lines
    }

    /// The samples of the top view, from the arrival in slow flight low by the ship to the
    /// contact: the first sample at most `holding_max_height_m` above the deck and
    /// `holding_max_relative_speed_mps` relative to the ship. Without measured velocities, the
    /// last stretch flown within 250 m of the spot. Over the stern, from the ramp when the
    /// aircraft is still faster than that there.
    pub fn terminal_series(&self, over_the_stern: bool) -> &[VstolSample] {
        let criteria = &self.criteria;
        let slow_and_low = self.series.iter().position(|sample| {
            sample.height_above_deck_m <= criteria.holding_max_height_m
                && sample
                    .horizontal_mps()
                    .is_some_and(|speed| speed <= criteria.holding_max_relative_speed_mps)
        });
        let start = slow_and_low.unwrap_or_else(|| {
            let near = |sample: &VstolSample| {
                sample.forward_of_spot_m.hypot(sample.starboard_of_spot_m)
                    <= TERMINAL_VIEW_FALLBACK_DISTANCE_M
            };
            self.series
                .iter()
                .rposition(|sample| !near(sample))
                .map_or(0, |last_far| last_far + 1)
        });
        let level_start = self
            .phases
            .level_over_deck
            .filter(|_| over_the_stern)
            .and_then(|level| {
                self.series
                    .iter()
                    .position(|sample| sample.time_dcs >= level.interval.start_time_dcs)
            });
        &self.series[level_start.map_or(start, |level| start.min(level))..]
    }

    /// The terminal phase a sample time falls in, for colouring the top view: those of
    /// `display_lines`.
    pub fn phase_at(&self, time_dcs: f64, over_the_stern: bool) -> Option<&'static str> {
        let within = |interval: &PhaseInterval| {
            interval.start_time_dcs <= time_dcs && time_dcs <= interval.end_time_dcs
        };
        let phases = &self.phases;
        if phases
            .vertical_descent
            .is_some_and(|phase| within(&phase.interval))
        {
            Some("vertical_descent")
        } else if over_the_stern {
            if phases
                .hover_over_spot
                .is_some_and(|phase| within(&phase.interval))
            {
                Some("hover_over_spot")
            } else if phases
                .level_over_deck
                .is_some_and(|phase| within(&phase.interval))
            {
                Some("level_over_deck")
            } else {
                None
            }
        } else if phases.cross.is_some_and(|phase| within(&phase.interval)) {
            Some("cross")
        } else if phases
            .hover_abeam
            .is_some_and(|phase| within(&phase.interval))
        {
            Some("hover_abeam")
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP_S: f64 = 0.05;

    /// Builds a series from legs flown at constant velocity in the deck frame.
    struct Flight {
        samples: Vec<VstolSample>,
        time: f64,
        forward: f64,
        starboard: f64,
        height: f64,
    }

    impl Flight {
        fn from(forward: f64, starboard: f64, height: f64) -> Self {
            Self {
                samples: Vec::new(),
                time: 100.0,
                forward,
                starboard,
                height,
            }
        }

        /// Forward, starboard and up speeds held for `seconds`.
        fn leg(mut self, seconds: f64, forward: f64, starboard: f64, up: f64) -> Self {
            for _ in 0..(seconds / STEP_S).round() as usize {
                self.time += STEP_S;
                self.forward += forward * STEP_S;
                self.starboard += starboard * STEP_S;
                self.height += up * STEP_S;
                self.samples.push(VstolSample {
                    time_dcs: self.time,
                    altitude_msl_m: self.height + 21.85,
                    height_above_deck_m: self.height,
                    forward_of_spot_m: self.forward,
                    starboard_of_spot_m: self.starboard,
                    relative_velocity: Some(DeckVelocity {
                        forward_mps: forward,
                        starboard_mps: starboard,
                        up_mps: up,
                    }),
                    relative_heading_deg: 0.0,
                    world_horizontal_speed_mps: 0.0,
                });
            }
            self
        }

        fn without_samples_between(mut self, from: f64, to: f64) -> Self {
            self.samples
                .retain(|sample| sample.time_dcs <= from || sample.time_dcs >= to);
            self
        }

        fn lands(&self) -> VstolPhases {
            detect(&self.samples, self.samples.last().copied())
        }
    }

    fn detect(series: &[VstolSample], touchdown: Option<VstolSample>) -> VstolPhases {
        let deck = VstolDeckGeometry::new(AirplaneInfo::by_type("AV8BNA").unwrap(), 59.29);
        detect_phases(
            series,
            touchdown,
            false,
            &deck,
            &VstolPhaseCriteria::default(),
        )
    }

    fn reason(phases: &VstolPhases, phase: &str) -> Option<&'static str> {
        phases
            .absent_phases
            .iter()
            .find(|absent| absent.phase == phase)
            .map(|absent| absent.reason)
    }

    /// 10 s of approach, 5 s of hover, 10 s of cross, 2 s of hold, 10 s of descent.
    fn nominal() -> Flight {
        Flight::from(-100.0, -20.0, 15.0)
            .leg(10.0, 10.0, 0.0, 0.0)
            .leg(5.0, 0.0, 0.0, 0.0)
            .leg(10.0, 0.0, 2.0, 0.0)
            .leg(2.0, 0.0, 0.0, 0.0)
            .leg(10.0, 0.0, 0.0, -1.5)
    }

    #[test]
    fn the_phases_of_a_nominal_landing_follow_each_other() {
        let phases = nominal().lands();
        // Only the two phases of the other approach are missing.
        assert_eq!(phases.absent_phases.len(), 2, "{phases:?}");
        for phase in ["level_over_deck", "hover_over_spot"] {
            assert_eq!(
                reason(&phases, phase),
                Some("ramp_crossed_away_from_the_tramline")
            );
        }
        let approach = phases.approach.unwrap();
        let hover = phases.hover_abeam.unwrap();
        let cross = phases.cross.unwrap();
        let descent = phases.vertical_descent.unwrap();
        assert_eq!(approach.start_basis, "groove_entry");
        assert_eq!(approach.end_time_dcs, hover.interval.start_time_dcs);
        assert_eq!(hover.interval.end_time_dcs, cross.interval.start_time_dcs);
        assert!((approach.duration_s - 10.0).abs() < 2.0 * STEP_S);
        assert!((hover.interval.duration_s - 5.0).abs() < 2.0 * STEP_S);
        assert!((cross.interval.duration_s - 10.0).abs() < 2.0 * STEP_S);
        assert!((descent.hold_before_descent_s.unwrap() - 2.0).abs() < 2.0 * STEP_S);
        assert!((descent.interval.duration_s - 10.0).abs() < 2.0 * STEP_S);
        assert!((descent.max_sink_rate_mps - 1.5).abs() < 1e-9);
        assert_eq!(descent.interval.end_basis, "contact");
    }

    #[test]
    fn a_cross_flown_without_stopping_abeam_has_no_hover() {
        // The manual lets the LSO clear the cross early, from a 45 degree position.
        let phases = Flight::from(-120.0, -22.0, 15.0)
            .leg(10.0, 10.0, 0.0, 0.0)
            .leg(8.0, 2.5, 2.75, 0.0)
            .leg(10.0, 0.0, 0.0, -1.5)
            .lands();
        assert_eq!(
            reason(&phases, "hover_abeam"),
            Some("never_held_slow_abeam_the_spot")
        );
        let cross = phases.cross.unwrap();
        assert!(phases.vertical_descent.is_some());
        assert_eq!(
            phases.approach.unwrap().end_time_dcs,
            cross.interval.start_time_dcs
        );
        assert!((cross.fore_aft_drift_m - 20.0).abs() < 0.5, "{cross:?}");
    }

    #[test]
    fn a_descent_begun_during_the_cross_ends_the_cross() {
        let phases = Flight::from(-50.0, -20.0, 15.0)
            .leg(5.0, 10.0, 0.0, 0.0)
            .leg(4.0, 0.0, 0.0, 0.0)
            .leg(10.0, 0.0, 2.0, -1.5)
            .lands();
        let cross = phases.cross.unwrap();
        let descent = phases.vertical_descent.unwrap();
        assert_eq!(cross.interval.end_basis, "descent_start");
        assert_eq!(cross.interval.end_time_dcs, descent.interval.start_time_dcs);
        assert_eq!(
            descent.interval.start_basis,
            "already_sinking_on_arrival_over_the_touchdown_point"
        );
        assert_eq!(descent.hold_before_descent_s, Some(0.0));
        // The height already lost on the way over shows in the cross.
        assert!(cross.height_above_deck_ft.max - cross.height_above_deck_ft.min > 10.0);
    }

    #[test]
    fn a_rolling_landing_over_the_stern_has_only_an_approach_and_a_touchdown() {
        let phases = Flight::from(-400.0, 0.0, 20.0)
            .leg(20.0, 20.0, 0.0, -1.0)
            .lands();
        assert_eq!(phases.approach.unwrap().end_basis, "touchdown");
        for phase in [
            "hover_abeam",
            "cross",
            "level_over_deck",
            "hover_over_spot",
            "vertical_descent",
        ] {
            assert!(reason(&phases, phase).is_some(), "{phase}: {phases:?}");
        }
        assert_eq!(
            reason(&phases, "level_over_deck"),
            Some("no_hover_or_vertical_descent_over_the_deck")
        );
        let touchdown = phases.touchdown.unwrap();
        assert_eq!(touchdown.relative_horizontal_speed_mps, Some(20.0));
        let contact = touchdown.before_contact.unwrap();
        assert_eq!(contact.drift_along_tramline_mps, 20.0);
        assert_eq!(contact.drift_across_tramline_mps, 0.0);
    }

    /// Over the stern: 10 s of approach at 10 m/s to the ramp, 6 s to the spot, 4 s of hover and
    /// 10 s of descent, the eye at 50 ft.
    fn over_the_stern() -> Flight {
        Flight::from(-160.0, 0.0, 12.64)
            .leg(10.0, 10.0, 0.0, 0.0)
            .leg(6.0, 10.0, 0.0, 0.0)
            .leg(4.0, 0.0, 0.0, 0.0)
            .leg(10.0, 0.0, 0.0, -1.264)
    }

    #[test]
    fn a_landing_over_the_stern_has_a_level_and_a_hover_over_the_spot() {
        let flight = over_the_stern();
        let phases = flight.lands();
        for phase in ["hover_abeam", "cross"] {
            assert!(reason(&phases, phase).is_some(), "{phase}: {phases:?}");
        }
        assert_eq!(phases.absent_phases.len(), 2, "{phases:?}");
        let approach = phases.approach.unwrap();
        let level = phases.level_over_deck.unwrap();
        let hover = phases.hover_over_spot.unwrap();
        let descent = phases.vertical_descent.unwrap();
        assert_eq!(approach.end_basis, "level_start");
        assert_eq!(approach.end_time_dcs, level.interval.start_time_dcs);
        assert_eq!(level.interval.start_basis, "ramp");
        assert!((level.interval.start_time_dcs - 110.1).abs() < 2.0 * STEP_S);
        assert_eq!(level.interval.end_time_dcs, hover.interval.start_time_dcs);
        assert_eq!(hover.interval.end_time_dcs, descent.interval.start_time_dcs);
        assert_eq!(hover.interval.start_basis, "stopped_over_the_deck");
        assert!((hover.interval.duration_s - 4.0).abs() < 3.0 * STEP_S);
        assert!((level.eye_height_above_deck_ft.mean - 50.0).abs() < 0.1);
        assert!((hover.eye_height_above_deck_ft.mean - 50.0).abs() < 0.1);
        assert_eq!(level.starboard_of_tramline_m.max, 0.0);

        let report = report_of(&flight);
        let lines = report.display_lines(true);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(
            lines[0].starts_with(
                "Level over the deck: 5.9 s, eye 50 ft above deck (ref 50 ft, 50-50), off the"
            ),
            "{}",
            lines[0]
        );
        assert!(
            lines[1].starts_with("Hover over the spot: 3.9 s, eye 50 ft above deck"),
            "{}",
            lines[1]
        );
        assert_eq!(report.phase_at(112.0, true), Some("level_over_deck"));
        assert_eq!(report.phase_at(118.0, true), Some("hover_over_spot"));
        assert_eq!(report.phase_at(112.0, false), None);
        // The top view shows the whole deck, whatever the speed at the ramp.
        let fast = report_of(
            &Flight::from(-120.0, 0.0, 12.64)
                .leg(8.0, 15.0, 0.0, 0.0)
                .leg(4.0, 0.0, 0.0, 0.0)
                .leg(10.0, 0.0, 0.0, -1.264),
        );
        assert!((fast.terminal_series(true)[0].forward_of_spot_m + 59.29).abs() < 1.0);
        assert!(fast.terminal_series(false)[0].forward_of_spot_m > -1.0);
    }

    #[test]
    fn a_slow_creep_up_to_the_spot_is_not_the_hover_yet() {
        // The last 15 m at 1.5 m/s, then stopped for 3 s.
        let phases = Flight::from(-115.0, 0.0, 12.64)
            .leg(10.0, 10.0, 0.0, 0.0)
            .leg(10.0, 1.5, 0.0, 0.0)
            .leg(3.0, 0.0, 0.0, 0.0)
            .leg(10.0, 0.0, 0.0, -1.264)
            .lands();
        let hover = phases.hover_over_spot.unwrap();
        assert!(hover.distance_from_spot_m.max < 0.2, "{hover:?}");
        assert!((hover.interval.duration_s - 3.0).abs() < 3.0 * STEP_S);
        // Without a stop there is no hover: the level lasts until the descent.
        let phases = Flight::from(-115.0, 0.0, 12.64)
            .leg(12.0, 9.6, 0.0, 0.0)
            .leg(10.0, 0.0, 0.0, -1.264)
            .lands();
        assert!(phases.hover_over_spot.is_none(), "{phases:?}");
        assert_eq!(
            phases.level_over_deck.unwrap().interval.end_basis,
            "descent_start"
        );
    }

    #[test]
    fn a_hover_followed_by_a_departure_is_reported_without_a_landing() {
        let flight = Flight::from(-50.0, -20.0, 15.0)
            .leg(5.0, 10.0, 0.0, 0.0)
            .leg(6.0, 0.0, 0.0, 0.0)
            .leg(5.0, 20.0, 3.0, 2.0);
        let phases = detect(&flight.samples, None);
        let hover = phases.hover_abeam.unwrap();
        assert_eq!(hover.interval.end_basis, "last_slow_sample_abeam");
        assert!((hover.interval.duration_s - 6.0).abs() < 2.0 * STEP_S);
        assert_eq!(
            reason(&phases, "touchdown"),
            Some("no_accepted_touchdown_event")
        );
        assert_eq!(
            reason(&phases, "cross"),
            Some("no_movement_from_abeam_to_over_the_deck")
        );
        assert!(phases.vertical_descent.is_none());
    }

    #[test]
    fn a_phase_with_a_capture_gap_is_absent_and_not_bridged() {
        // Two seconds without a sample in the middle of the cross.
        let phases = nominal().without_samples_between(119.0, 121.0).lands();
        assert_eq!(
            reason(&phases, "cross"),
            Some("capture_gap_inside_the_phase")
        );
        assert!(phases.cross.is_none());
        assert!(phases.vertical_descent.is_some());
    }

    #[test]
    fn the_contact_is_read_before_a_late_touchdown_event() {
        // The wheels stop the aircraft over 0.2 s, then the event comes 0.8 s later.
        let phases = Flight::from(0.0, 0.0, 15.2)
            .leg(5.0, 0.0, 0.0, -3.0)
            .leg(0.2, 0.0, 0.0, -1.0)
            .leg(0.8, 0.0, 0.0, 0.0)
            .lands();
        let touchdown = phases.touchdown.unwrap();
        assert_eq!(touchdown.contact_basis, "settled_on_deck_before_the_event");
        assert!((touchdown.event.time_dcs - touchdown.contact_time_dcs - 0.75).abs() < 1e-6);
        // The event itself reads an aircraft at rest; the arrival was at 3 m/s.
        assert_eq!(touchdown.event.sink_rate_mps(), Some(0.0));
        assert_eq!(touchdown.before_contact.unwrap().sink_rate_mps, 3.0);
        assert_eq!(phases.vertical_descent.unwrap().max_sink_rate_mps, 3.0);
    }

    #[test]
    fn a_series_without_velocity_keeps_only_the_touchdown() {
        let mut flight = nominal();
        for sample in &mut flight.samples {
            sample.relative_velocity = None;
        }
        let phases = flight.lands();
        for phase in [
            "approach",
            "hover_abeam",
            "cross",
            "level_over_deck",
            "hover_over_spot",
            "vertical_descent",
        ] {
            assert_eq!(
                reason(&phases, phase),
                Some("relative_velocity_unavailable")
            );
        }
        let touchdown = phases.touchdown.unwrap();
        assert_eq!(touchdown.relative_horizontal_speed_mps, None);
        assert_eq!(touchdown.before_contact, None);
    }

    #[test]
    fn an_empty_series_reports_nothing_but_reasons() {
        let phases = detect(&[], None);
        assert_eq!(phases.absent_phases.len(), 7);
    }

    fn recorder() -> VstolRecorder {
        VstolRecorder::new(
            CarrierInfo::by_type("LHA_Tarawa").unwrap(),
            AirplaneInfo::by_type("AV8BNA").unwrap(),
        )
        .unwrap()
    }

    fn pair(time: f64, ship_speed: f64) -> (Transform, Transform) {
        let velocity = DVec3::new(0.0, 0.0, ship_speed);
        let at = |position| Transform {
            time,
            position: position + velocity * time,
            velocity,
            ..Transform::default()
        };
        (
            at(DVec3::zero()),
            at(DVec3::new(-20.0, 40.0, -400.0 + time * 0.1)),
        )
    }

    fn sample(time: f64, ship_speed: f64) -> TelemetrySample {
        let (carrier, plane) = pair(time, ship_speed);
        TelemetrySample::from_replay(carrier, plane, None)
    }

    /// A recorder in the groove whose series is `flight`, as `observe` would have kept it.
    fn recording(flight: &Flight) -> VstolRecorder {
        let mut recorder = recorder();
        recorder.recording = true;
        recorder.series = flight.samples.iter().copied().collect();
        recorder
    }

    /// A vertical descent onto the deck, then `seconds` resting on it.
    fn descent_then_rest(seconds: f64) -> Flight {
        Flight::from(0.0, 0.0, 10.0)
            .leg(5.0, 0.0, 0.0, -2.0)
            .leg(seconds, 0.0, 0.0, 0.0)
    }

    #[test]
    fn a_rest_on_the_deck_reads_as_the_contact_after_two_seconds() {
        assert_eq!(recording(&descent_then_rest(1.8)).settled_contact(), None);
        let flight = descent_then_rest(2.05);
        let settled = recording(&flight)
            .settled_contact()
            .expect("two seconds at rest on the deck");
        assert_eq!(settled.fall_through, None);
        assert_eq!(settled.rest_start_time_dcs, settled.contact.time_dcs);
        let contact = settled.contact;
        // The last 0.1 s of a 2 m/s descent lie within the 0.2 m band: the contact is dated up
        // to 0.1 s early.
        let wheels_on_deck = 100.0 + 5.0;
        assert!((wheels_on_deck - 0.1 - 1e-6..=wheels_on_deck).contains(&contact.time_dcs));
        assert!(contact.height_above_deck_m <= 0.2 + 1e-6);
    }

    #[test]
    fn a_rest_off_the_deck_or_under_it_is_no_contact() {
        // Hovering 8 m under the deck plane, as the AI does before DCS puts it back on the deck.
        let under = Flight::from(0.0, 0.0, 0.0)
            .leg(4.0, 0.0, 0.0, -2.0)
            .leg(3.0, 0.0, 0.0, 0.0);
        assert_eq!(recording(&under).settled_contact(), None);
        // Level with the deck plane, but beyond the deck edge.
        let beside = Flight::from(0.0, -30.0, 0.0).leg(3.0, 0.0, 0.0, 0.0);
        assert_eq!(recording(&beside).settled_contact(), None);
        // Within the deck edge (spot 7.5 is 3.1 m to port of the centerline).
        let edge = Flight::from(0.0, -14.0, 0.0).leg(3.0, 0.0, 0.0, 0.0);
        assert!(recording(&edge).settled_contact().is_some());
    }

    #[test]
    fn a_sinking_aircraft_or_a_capture_gap_restarts_the_rest() {
        // Sinking 0.2 m/s within 1 m of the deck is not a rest.
        let sinking = Flight::from(0.0, 0.0, 0.9).leg(4.0, 0.0, 0.0, -0.2);
        assert_eq!(recording(&sinking).settled_contact(), None);
        // Steps of a few centimetres, as DCS gives for an aircraft at rest, are one.
        let mut steps = descent_then_rest(3.0);
        for (index, sample) in steps.samples.iter_mut().rev().take(60).enumerate() {
            sample.height_above_deck_m = [0.04, 0.06, 0.15, 0.06][index / 3 % 4];
        }
        assert!(recording(&steps).settled_contact().is_some());
        // A capture gap longer than 300 ms restarts the two seconds.
        let gap = descent_then_rest(3.0).without_samples_between(106.0, 106.4);
        assert_eq!(recording(&gap).settled_contact(), None);
        let gap = descent_then_rest(4.5).without_samples_between(106.0, 106.4);
        let after_gap: Vec<f64> = gap
            .samples
            .iter()
            .map(|sample| sample.time_dcs)
            .filter(|time| *time > 106.2)
            .collect();
        // The rest starts again at the first sample after the gap.
        let contact = recording(&gap).settled_contact().unwrap().contact;
        assert_eq!(contact.time_dcs, after_gap[0]);
    }

    #[test]
    fn a_touchdown_already_established_reads_no_other_contact() {
        let flight = descent_then_rest(3.0);
        let mut recorder = recording(&flight);
        let settled = recorder.settled_contact().unwrap();
        let contact = settled.contact;
        recorder.settle_without_event(settled);
        assert_eq!(recorder.settled_contact(), None);
        let report = recorder.finish();
        assert_eq!(report.touchdown_source, Some(TOUCHDOWN_SOURCE_SETTLED));
        assert_eq!(report.deck_fall_through, None);
        let touchdown = report.phases.touchdown.unwrap();
        assert_eq!(touchdown.contact_basis, TOUCHDOWN_SOURCE_SETTLED);
        assert!((touchdown.contact_time_dcs - contact.time_dcs).abs() < 1e-9);
    }

    /// A 1 m/s descent that reaches the deck plane at 103 s, then, as DCS does with AI AV-8Bs,
    /// a fall 48 m through the deck and the aircraft put back on it at 111 s for `rest_s`.
    fn falls_through_the_deck(rest_s: f64) -> Flight {
        let mut flight = Flight::from(0.0, 0.0, 3.0)
            .leg(3.0, 0.0, 0.0, -1.0)
            .leg(8.0, 0.0, 0.0, -6.0);
        flight.height = 0.05;
        flight.leg(rest_s, 0.0, 0.0, 0.0)
    }

    #[test]
    fn a_landing_that_falls_through_the_deck_is_dated_where_it_reached_the_deck() {
        let flight = falls_through_the_deck(2.5);
        let mut recorder = recording(&flight);
        let settled = recorder.settled_contact().expect("put back and resting");
        let fall = settled.fall_through.expect("fell through the deck");
        // The first sample at or under the deck plane, not the put-back 8 s later.
        assert!((103.0 - 1e-6..=103.05 + 1e-6).contains(&settled.contact.time_dcs));
        assert!(settled.contact.height_above_deck_m <= 0.0);
        assert_eq!(fall.deck_reached_time_dcs, settled.contact.time_dcs);
        assert!((fall.lowest_height_above_deck_m + 48.0).abs() < 0.1);
        assert!((fall.put_back_time_dcs.unwrap() - 111.05).abs() < 1e-6);
        assert_eq!(settled.rest_start_time_dcs, fall.put_back_time_dcs.unwrap());

        recorder.settle_without_event(settled);
        recorder.aircraft_velocity_seen = true;
        let report = recorder.finish();
        assert_eq!(report.deck_fall_through, Some(fall));
        let touchdown = report.phases.touchdown.unwrap();
        assert_eq!(touchdown.contact_basis, CONTACT_BASIS_DECK_REACHED);
        assert_eq!(touchdown.contact_time_dcs, settled.contact.time_dcs);
        // The fall is left out of the series, and the descent ends at the contact.
        assert!(report
            .series
            .iter()
            .all(|sample| sample.time_dcs < settled.contact.time_dcs));
        let before = touchdown.before_contact.unwrap();
        assert!((before.sink_rate_mps - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_fall_through_the_deck_hidden_by_a_capture_gap_keeps_the_rest_as_contact() {
        let flight = falls_through_the_deck(2.5).without_samples_between(102.9, 103.6);
        let settled = recording(&flight).settled_contact().unwrap();
        assert_eq!(settled.fall_through, None);
        assert_eq!(settled.contact.time_dcs, settled.rest_start_time_dcs);
    }

    #[test]
    fn a_touchdown_event_under_the_deck_is_dated_where_the_aircraft_reached_it() {
        // DCS sent the event 8 m under the deck, 1.3 s into the fall (first capture).
        let flight = Flight::from(0.0, 0.0, 3.0)
            .leg(3.0, 0.0, 0.0, -1.0)
            .leg(1.35, 0.0, 0.0, -6.0);
        let phases = detect(&flight.samples, flight.samples.last().copied());
        let touchdown = phases.touchdown.unwrap();
        assert_eq!(touchdown.contact_basis, CONTACT_BASIS_DECK_REACHED);
        assert!((103.0 - 1e-6..=103.05 + 1e-6).contains(&touchdown.contact_time_dcs));
        assert!((touchdown.before_contact.unwrap().sink_rate_mps - 1.0).abs() < 1e-6);

        let mut recorder = recording(&flight);
        recorder.touchdown = flight.samples.last().copied();
        recorder.touchdown_source = Some(TOUCHDOWN_SOURCE_DCS_EVENT);
        let report = recorder.finish();
        let fall = report.deck_fall_through.unwrap();
        assert_eq!(fall.deck_reached_time_dcs, touchdown.contact_time_dcs);
        assert!((fall.lowest_height_above_deck_m + 8.1).abs() < 0.1);
        assert_eq!(fall.put_back_time_dcs, None);

        // An event on the deck keeps its reading.
        let phases = Flight::from(0.0, 0.0, 3.0).leg(3.0, 0.0, 0.0, -1.0).lands();
        assert_ne!(
            phases.touchdown.unwrap().contact_basis,
            CONTACT_BASIS_DECK_REACHED
        );
    }

    /// A recorder in the groove whose latest samples are those of `flight`.
    fn holding(flight: &Flight) -> VstolRecorder {
        let mut recorder = recorder();
        recorder.recording = true;
        recorder.recent = flight
            .samples
            .iter()
            .rev()
            .take(RECENT_SAMPLES)
            .rev()
            .copied()
            .collect();
        recorder
    }

    #[test]
    fn a_slow_aircraft_near_the_deck_is_holding_however_far_from_the_spot() {
        // The AI in a crosswind: 15 m above the deck, 141 m forward and 73 m to port of the
        // spot, drifting at 3 m/s, then out to about 420 m from the spot 7 m above the deck at
        // 1.5 m/s before coming back to land (21 December 2026).
        let drifting = Flight::from(141.0, -73.0, 15.0).leg(3.0, 1.0, -2.8, -0.2);
        let now = drifting.time;
        assert!(holding(&drifting).holding_near_the_deck(now));
        let wandering = Flight::from(197.0, -371.0, 7.0).leg(3.0, 0.0, -1.5, 0.0);
        assert!(holding(&wandering).holding_near_the_deck(wandering.time));
        // Sitting on the deck far forward.
        let parked = Flight::from(141.0, -12.0, 0.0).leg(3.0, 0.0, 0.0, 0.0);
        assert!(holding(&parked).holding_near_the_deck(parked.time));
        // Coming back at 59 m/s, reached in one sample, from 365 m to port of the ship.
        let returning = Flight::from(197.0, -368.0, 5.0)
            .leg(2.0, 0.0, -1.4, 0.0)
            .leg(0.2, 0.0, 59.0, 0.0);
        assert!(holding(&returning).holding_near_the_deck(returning.time));
        // Leaving: faster than 10 m/s away from the spot, higher than 60 m, or farther than
        // 600 m.
        let fast = Flight::from(141.0, -73.0, 15.0).leg(3.0, 12.0, 0.0, 0.0);
        assert!(!holding(&fast).holding_near_the_deck(fast.time));
        let closer_but_high = Flight::from(141.0, -73.0, 61.0).leg(3.0, -12.0, 0.0, 0.0);
        assert!(!holding(&closer_but_high).holding_near_the_deck(closer_but_high.time));
        let high = Flight::from(141.0, -73.0, 61.0).leg(3.0, 0.0, 0.0, 0.0);
        assert!(!holding(&high).holding_near_the_deck(high.time));
        let far = Flight::from(601.0, 0.0, 15.0).leg(3.0, 0.0, 0.0, 0.0);
        assert!(!holding(&far).holding_near_the_deck(far.time));
        // No recent sample, or none yet.
        assert!(!holding(&drifting).holding_near_the_deck(now + 0.5));
        assert!(!recorder().holding_near_the_deck(now));
        let short = Flight::from(141.0, -73.0, 15.0).leg(0.5, 0.0, 0.0, 0.0);
        assert!(!holding(&short).holding_near_the_deck(short.time));
    }

    #[test]
    fn an_arrested_recovery_has_no_recorder() {
        assert!(VstolRecorder::new(
            CarrierInfo::by_type("CVN_71").unwrap(),
            AirplaneInfo::by_type("FA-18C_hornet").unwrap(),
        )
        .is_none());
    }

    #[test]
    fn before_groove_entry_only_a_stay_near_the_deck_is_recorded() {
        // The aircraft `height_m` above the water, `astern_m` behind the ship.
        let at = |time: f64, height_m: f64, astern_m: f64| {
            let (carrier, mut plane) = pair(time, 8.0);
            plane.position.y = height_m;
            plane.position.z = carrier.position.z - astern_m;
            TelemetrySample::from_replay(carrier, plane, None)
        };
        let mut recorder = recorder();
        recorder.observe(&at(0.0, 60.0, 900.0));
        recorder.observe(&at(0.1, 150.0, 100.0));
        assert!(recorder.series.is_empty(), "far, then high");
        recorder.observe(&at(0.2, 60.0, 100.0));
        recorder.observe(&at(0.3, 60.0, 100.0));
        assert_eq!(recorder.series.len(), 2, "near the deck");
        // Leaving forgets the stay, as after a take-off; the groove then starts afresh.
        recorder.observe(&at(0.4, 60.0, 900.0));
        assert!(recorder.series.is_empty());
        recorder.enter_groove(&at(0.5, 80.0, 1_300.0));
        recorder.observe(&at(0.6, 80.0, 1_295.0));
        assert_eq!(recorder.series.len(), 2);
        assert_eq!(recorder.series[0].time_dcs, 0.5);
    }

    #[test]
    fn the_series_is_bounded_and_keeps_the_newest_samples() {
        let mut recorder = recorder();
        recorder.enter_groove(&sample(0.0, 8.0));
        for index in 1..MAX_VSTOL_SAMPLES + 5 {
            recorder.observe(&sample(index as f64 * STEP_S, 8.0));
        }
        let report = recorder.finish();
        assert_eq!(report.series.len(), MAX_VSTOL_SAMPLES);
        assert_eq!(report.series_truncated_samples, 5);
        assert!((report.series[0].time_dcs - 5.0 * STEP_S).abs() < 1e-9);
        let approach = report.phases.approach.unwrap();
        assert_eq!(approach.start_basis, "oldest_retained_sample");
    }

    #[test]
    fn only_samples_captured_up_to_the_touchdown_are_kept_whatever_their_arrival_order() {
        let mut recorder = recorder();
        recorder.enter_groove(&sample(10.0, 8.0));
        recorder.observe(&sample(10.1, 8.0));
        recorder.observe(&sample(10.4, 8.0));
        let (carrier, plane) = pair(10.3, 8.0);
        recorder.touchdown(&carrier, &plane);
        assert_eq!(recorder.finish().series.len(), 2);

        // The event arrives before the buffered samples that precede it.
        let mut recorder = self::recorder();
        recorder.enter_groove(&sample(10.0, 8.0));
        recorder.touchdown(&carrier, &plane);
        recorder.observe(&sample(10.2, 8.0));
        recorder.observe(&sample(10.4, 8.0));
        let times: Vec<f64> = recorder
            .finish()
            .series
            .iter()
            .map(|sample| sample.time_dcs)
            .collect();
        assert_eq!(times, [10.0, 10.2]);
    }

    /// The report `finish` gives for `flight`, landed with a DCS event on its last sample.
    fn report_of(flight: &Flight) -> VstolPhaseReport {
        let mut recorder = recording(flight);
        recorder.aircraft_velocity_seen = true;
        recorder.touchdown = flight.samples.last().copied();
        recorder.touchdown_source = Some(TOUCHDOWN_SOURCE_DCS_EVENT);
        recorder.finish()
    }

    #[test]
    fn each_phase_of_a_nominal_landing_reads_as_one_line() {
        let lines = report_of(&nominal()).display_lines(false);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(
            lines[0].starts_with("Hover abeam: 4.9 s at 121 ft MSL (ref 120 ft"),
            "{}",
            lines[0]
        );
        assert!(
            lines[1].starts_with("Cross: 10.0 s at 49 ft above deck (ref 50 ft"),
            "{}",
            lines[1]
        );
        assert!(lines[1].ends_with("drift 0.0 m forward"), "{}", lines[1]);
        assert!(
            lines[2].starts_with("Vertical descent: 10.0 s from 49 ft above deck, sink 1.5 m/s"),
            "{}",
            lines[2]
        );
        assert!(
            lines[3].starts_with("Touchdown: sink 1.5 m/s, drift 0.0 m/s forward"),
            "{}",
            lines[3]
        );
        assert!(!lines
            .iter()
            .any(|line| line.contains("OK") || line.contains("pts")));
    }

    #[test]
    fn a_missing_phase_reads_with_its_reason() {
        let flight = Flight::from(-100.0, -20.0, 15.0)
            .leg(10.0, 10.0, 0.0, 0.0)
            .leg(10.0, 0.0, 0.0, -1.5);
        let report = report_of(&flight);
        let cross = reason(&report.phases, "cross").expect("no cross was flown");
        assert_eq!(
            report.display_lines(false)[1],
            format!("Cross: not identified ({})", plain(cross))
        );
        let mut recorder = recording(&flight);
        recorder.aircraft_velocity_seen = true;
        let unlanded = recorder.finish().display_lines(false);
        assert_eq!(
            unlanded[3],
            "Touchdown: not identified (no accepted touchdown event)"
        );
    }

    #[test]
    fn the_top_view_starts_where_the_aircraft_arrives_slow_and_low() {
        let flight = Flight::from(-170.0, -20.0, 15.0)
            .leg(10.0, 15.0, 0.0, 0.0)
            .leg(5.0, 0.0, 0.0, 0.0)
            .leg(10.0, 0.0, 2.0, 0.0)
            .leg(10.0, 0.0, 0.0, -1.5);
        let report = report_of(&flight);
        let terminal = report.terminal_series(false);
        // The 15 m/s approach leg is left out, the hover onwards is kept.
        assert!(
            (terminal[0].time_dcs - 110.05).abs() < 1e-9,
            "{}",
            terminal[0].time_dcs
        );
        assert_eq!(terminal.last(), report.series.last());
        assert_eq!(
            report.phase_at(terminal[1].time_dcs, false),
            Some("hover_abeam")
        );

        let mut without_velocity = flight;
        for sample in &mut without_velocity.samples {
            sample.relative_velocity = None;
        }
        // Without velocities: the stretch within 250 m of the spot, here the whole series.
        let report = report_of(&without_velocity);
        assert_eq!(report.terminal_series(false).len(), report.series.len());
    }

    #[test]
    fn invalid_and_extrapolated_samples_are_counted_and_left_out() {
        let mut recorder = recorder();
        recorder.enter_groove(&sample(10.0, 8.0));
        let mut invalid = sample(10.1, 8.0);
        invalid.invalid_reason = Some(crate::telemetry::TelemetryInvalidReason::ExcessiveSkew);
        recorder.observe(&invalid);
        let mut extrapolated = sample(10.2, 8.0);
        extrapolated.method = AlignmentMethod::ExtrapolatedCarrier;
        recorder.observe(&extrapolated);
        let report = recorder.finish();
        assert_eq!(report.series.len(), 1);
        assert_eq!(report.series_skipped_invalid_samples, 1);
        assert_eq!(report.series_skipped_extrapolated_samples, 1);
    }

    #[test]
    fn a_source_without_velocity_never_reads_as_a_speed_of_zero() {
        let strip = |mut sample: TelemetrySample, aircraft: bool, ship: bool| {
            if aircraft {
                sample.plane.velocity = DVec3::zero();
            }
            if ship {
                sample.carrier.velocity = DVec3::zero();
            }
            sample
        };
        for (aircraft, ship, status) in [
            (false, false, "measured"),
            (true, true, "unavailable_no_aircraft_velocity"),
            (false, true, "unavailable_no_ship_velocity"),
        ] {
            let mut recorder = recorder();
            recorder.enter_groove(&strip(sample(10.0, 8.0), aircraft, ship));
            recorder.observe(&strip(sample(10.9, 8.0), aircraft, ship));
            let event = strip(sample(11.0, 8.0), aircraft, ship);
            recorder.touchdown(&event.carrier, &event.plane);
            let report = recorder.finish();
            assert_eq!(report.relative_velocity_status, status);
            let measured = status == "measured";
            assert!(report
                .series
                .iter()
                .all(|sample| sample.relative_velocity.is_some() == measured));
            let touchdown = report.phases.touchdown.unwrap();
            assert_eq!(touchdown.relative_horizontal_speed_mps.is_some(), measured);
        }
    }
}
