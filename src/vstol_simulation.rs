//! Deterministic AV-8B / LHA Tarawa passes, flown through the real `Track`: a Case 1 pass from
//! the downwind leg to the vertical landing, and Case 3 straight-in passes from 2.9 NM.
//!
//! The pattern numbers are those of NAVAIR 00-80T-111 section 6.3 (Case 1 recovery): abeam at
//! 0.8 to 1.0 DME and 600 ft, the 90 at 400 to 450 ft, a groove of one-half to three-quarters
//! of a nautical mile flown at 300 to 350 ft, a 3 degree glide slope to 120 ft abeam the landing
//! spot, a deceleration down the port side one aircraft width from the deck edge, a level cross
//! and a vertical landing.
//!
//! This is a geometric simulation. It shows how the tracker reads such a trajectory; it proves
//! nothing about what DCS delivers (event order, telemetry cadence, carrier position steps).
//! The manual gives no turn geometry, so two shapes are assumed here and stated where they are
//! built: the approach turn is a half circle in the ship's frame, and the groove is flown with a
//! constant deceleration that stops the aircraft abeam the spot.
//!
//! The Case 3 passes (`CaseThreePass`) follow NAVAIR 00-80T-111 section 6.5: a straight final on
//! the base recovery course, hover stop at 0.5 to 0.8 DME, then either over the stern on the
//! tramline, the pilot's eye 50 ft above the deck from the ramp to the spot, or offset to port, not
//! before the "Ball" call (1 to 2 NM), down to 120 ft abeam the spot. Lateral positions, the shape
//! of the offset and the deceleration are assumed; the ramp, the angle of the ball and the pilot's
//! eye are those of the DCS files.

use std::f64::consts::PI;

use ultraviolet::{DRotor3, DVec3};

use crate::data::{AirplaneInfo, CarrierInfo, CarrierRecovery, AV8B_PILOT_EYE_ABOVE_ORIGIN_M};
use crate::grading::{
    ApproachZone, CorrectionQuality, EpisodeSeverity, GradingAxis, PassGrade, SpotGrade,
};
use crate::track::{Completeness, GateStatus, Grading, Track, TrackResult};
use crate::transform::Transform;
use crate::vstol_grading::ApproachAxis;
use crate::vstol_phases::VstolPhaseReport;

const NM: f64 = 1_852.0;
const FT: f64 = 0.3048;
const SAMPLE_PERIOD_S: f64 = 0.05;

/// One simulated pass. Distances along the ship's course are measured astern of the landing
/// spot station, as the tracker does.
#[derive(Debug, Clone, Copy)]
struct CaseOnePass {
    ship_heading_deg: f64,
    ship_speed_mps: f64,
    /// Lateral distance of the downwind leg from the ship's centreline.
    abeam_distance_nm: f64,
    /// Groove and hover on the tramline instead of the port axis.
    over_the_stern: bool,
    /// Distance astern of the spot at which the aircraft rolls out wings level on the axis.
    groove_length_nm: f64,
    /// Altitude held from roll-out until the 3 degree glide slope is intercepted. A roll-out
    /// that is already under the glide slope starts on it instead.
    groove_altitude_ft: f64,
    /// Where the pilot reference touches down, forward of the spot.
    touchdown_past_spot_m: f64,
    /// Height gained above the glide slope over the last 400 m, then held in the hover and the
    /// cross. The distance gates are all further out and do not see it.
    ballooned_ft: f64,
    hover_s: f64,
    /// After stopping abeam the spot, the aircraft slides this far forward at walking pace
    /// (about 3 m/s at most) and hovers there, as AI AV-8Bs did in a crosswind.
    hover_ahead_m: f64,
    /// Fore-and-aft wander of the hover: amplitude of one sine cycle.
    hover_wander_m: f64,
    /// Forward drift at the middle of the cross, corrected by its end.
    cross_bulge_m: f64,
    descent_s: f64,
    /// Nose offset from the ship's heading, from the hover to the landing.
    nose_offset_deg: f64,
    /// Delay of the DCS touchdown event after the contact.
    event_delay_s: f64,
    /// How long before the sample captured with it the touchdown event reaches the tracker, as
    /// when buffered telemetry is delivered late.
    event_lead_s: f64,
    /// DCS calls a waveoff this long before the contact; the pilot lands anyway.
    waveoff_call_before_contact_s: Option<f64>,
    /// DCS sends a touchdown event (and its duplicate); without one, the tracker must read the
    /// landing from the aircraft resting on the deck.
    touchdown_event: bool,
    /// Time the aircraft is still recorded on the deck after the contact.
    on_deck_s: f64,
    /// As DCS did with AI AV-8Bs: once on the deck, the aircraft falls 48 m through it for this
    /// long, then is put back on it for `on_deck_s`.
    fall_through_s: Option<f64>,
    /// The tracker is given one sample in this many: 2 is the 10 Hz of the unary source.
    sample_every: usize,
}

impl CaseOnePass {
    fn textbook() -> Self {
        Self {
            ship_heading_deg: 0.0,
            ship_speed_mps: 15.0 * NM / 3_600.0,
            abeam_distance_nm: 0.9,
            over_the_stern: false,
            groove_length_nm: 0.75,
            groove_altitude_ft: 350.0,
            touchdown_past_spot_m: 0.0,
            ballooned_ft: 0.0,
            hover_s: 3.0,
            hover_ahead_m: 0.0,
            hover_wander_m: 0.0,
            cross_bulge_m: 0.0,
            descent_s: 10.0,
            nose_offset_deg: 0.0,
            event_delay_s: 0.0,
            event_lead_s: 0.0,
            waveoff_call_before_contact_s: None,
            touchdown_event: true,
            on_deck_s: 3.0,
            fall_through_s: None,
            sample_every: 1,
        }
    }
}

/// Aircraft state relative to the ship: metres forward of the ship origin, metres to starboard
/// of its centreline, altitude above the water.
#[derive(Debug, Clone, Copy)]
struct ShipRelative {
    forward_m: f64,
    starboard_m: f64,
    altitude_m: f64,
    roll_deg: f64,
    /// Nose held on the ship's heading (hover, cross, landing) instead of along the flight path.
    nose_on_ship_heading: bool,
    on_deck: bool,
}

fn smoothstep(ratio: f64) -> f64 {
    let ratio = ratio.clamp(0.0, 1.0);
    ratio * ratio * (3.0 - 2.0 * ratio)
}

fn lerp(from: f64, to: f64, ratio: f64) -> f64 {
    from + (to - from) * ratio
}

/// The whole pass in the ship's frame, one state per sample.
fn ship_relative_path(
    pass: &CaseOnePass,
    carrier_info: &CarrierInfo,
    plane_info: &AirplaneInfo,
) -> Vec<ShipRelative> {
    let CarrierRecovery::Vstol {
        landing_point,
        approach_axis_port_m,
        target_altitude_ft,
        ramp_astern_of_spot_m,
        ..
    } = &carrier_info.recovery
    else {
        unreachable!("the simulation flies a V/STOL carrier")
    };
    let glide_slope_tan = plane_info.glide_slope.to_radians().tan();
    // Over the stern, 3 degrees to the eye 50 ft above the deck at the ramp, then level.
    let (hover_altitude_m, slope_foot_m) = if pass.over_the_stern {
        (
            landing_point.y + 50.0 * FT - AV8B_PILOT_EYE_ABOVE_ORIGIN_M,
            *ramp_astern_of_spot_m,
        )
    } else {
        (target_altitude_ft * FT, 0.0)
    };
    let glide_slope_altitude_m =
        |astern_m: f64| hover_altitude_m + (astern_m - slope_foot_m).max(0.0) * glide_slope_tan;

    let station_m = landing_point.z;
    let axis_m = if pass.over_the_stern {
        landing_point.x - plane_info.landing_reference.x
    } else {
        -approach_axis_port_m
    };
    let downwind_m = -pass.abeam_distance_nm * NM;
    let groove_m = pass.groove_length_nm * NM;
    let roll_out_altitude_m = (pass.groove_altitude_ft * FT).min(glide_slope_altitude_m(groove_m));
    let abeam_altitude_m = 600.0 * FT;
    let ninety_altitude_m = 425.0 * FT;

    let mut path = Vec::new();
    let flying = |forward_m, starboard_m, altitude_m, roll_deg| ShipRelative {
        forward_m,
        starboard_m,
        altitude_m,
        roll_deg,
        nose_on_ship_heading: false,
        on_deck: false,
    };

    // Downwind at 600 ft, from ahead of the ship to the start of the approach turn.
    let downwind_speed_mps = 70.0;
    let mut astern_m = -700.0;
    while astern_m < groove_m {
        path.push(flying(
            station_m - astern_m,
            downwind_m,
            abeam_altitude_m,
            0.0,
        ));
        astern_m += downwind_speed_mps * SAMPLE_PERIOD_S;
    }

    // Approach turn. Assumed shape: a half circle in the ship's frame whose diameter is the
    // lateral distance between the downwind leg and the approach axis, ending wings level on
    // the axis at the groove length. It descends to the 90 then to the roll-out altitude.
    let turn_radius_m = (axis_m - downwind_m) / 2.0;
    let turn_speed_mps = 60.0;
    let mut turned_rad = 0.0;
    while turned_rad < PI {
        let altitude_m = if turned_rad <= PI / 2.0 {
            lerp(abeam_altitude_m, ninety_altitude_m, turned_rad / (PI / 2.0))
        } else {
            lerp(
                ninety_altitude_m,
                roll_out_altitude_m,
                (turned_rad - PI / 2.0) / (PI / 2.0),
            )
        };
        path.push(flying(
            station_m - groove_m - turn_radius_m * turned_rad.sin(),
            downwind_m + turn_radius_m * (1.0 - turned_rad.cos()),
            altitude_m,
            -22.0,
        ));
        turned_rad += turn_speed_mps * SAMPLE_PERIOD_S / turn_radius_m;
    }

    // Groove. Assumed shape: constant deceleration from the turn speed to a stop abeam the
    // spot, on the axis, level until the glide slope is intercepted and on it afterwards.
    let groove_duration_s = 2.0 * groove_m / turn_speed_mps;
    let mut elapsed_s = 0.0;
    while elapsed_s < groove_duration_s {
        let astern_m = groove_m * (1.0 - elapsed_s / groove_duration_s).powi(2);
        path.push(flying(
            station_m - astern_m,
            axis_m,
            roll_out_altitude_m.min(glide_slope_altitude_m(astern_m))
                + pass.ballooned_ft * FT * smoothstep(1.0 - astern_m / 400.0),
            0.0,
        ));
        elapsed_s += SAMPLE_PERIOD_S;
    }

    // Hover abeam the spot, then a level cross to the point where the pilot reference of an
    // aircraft aligned with the ship sits on the spot, then the vertical landing.
    let hovering = |forward_m, starboard_m, altitude_m, on_deck| ShipRelative {
        forward_m,
        starboard_m,
        altitude_m,
        roll_deg: 0.0,
        nose_on_ship_heading: true,
        on_deck,
    };
    let touchdown_forward_m =
        station_m + pass.touchdown_past_spot_m - plane_info.landing_reference.z;
    let touchdown_starboard_m = landing_point.x - plane_info.landing_reference.x;
    let touchdown_altitude_m = landing_point.y - plane_info.landing_reference.y;
    let hover_altitude_m = hover_altitude_m + pass.ballooned_ft * FT;
    let steps = |seconds: f64| (seconds / SAMPLE_PERIOD_S).round() as usize;
    let slide_s = pass.hover_ahead_m / 2.0;
    for step in 1..=steps(slide_s) {
        let ratio = smoothstep(step as f64 / steps(slide_s) as f64);
        path.push(hovering(
            station_m + pass.hover_ahead_m * ratio,
            axis_m,
            hover_altitude_m,
            false,
        ));
    }
    let station_m = station_m + pass.hover_ahead_m;
    for step in 0..steps(pass.hover_s) {
        let cycle = 2.0 * PI * step as f64 / steps(pass.hover_s) as f64;
        path.push(hovering(
            station_m + pass.hover_wander_m * cycle.sin(),
            axis_m,
            hover_altitude_m,
            false,
        ));
    }
    for step in 1..=steps(8.0) {
        let ratio = smoothstep(step as f64 / steps(8.0) as f64);
        path.push(hovering(
            lerp(station_m, touchdown_forward_m, ratio)
                + pass.cross_bulge_m * (PI * ratio).sin().powi(2),
            lerp(axis_m, touchdown_starboard_m, ratio),
            hover_altitude_m,
            false,
        ));
    }
    for step in 1..=steps(pass.descent_s) {
        let ratio = step as f64 / steps(pass.descent_s) as f64;
        path.push(hovering(
            touchdown_forward_m,
            touchdown_starboard_m,
            lerp(hover_altitude_m, touchdown_altitude_m, ratio),
            step == steps(pass.descent_s),
        ));
    }
    if let Some(fall_s) = pass.fall_through_s {
        for step in 1..=steps(fall_s) {
            let ratio = step as f64 / steps(fall_s) as f64;
            path.push(hovering(
                touchdown_forward_m,
                touchdown_starboard_m,
                touchdown_altitude_m - 48.0 * ratio * ratio,
                false,
            ));
        }
    }
    for _ in 0..steps(pass.on_deck_s) {
        path.push(hovering(
            touchdown_forward_m,
            touchdown_starboard_m,
            touchdown_altitude_m,
            true,
        ));
    }
    path
}

/// What the pass produced, with the reading of the second `Land` event DCS sends for one
/// V/STOL landing.
struct Flown {
    result: TrackResult,
    duplicate_land_accepted: bool,
    /// Time of the contact sample.
    contact_time_s: f64,
    /// Time of the sample after which the tracker stopped, if it did.
    ended_at_s: Option<f64>,
}

fn fly(pass: CaseOnePass) -> Flown {
    let carrier_info = CarrierInfo::by_type("LHA_Tarawa").unwrap();
    let plane_info = AirplaneInfo::by_type("AV8BNA").unwrap();
    fly_path(pass, ship_relative_path(&pass, carrier_info, plane_info))
}

/// Fly `path` with the ship, the touchdown events and the DCS calls of `pass`.
fn fly_path(pass: CaseOnePass, path: Vec<ShipRelative>) -> Flown {
    fly_path_under(pass, path, crate::config::EffectiveConfig::compiled())
}

fn fly_path_under(
    pass: CaseOnePass,
    path: Vec<ShipRelative>,
    config: crate::config::EffectiveConfig,
) -> Flown {
    let carrier_info = CarrierInfo::by_type("LHA_Tarawa").unwrap();
    let plane_info = AirplaneInfo::by_type("AV8BNA").unwrap();

    let heading_rad = pass.ship_heading_deg.to_radians();
    let ship_forward = DVec3::new(heading_rad.sin(), 0.0, heading_rad.cos());
    let ship_starboard = DVec3::new(heading_rad.cos(), 0.0, -heading_rad.sin());
    let ship_velocity = ship_forward * pass.ship_speed_mps;
    let ship_at = |time: f64| Transform {
        time,
        position: ship_velocity * time,
        heading: pass.ship_heading_deg,
        yaw: pass.ship_heading_deg,
        forward: ship_forward,
        rotation: DRotor3::from_euler_angles(0.0, 0.0, -heading_rad),
        velocity: ship_velocity,
        ..Transform::default()
    };
    let world_position = |index: usize| {
        let state = path[index];
        let ship = ship_velocity * (index as f64 * SAMPLE_PERIOD_S);
        let mut position =
            ship + ship_forward * state.forward_m + ship_starboard * state.starboard_m;
        position.y = state.altitude_m;
        position
    };

    let plane_at = |index: usize| {
        let state = path[index];
        let position = world_position(index);
        let velocity = if index == 0 {
            (world_position(1) - position) / SAMPLE_PERIOD_S
        } else {
            (position - world_position(index - 1)) / SAMPLE_PERIOD_S
        };
        let plane_heading_deg = if state.nose_on_ship_heading {
            (pass.ship_heading_deg + pass.nose_offset_deg).rem_euclid(360.0)
        } else {
            velocity.x.atan2(velocity.z).to_degrees().rem_euclid(360.0)
        };
        let plane_heading_rad = plane_heading_deg.to_radians();
        Transform {
            time: index as f64 * SAMPLE_PERIOD_S,
            position,
            alt: position.y,
            heading: plane_heading_deg,
            yaw: plane_heading_deg,
            roll: state.roll_deg,
            forward: DVec3::new(plane_heading_rad.sin(), 0.0, plane_heading_rad.cos()),
            rotation: DRotor3::from_euler_angles(
                -state.roll_deg.to_radians(),
                0.0,
                -plane_heading_rad,
            ),
            velocity,
            aoa: 11.0,
            ..Transform::default()
        }
    };

    let samples = |seconds: f64| (seconds / SAMPLE_PERIOD_S).round() as usize;
    let contact = path
        .iter()
        .position(|state| state.on_deck)
        .expect("the simulated pass never reached the deck");
    let event = contact + samples(pass.event_delay_s);
    // DCS sends a second `Land` for one V/STOL landing, one second later here.
    let duplicate_event = event + samples(1.0);
    let event_arrival = event - samples(pass.event_lead_s);
    let waveoff_call = pass
        .waveoff_call_before_contact_s
        .map(|before| contact - samples(before));

    let mut track = Track::new("pilot", carrier_info, plane_info);
    track.set_grading_config(config);
    let mut duplicate_land_accepted = false;
    let mut ended_at_s = None;
    for index in (0..path.len()).step_by(pass.sample_every) {
        let time = index as f64 * SAMPLE_PERIOD_S;
        let carrier = ship_at(time);
        let plane = plane_at(index);
        let land = |track: &mut Track, event: usize| {
            track.landed(&ship_at(event as f64 * SAMPLE_PERIOD_S), &plane_at(event))
        };
        if waveoff_call == Some(index) {
            assert!(track.set_dcs_grading("LSO: GRADE:WO WO(AFU)IC".to_string()));
        }
        if pass.touchdown_event && pass.event_lead_s > 0.0 && index == event_arrival {
            assert!(land(&mut track, event), "touchdown event refused");
        }
        if !track.next(&carrier, &plane, None) {
            // Only a landing read from the deck ends the recording on its own, after a while.
            assert!(
                !pass.touchdown_event && index > contact,
                "the track ended at {time:.2} s, before the pass was over"
            );
            ended_at_s = Some(time);
            break;
        }
        if pass.touchdown_event && pass.event_lead_s == 0.0 && index == event_arrival {
            assert!(land(&mut track, event), "touchdown event refused");
        }
        if pass.touchdown_event && index == duplicate_event {
            duplicate_land_accepted = land(&mut track, event);
        }
    }
    Flown {
        result: track.finish(),
        duplicate_land_accepted,
        contact_time_s: contact as f64 * SAMPLE_PERIOD_S,
        ended_at_s,
    }
}

fn points(flown: &Flown) -> f64 {
    flown
        .result
        .grade_points
        .expect("a graded recovered pass earns points")
}

/// The former V/STOL grade (mean of the gates plus the spot bonus), kept beside the production
/// grade for comparison.
fn former(flown: &Flown) -> &crate::vstol_grading::VstolGateGrade {
    flown
        .result
        .vstol_gate_grade
        .as_ref()
        .expect("a V/STOL pass carries its former gate grade")
}

/// The former grade: approach grade of the gates, final grade and points with the spot bonus.
fn assert_former(flown: &Flown, approach: PassGrade, grade: PassGrade, points: f64, what: &str) {
    let former = former(flown);
    assert_eq!(former.approach_grade, approach.label(), "{what}");
    assert_eq!(former.grade, grade.label(), "{what}");
    assert_close(
        former.points.expect("the former grade had points"),
        points,
        what,
    );
}

/// The production grade and its points.
fn assert_grade(flown: &Flown, grade: PassGrade, what: &str) {
    assert_eq!(
        flown.result.pass_grade, grade,
        "{what}: {}",
        flown.result.grade_reason
    );
    assert_close(points(flown), grade.points().unwrap(), what);
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "{what}: {actual}, expected {expected}"
    );
}

#[test]
fn textbook_pass_is_recovered_on_the_spot_with_three_valid_gates() {
    let flown = fly(CaseOnePass::textbook());
    let result = &flown.result;

    assert!(matches!(result.grading, Grading::Recovered { .. }));
    assert_eq!(
        result.telemetry_quality.completeness,
        Completeness::Complete
    );
    let gates = &result.gate_deviations;
    for (name, datum, quality) in [
        (
            "3/4",
            &gates.at_three_quarter_nm,
            &gates.three_quarter_quality,
        ),
        ("1/2", &gates.at_half_nm, &gates.half_quality),
        ("1/4", &gates.at_quarter_nm, &gates.quarter_quality),
    ] {
        assert_eq!(quality.status, GateStatus::Valid, "{name} NM gate");
        let datum = datum.as_ref().expect("a valid gate keeps its reading");
        assert!(
            datum.gs_deviation_deg.abs() < 0.5,
            "{name} NM glide slope: {}",
            datum.gs_deviation_deg
        );
        assert!(
            datum.lineup_deg.abs() < 0.1,
            "{name} NM lineup: {}",
            datum.lineup_deg
        );
    }
    assert_grade(&flown, PassGrade::Perfect, "textbook pass");
    assert_eq!(result.approach_grade, PassGrade::Perfect);
    // The former rule read it OK, with the spot bonus making up the fifth point.
    assert_former(&flown, PassGrade::Ok, PassGrade::Ok, 5.0, "former grade");

    assert_eq!(result.spot_grade, Some(SpotGrade::A));
    let spot_distance_m = result.spot_distance_m.expect("spot distance measured");
    assert!(spot_distance_m < 0.01, "{spot_distance_m}");
    assert_eq!(result.intended_spot, Some("7.5"));
    assert_eq!(result.actual_nearest_spot, Some("7.5"));
    // DCS sends a second `Land` for one V/STOL landing; it must change nothing.
    assert!(!flown.duplicate_land_accepted);
}

#[test]
fn the_reading_does_not_depend_on_the_ship_heading_or_speed() {
    let reference = fly(CaseOnePass::textbook());
    let reference_gate = reference
        .result
        .gate_deviations
        .at_three_quarter_nm
        .as_ref()
        .unwrap();
    for (ship_heading_deg, ship_speed_kt) in [(135.0, 15.0), (270.0, 25.0), (42.0, 0.0)] {
        let flown = fly(CaseOnePass {
            ship_heading_deg,
            ship_speed_mps: ship_speed_kt * NM / 3_600.0,
            ..CaseOnePass::textbook()
        });
        let case = format!("heading {ship_heading_deg}, {ship_speed_kt} kt");
        let gate = flown
            .result
            .gate_deviations
            .at_three_quarter_nm
            .as_ref()
            .unwrap_or_else(|| panic!("{case}: 3/4 NM gate missing"));
        assert!(
            (gate.gs_deviation_deg - reference_gate.gs_deviation_deg).abs() < 0.05,
            "{case}: glide slope {}",
            gate.gs_deviation_deg
        );
        assert!(
            (gate.lineup_deg - reference_gate.lineup_deg).abs() < 0.05,
            "{case}: lineup {}",
            gate.lineup_deg
        );
        assert_grade(&flown, PassGrade::Perfect, &case);
        assert_eq!(flown.result.spot_grade, Some(SpotGrade::A), "{case}");
    }
}

#[test]
fn the_touchdown_distance_is_read_at_the_touchdown_and_no_longer_adds_a_bonus() {
    // (metres past the spot, letter, production grade, former points with the spot bonus)
    for (touchdown_past_spot_m, spot_grade, grade, former_points) in [
        (0.0, SpotGrade::A, PassGrade::Perfect, 5.0),
        (2.0, SpotGrade::B, PassGrade::Ok, 4.75),
        (4.0, SpotGrade::C, PassGrade::OkParentheses, 4.5),
        (8.0, SpotGrade::D, PassGrade::NoGrade, 4.0),
    ] {
        let flown = fly(CaseOnePass {
            touchdown_past_spot_m,
            ..CaseOnePass::textbook()
        });
        let case = format!("{touchdown_past_spot_m} m past the spot");
        assert_eq!(flown.result.spot_grade, Some(spot_grade), "{case}");
        assert_close(
            flown.result.spot_distance_m.unwrap(),
            touchdown_past_spot_m,
            &case,
        );
        assert_grade(&flown, grade, &case);
        assert_former(&flown, PassGrade::Ok, PassGrade::Ok, former_points, &case);
    }
}

// The three tests below show how the former gates-only V/STOL rule read variations that the
// manual allows or names, and how the grading by episodes reads them.

#[test]
fn a_short_doctrinal_groove_has_its_three_quarter_nm_gate_read_in_the_turn() {
    // The manual's groove is one-half to three-quarters of a nautical mile long, so an aircraft
    // rolling out at the short end is still turning when it passes 3/4 NM. The gate is valid
    // (inside the 10 degree lineup guard) and carries the lineup of the turn, which cost the
    // approach a grade under the former rule although the groove itself is flown on the axis.
    // The grading by episodes starts at the roll-out and reads the pass perfect.
    for groove_length_nm in [0.5, 0.6] {
        let flown = fly(CaseOnePass {
            groove_length_nm,
            ..CaseOnePass::textbook()
        });
        let case = format!("groove of {groove_length_nm} NM");
        let gates = &flown.result.gate_deviations;
        assert_eq!(
            gates.three_quarter_quality.status,
            GateStatus::Valid,
            "{case}"
        );
        let in_the_turn = gates.at_three_quarter_nm.as_ref().unwrap();
        assert!(
            (2.0..10.0).contains(&in_the_turn.lineup_deg.abs()),
            "{case}: lineup {}",
            in_the_turn.lineup_deg
        );
        for on_the_axis in [&gates.at_half_nm, &gates.at_quarter_nm] {
            let on_the_axis = on_the_axis.as_ref().unwrap();
            assert!(on_the_axis.lineup_deg.abs() < 0.1, "{case}");
            assert!(on_the_axis.gs_deviation_deg.abs() < 0.1, "{case}");
        }
        assert_former(
            &flown,
            PassGrade::OkParentheses,
            PassGrade::Ok,
            10.0 / 3.0 + 1.0,
            &case,
        );
        assert_eq!(flown.result.spot_grade, Some(SpotGrade::A), "{case}");
        assert_grade(&flown, PassGrade::Perfect, &case);
    }
}

#[test]
fn a_300_ft_groove_reads_slightly_low_at_three_quarter_nm() {
    // The manual's groove altitude is 300 to 350 ft. The reference path is a straight 3 degree
    // line to 120 ft abeam the spot, which stands at 359 ft at 3/4 NM: the lower end of the
    // manual's band was read as a slight low there by the former rule. The grading by episodes
    // takes the level groove down to 300 ft as on reference.
    let flown = fly(CaseOnePass {
        groove_altitude_ft: 300.0,
        ..CaseOnePass::textbook()
    });
    let gate = flown
        .result
        .gate_deviations
        .at_three_quarter_nm
        .as_ref()
        .unwrap();
    assert!(
        (-1.0..=-0.5).contains(&gate.gs_deviation_deg),
        "{}",
        gate.gs_deviation_deg
    );
    assert_former(
        &flown,
        PassGrade::Ok,
        PassGrade::Ok,
        11.0 / 3.0 + 1.0,
        "former grade",
    );
    assert_grade(&flown, PassGrade::Perfect, "300 ft groove");
}

#[test]
fn a_groove_shorter_than_the_manual_allows_is_graded_from_its_roll_out() {
    // Rolling out at 0.4 NM leaves the aircraft outside the 10 degree lineup guard at 3/4 NM:
    // the gate is not valid, and the gate says why. The former rule required three gates and
    // gave no grade; the grading by episodes reads the groove from the roll-out.
    let flown = fly(CaseOnePass {
        groove_length_nm: 0.4,
        ..CaseOnePass::textbook()
    });
    let result = &flown.result;
    assert_eq!(
        result.gate_deviations.three_quarter_quality.status,
        GateStatus::Invalid
    );
    assert_eq!(
        result
            .gate_deviations
            .three_quarter_quality
            .reason
            .as_deref(),
        Some("outside_approach_lineup")
    );
    assert_eq!(
        result.gate_deviations.half_quality.status,
        GateStatus::Valid
    );
    assert_eq!(
        result.gate_deviations.quarter_quality.status,
        GateStatus::Valid
    );
    assert!(matches!(result.grading, Grading::Recovered { .. }));
    assert_eq!(
        result.telemetry_quality.completeness,
        Completeness::Complete
    );
    assert_grade(&flown, PassGrade::Perfect, "roll-out at 0.4 NM");
    assert_eq!(result.spot_grade, Some(SpotGrade::A));
    assert_eq!(former(&flown).grade, "NC");
    assert_eq!(former(&flown).points, None);
}

// The tests below read the ship-relative series and its phases (`crate::vstol_phases`). The
// grading by episodes reads them; the former gate grade is asserted to show that it did not see
// these variations.

/// Height of the contact plane above the deck for an aircraft origin 120 ft above the water.
const LEVEL_CROSS_HEIGHT_FT: f64 = 48.3;

fn phases(flown: &Flown) -> &VstolPhaseReport {
    flown
        .result
        .vstol_phases
        .as_ref()
        .expect("a V/STOL recovery carries its phases")
}

fn assert_near(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: {actual}, expected {expected} within {tolerance}"
    );
}

/// The phases missing from a pass offset to port, besides the two of the approach over the stern.
fn missing_beside_the_stern(phases: &crate::vstol_phases::VstolPhases) -> Vec<&'static str> {
    phases
        .absent_phases
        .iter()
        .filter(|absent| absent.reason != "ramp_crossed_away_from_the_tramline")
        .map(|absent| absent.phase)
        .collect()
}

#[test]
fn textbook_pass_shows_the_three_phases_with_the_flown_values() {
    let flown = fly(CaseOnePass::textbook());
    let report = phases(&flown);
    assert_eq!(report.relative_velocity_status, "measured");
    assert_eq!(report.series_truncated_samples, 0);
    let found = &report.phases;
    assert!(
        missing_beside_the_stern(found).is_empty(),
        "{:?}",
        found.absent_phases
    );

    // The phases follow each other from groove entry to the touchdown event.
    let approach = found.approach.unwrap();
    let hover = found.hover_abeam.unwrap();
    let cross = found.cross.unwrap();
    let descent = found.vertical_descent.unwrap();
    let touchdown = found.touchdown.unwrap();
    assert_eq!(report.series[0].time_dcs, approach.start_time_dcs);
    assert_eq!(approach.end_time_dcs, hover.interval.start_time_dcs);
    assert_eq!(hover.interval.end_time_dcs, cross.interval.start_time_dcs);
    assert_eq!(
        Some(descent.interval.end_time_dcs),
        flown.result.touchdown_time_dcs
    );

    // Hover: 3 s, still, at 120 ft, abeam the spot on the approach axis.
    assert_near(hover.interval.duration_s, 3.0, 0.5, "hover duration");
    for altitude in [
        hover.altitude_msl_ft.mean,
        hover.altitude_msl_ft.min,
        hover.altitude_msl_ft.max,
    ] {
        assert_near(
            altitude,
            report.manual_references.hover_altitude_msl_ft,
            0.1,
            "hover altitude",
        );
    }
    assert_near(hover.fore_aft_excursion_m, 0.0, 0.1, "hover fore and aft");
    assert_near(hover.lateral_excursion_m, 0.0, 0.1, "hover lateral");
    assert_near(
        hover.starboard_of_spot_m.mean,
        -27.24 + 3.43 + 3.10,
        0.1,
        "hover station",
    );
    assert_near(
        hover.max_relative_horizontal_speed_mps,
        0.0,
        0.5,
        "hover speed",
    );

    // Cross: 8 s, level, straight to starboard.
    assert_near(cross.interval.duration_s, 8.0, 0.7, "cross duration");
    assert_near(
        cross.height_above_deck_ft.min,
        LEVEL_CROSS_HEIGHT_FT,
        0.1,
        "lowest cross height",
    );
    assert_near(
        cross.height_above_deck_ft.max,
        LEVEL_CROSS_HEIGHT_FT,
        0.1,
        "highest cross height",
    );
    assert_near(cross.fore_aft_drift_m, 0.0, 0.01, "cross drift");
    assert_near(cross.fore_aft_excursion_m, 0.0, 0.01, "cross excursion");

    // Descent: 10 s at a constant rate, then the contact without drift.
    let sink_rate_mps = LEVEL_CROSS_HEIGHT_FT * FT / 10.0;
    assert_near(descent.interval.duration_s, 10.0, 0.1, "descent duration");
    assert_near(descent.max_sink_rate_mps, sink_rate_mps, 0.01, "sink rate");
    assert_eq!(touchdown.contact_basis, "touchdown_event");
    assert_near(
        touchdown.relative_horizontal_speed_mps.unwrap(),
        0.0,
        1e-6,
        "relative speed at touchdown",
    );
    let contact = touchdown.before_contact.unwrap();
    assert_near(contact.sink_rate_mps, sink_rate_mps, 0.01, "contact sink");
    assert_near(contact.drift_along_tramline_mps, 0.0, 1e-6, "drift along");
    assert_near(contact.drift_across_tramline_mps, 0.0, 1e-6, "drift across");
    assert_near(contact.relative_heading_deg, 0.0, 1e-6, "relative heading");
    // The last position agrees with the spot distance the grade uses.
    assert_near(
        touchdown
            .event
            .forward_of_spot_m
            .hypot(touchdown.event.starboard_of_spot_m),
        flown.result.spot_distance_m.unwrap(),
        1e-9,
        "touchdown position",
    );
    assert_near(
        touchdown.event.height_above_deck_m,
        0.0,
        1e-6,
        "deck height",
    );

    // The existing field stays in the world frame: it reads the speed of the ship.
    assert_near(
        flown.result.touchdown_horizontal_speed_mps.unwrap(),
        15.0 * NM / 3_600.0,
        1e-6,
        "world-frame speed at touchdown",
    );
}

#[test]
fn variations_after_the_last_gate_are_measured_and_left_the_former_grade_alone() {
    let reference = fly(CaseOnePass::textbook());
    let read = |pass: CaseOnePass, what: &str| {
        let flown = fly(pass);
        assert_eq!(former(&flown), former(&reference), "{what}");
        let found = phases(&flown).phases.clone();
        assert!(
            missing_beside_the_stern(&found).is_empty(),
            "{what}: {:?}",
            found.absent_phases
        );
        found
    };

    let high = read(
        CaseOnePass {
            ballooned_ft: 30.0,
            ..CaseOnePass::textbook()
        },
        "hover 30 ft high",
    );
    assert_near(
        high.hover_abeam.unwrap().altitude_msl_ft.mean,
        150.0,
        0.1,
        "high hover",
    );
    assert_near(
        high.cross.unwrap().height_above_deck_ft.mean,
        LEVEL_CROSS_HEIGHT_FT + 30.0,
        0.1,
        "high cross",
    );

    let wandering = read(
        CaseOnePass {
            hover_s: 12.0,
            hover_wander_m: 3.0,
            ..CaseOnePass::textbook()
        },
        "wandering hover",
    )
    .hover_abeam
    .unwrap();
    assert_near(wandering.interval.duration_s, 12.0, 0.6, "hover duration");
    assert_near(wandering.forward_of_spot_m.max, 3.0, 0.1, "forward");
    assert_near(wandering.forward_of_spot_m.min, -3.0, 0.1, "aft");
    assert_near(wandering.fore_aft_excursion_m, 6.0, 0.1, "excursion");
    assert_near(wandering.lateral_excursion_m, 0.0, 0.1, "lateral");

    let drifting = read(
        CaseOnePass {
            cross_bulge_m: 6.0,
            ..CaseOnePass::textbook()
        },
        "drift corrected during the cross",
    )
    .cross
    .unwrap();
    assert_near(drifting.fore_aft_drift_m, 0.0, 0.1, "corrected drift");
    assert_near(drifting.fore_aft_excursion_m, 6.0, 0.1, "cross excursion");

    let hard = read(
        CaseOnePass {
            descent_s: 3.0,
            ..CaseOnePass::textbook()
        },
        "hard landing",
    );
    let sink_rate_mps = LEVEL_CROSS_HEIGHT_FT * FT / 3.0;
    assert_near(
        hard.vertical_descent.unwrap().mean_sink_rate_mps,
        sink_rate_mps,
        0.1,
        "mean sink rate",
    );
    assert_near(
        hard.touchdown
            .unwrap()
            .before_contact
            .unwrap()
            .sink_rate_mps,
        sink_rate_mps,
        0.01,
        "contact sink rate",
    );

    let crabbed = read(
        CaseOnePass {
            nose_offset_deg: -10.0,
            ..CaseOnePass::textbook()
        },
        "nose 10 degrees to port",
    )
    .touchdown
    .unwrap()
    .before_contact
    .unwrap();
    assert_near(
        crabbed.relative_heading_deg,
        -10.0,
        1e-6,
        "relative heading",
    );
    assert_near(crabbed.drift_along_tramline_mps, 0.0, 1e-6, "drift along");
}

#[test]
fn a_landing_past_the_spot_reads_as_drift_during_the_cross() {
    let flown = fly(CaseOnePass {
        touchdown_past_spot_m: 8.0,
        ..CaseOnePass::textbook()
    });
    let found = &phases(&flown).phases;
    assert_near(
        found.cross.unwrap().fore_aft_drift_m,
        8.0,
        0.2,
        "cross drift",
    );
    let touchdown = found.touchdown.unwrap();
    assert_near(
        touchdown.event.forward_of_spot_m,
        8.0,
        1e-6,
        "landing point",
    );
}

#[test]
fn the_phases_do_not_depend_on_the_ship_heading_or_speed() {
    let flown_at = |ship_heading_deg, ship_speed_kt: f64| {
        fly(CaseOnePass {
            ship_heading_deg,
            ship_speed_mps: ship_speed_kt * NM / 3_600.0,
            ballooned_ft: 12.0,
            hover_s: 8.0,
            hover_wander_m: 1.0,
            cross_bulge_m: 4.0,
            descent_s: 6.0,
            nose_offset_deg: 5.0,
            ..CaseOnePass::textbook()
        })
    };
    let reference = flown_at(0.0, 15.0);
    let reference = phases(&reference);
    for (ship_heading_deg, ship_speed_kt) in [(135.0, 15.0), (358.0, 25.0), (42.0, 0.0)] {
        let case = format!("heading {ship_heading_deg}, {ship_speed_kt} kt");
        let flown = flown_at(ship_heading_deg, ship_speed_kt);
        let report = phases(&flown);
        assert_eq!(report.relative_velocity_status, "measured", "{case}");

        // Groove entry comes from the smoothed geometry, whose lag depends on the ship speed:
        // the start of the approach may move by a few samples, everything after it may not.
        let pairs = report
            .series
            .iter()
            .rev()
            .zip(reference.series.iter().rev());
        for (sample, expected) in pairs {
            let what = format!("{case} at {}", sample.time_dcs);
            for (actual, expected) in [
                (sample.time_dcs, expected.time_dcs),
                (sample.altitude_msl_m, expected.altitude_msl_m),
                (sample.height_above_deck_m, expected.height_above_deck_m),
            ] {
                assert_near(actual, expected, 1e-6, &what);
            }
        }
        let found = &report.phases;
        let expected = &reference.phases;
        let (hover, expected_hover) = (found.hover_abeam.unwrap(), expected.hover_abeam.unwrap());
        let (cross, expected_cross) = (found.cross.unwrap(), expected.cross.unwrap());
        let (descent, expected_descent) = (
            found.vertical_descent.unwrap(),
            expected.vertical_descent.unwrap(),
        );
        let (contact, expected_contact) = (
            found.touchdown.unwrap().before_contact.unwrap(),
            expected.touchdown.unwrap().before_contact.unwrap(),
        );
        for (what, actual, expected) in [
            (
                "hover start",
                hover.interval.start_time_dcs,
                expected_hover.interval.start_time_dcs,
            ),
            (
                "hover duration",
                hover.interval.duration_s,
                expected_hover.interval.duration_s,
            ),
            (
                "hover altitude",
                hover.altitude_msl_ft.mean,
                expected_hover.altitude_msl_ft.mean,
            ),
            (
                "hover excursion",
                hover.fore_aft_excursion_m,
                expected_hover.fore_aft_excursion_m,
            ),
            (
                "hover station fore and aft",
                hover.forward_of_spot_m.mean,
                expected_hover.forward_of_spot_m.mean,
            ),
            (
                "hover station lateral",
                hover.starboard_of_spot_m.mean,
                expected_hover.starboard_of_spot_m.mean,
            ),
            (
                "hover speed",
                hover.max_relative_horizontal_speed_mps,
                expected_hover.max_relative_horizontal_speed_mps,
            ),
            (
                "cross duration",
                cross.interval.duration_s,
                expected_cross.interval.duration_s,
            ),
            (
                "cross excursion",
                cross.fore_aft_excursion_m,
                expected_cross.fore_aft_excursion_m,
            ),
            (
                "descent duration",
                descent.interval.duration_s,
                expected_descent.interval.duration_s,
            ),
            (
                "sink rate",
                contact.sink_rate_mps,
                expected_contact.sink_rate_mps,
            ),
            (
                "drift along",
                contact.drift_along_tramline_mps,
                expected_contact.drift_along_tramline_mps,
            ),
            (
                "drift across",
                contact.drift_across_tramline_mps,
                expected_contact.drift_across_tramline_mps,
            ),
            (
                "relative heading",
                contact.relative_heading_deg,
                expected_contact.relative_heading_deg,
            ),
        ] {
            assert_near(actual, expected, 1e-6, &format!("{case}: {what}"));
        }
    }
}

#[test]
fn the_landing_reads_the_same_whenever_the_touchdown_event_arrives() {
    let on_time = fly(CaseOnePass::textbook());
    let expected = phases(&on_time).phases.touchdown.unwrap();

    // Buffered telemetry delivered 0.8 s late: the event arrives before the last samples.
    let early_event = fly(CaseOnePass {
        event_lead_s: 0.8,
        ..CaseOnePass::textbook()
    });
    assert_eq!(phases(&early_event).phases, phases(&on_time).phases);
    assert_eq!(phases(&early_event).series, phases(&on_time).series);

    // DCS sends the event 0.6 s after the contact: the contact comes from the samples.
    let late_event = fly(CaseOnePass {
        event_delay_s: 0.6,
        ..CaseOnePass::textbook()
    });
    let touchdown = phases(&late_event).phases.touchdown.unwrap();
    assert_eq!(touchdown.contact_basis, "settled_on_deck_before_the_event");
    assert_near(
        touchdown.contact_time_dcs,
        expected.contact_time_dcs,
        2.0 * SAMPLE_PERIOD_S,
        "contact time",
    );
    assert_near(
        touchdown.before_contact.unwrap().sink_rate_mps,
        expected.before_contact.unwrap().sink_rate_mps,
        1e-6,
        "contact sink rate",
    );
}

#[test]
fn a_dcs_waveoff_call_does_not_stop_the_series() {
    let reference = fly(CaseOnePass::textbook());
    let called = fly(CaseOnePass {
        waveoff_call_before_contact_s: Some(15.0),
        ..CaseOnePass::textbook()
    });
    assert_eq!(phases(&called), phases(&reference));
}

#[test]
fn the_json_block_is_additive_and_names_what_is_missing() {
    let flown = fly(CaseOnePass::textbook());
    let json = serde_json::to_value(phases(&flown)).unwrap();
    assert_eq!(json["verdict_effect"], "phases_graded_by_vstol_episodes");
    assert_eq!(json["criteria"]["source"], "PROJECT-DERIVED");
    assert_eq!(json["manual_references"]["hover_altitude_msl_ft"], 120.0);
    assert_eq!(
        json["manual_references"]["cross_height_above_deck_ft"],
        50.0
    );
    for phase in [
        "approach",
        "hover_abeam",
        "cross",
        "vertical_descent",
        "touchdown",
    ] {
        assert!(json[phase].is_object(), "{phase}");
    }
    assert!(json["series"][0]["relative_velocity"]["up_mps"].is_number());
}

#[test]
fn a_landing_without_a_dcs_event_is_read_from_the_aircraft_resting_on_the_deck() {
    let with_event = fly(CaseOnePass::textbook());
    assert_eq!(with_event.result.touchdown_basis, Some("dcs_event"));
    assert_eq!(phases(&with_event).touchdown_source, Some("dcs_event"));

    // DCS sent no touchdown event for six of eight AI landings on the Tarawa (21 December 2026).
    let without_event = fly(CaseOnePass {
        touchdown_event: false,
        on_deck_s: 15.0,
        ..CaseOnePass::textbook()
    });
    let result = &without_event.result;
    assert!(matches!(result.grading, Grading::Recovered { .. }));
    assert_eq!(
        result.touchdown_basis,
        Some("settled_on_deck_without_dcs_event")
    );
    assert_eq!(
        result.telemetry_quality.completeness,
        Completeness::Complete
    );
    // The same grade, points and spot reading as with the event.
    assert_eq!(result.pass_grade, with_event.result.pass_grade);
    assert_close(points(&without_event), points(&with_event), "points");
    assert_eq!(result.spot_grade, with_event.result.spot_grade);
    assert_eq!(result.actual_nearest_spot, Some("7.5"));
    assert_near(
        result.spot_distance_m.unwrap(),
        with_event.result.spot_distance_m.unwrap(),
        1e-6,
        "spot distance",
    );
    // The contact is the first sample of the rest, which the 0.2 m height band can date a few
    // samples before the wheels reach the deck at the end of the descent.
    let contact_time = result.touchdown_time_dcs.unwrap();
    assert!(
        (without_event.contact_time_s - 0.2..=without_event.contact_time_s).contains(&contact_time),
        "contact read at {contact_time} s, wheels on the deck at {} s",
        without_event.contact_time_s
    );
    assert_near(
        result.touchdown_horizontal_speed_mps.unwrap(),
        with_event.result.touchdown_horizontal_speed_mps.unwrap(),
        1e-6,
        "world horizontal speed at the contact",
    );
    // Nothing else ends a landing without an event: the recording stops 10 s after the contact.
    assert_near(
        without_event
            .ended_at_s
            .expect("the recording stops on its own"),
        contact_time + 10.0,
        1e-6,
        "end of the recording",
    );

    let report = phases(&without_event);
    assert_eq!(
        report.touchdown_source,
        Some("settled_on_deck_without_dcs_event")
    );
    let touchdown = report.phases.touchdown.unwrap();
    assert_eq!(touchdown.contact_basis, "settled_on_deck_without_dcs_event");
    assert_near(
        touchdown.contact_time_dcs,
        contact_time,
        1e-6,
        "phase contact",
    );
    // The phases before the contact read as they do with the event.
    let reference = phases(&with_event);
    assert_eq!(report.phases.hover_abeam, reference.phases.hover_abeam);
    assert_eq!(report.phases.cross, reference.phases.cross);
}

#[test]
fn a_late_dcs_event_still_establishes_the_touchdown() {
    // Within the 2 s the deck reading needs, the event comes first.
    let flown = fly(CaseOnePass {
        event_delay_s: 1.5,
        ..CaseOnePass::textbook()
    });
    assert_eq!(flown.result.touchdown_basis, Some("dcs_event"));
    assert!(flown.ended_at_s.is_none());
}

#[test]
fn a_hover_that_drifts_far_forward_of_the_spot_is_not_a_waveoff() {
    // AI AV-8Bs in a crosswind drifted 140 m forward of the spot at 15 m above the deck before
    // landing; the tracker closed those passes as waveoffs (21 December 2026).
    let forward = CaseOnePass {
        hover_ahead_m: 180.0,
        touchdown_past_spot_m: 180.0,
        ..CaseOnePass::textbook()
    };
    let reference = fly(CaseOnePass::textbook());
    for touchdown_event in [true, false] {
        let flown = fly(CaseOnePass {
            touchdown_event,
            on_deck_s: 12.0,
            ..forward
        });
        let result = &flown.result;
        assert!(
            matches!(result.grading, Grading::Recovered { .. }),
            "event {touchdown_event}: {:?}",
            result.grading
        );
        assert_eq!(result.spot_grade, Some(SpotGrade::D));
        assert_near(result.spot_distance_m.unwrap(), 180.0, 0.5, "spot distance");
        // Graded, not closed as a waveoff: far from the spot, hover and landing are gross.
        assert_grade(&flown, PassGrade::NoGrade, "landed 180 m from the spot");
        // The gates are those of the textbook pass; the former rule lost only the spot bonus.
        assert_close(
            former(&flown).points.unwrap(),
            former(&reference).points.unwrap() - 1.0,
            "former points without the spot bonus",
        );
    }
}

#[test]
fn a_landing_that_falls_through_the_deck_is_dated_where_it_reached_it() {
    let reference = fly(CaseOnePass::textbook());
    // Without a DCS event, the landing is read once DCS has put the aircraft back on the deck.
    let flown = fly(CaseOnePass {
        touchdown_event: false,
        fall_through_s: Some(8.0),
        on_deck_s: 12.0,
        ..CaseOnePass::textbook()
    });
    let result = &flown.result;
    assert!(matches!(result.grading, Grading::Recovered { .. }));
    assert_near(
        result.touchdown_time_dcs.unwrap(),
        flown.contact_time_s,
        1e-6,
        "contact at the deck, before the fall",
    );
    assert_eq!(result.pass_grade, reference.result.pass_grade);
    assert_close(points(&flown), points(&reference), "points");
    assert_near(
        result.spot_distance_m.unwrap(),
        reference.result.spot_distance_m.unwrap(),
        1e-6,
        "spot distance",
    );
    // The recording ends 10 s after the aircraft is put back on the deck.
    assert_near(
        flown.ended_at_s.unwrap(),
        flown.contact_time_s + 8.0 + SAMPLE_PERIOD_S + 10.0,
        1e-6,
        "end of the recording",
    );
    let report = phases(&flown);
    let fall = report.deck_fall_through.expect("the fall is reported");
    assert_near(
        fall.lowest_height_above_deck_m,
        -48.0,
        1e-6,
        "lowest height",
    );
    let touchdown = report.phases.touchdown.unwrap();
    assert_eq!(
        touchdown.contact_basis,
        "deck_reached_before_falling_through_it"
    );
    // The readings before the contact are those of the descent, not of the fall.
    assert_eq!(
        touchdown.before_contact,
        phases(&reference).phases.touchdown.unwrap().before_contact
    );

    // A DCS event sent during the fall: the phases date the contact at the deck as well.
    let flown = fly(CaseOnePass {
        event_delay_s: 1.3,
        fall_through_s: Some(8.0),
        on_deck_s: 3.0,
        ..CaseOnePass::textbook()
    });
    let touchdown = phases(&flown).phases.touchdown.unwrap();
    assert_eq!(
        touchdown.contact_basis,
        "deck_reached_before_falling_through_it"
    );
    assert_near(
        touchdown.contact_time_dcs,
        flown.contact_time_s,
        1e-6,
        "contact at the deck",
    );
    assert!(phases(&flown).deck_fall_through.is_some());
}

#[test]
fn the_png_of_a_vstol_pass_shows_its_phases_under_the_two_views() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let out = std::env::temp_dir().join(format!("lso-vstol-phases-png-{unique}"));
    std::fs::create_dir_all(&out).unwrap();
    let mut result = fly(CaseOnePass::textbook()).result;
    let with = crate::draw::draw_chart(&out, "with-phases", &result, None).unwrap();
    result.vstol_phases = None;
    let without = crate::draw::draw_chart(&out, "without-phases", &result, None).unwrap();
    let (width, height) = image::image_dimensions(&with).unwrap();
    let (width_without, height_without) = image::image_dimensions(&without).unwrap();
    std::fs::remove_dir_all(&out).unwrap();
    assert_eq!(width, width_without);
    assert!(
        height > height_without + 500,
        "{height} vs {height_without}"
    );
}

/// Render the textbook V/STOL pass into `target/test-charts/`, next to the CATOBAR images of
/// `generate_chart_images`, to inspect the V/STOL layout visually.
#[test]
fn generate_vstol_chart_images() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("test-charts");
    std::fs::create_dir_all(&out).unwrap();
    let result = fly(CaseOnePass::textbook()).result;
    crate::draw::draw_chart(&out, "vstol_textbook", &result, None).unwrap();
    crate::draw::draw_pattern_chart(&out, "vstol_textbook", &result).unwrap();
    // The longest phase line (no DCS touchdown event) and a reason the groove does not explain.
    let far = fly(CaseOnePass {
        touchdown_past_spot_m: 8.0,
        touchdown_event: false,
        on_deck_s: 15.0,
        ..CaseOnePass::textbook()
    })
    .result;
    assert_eq!(far.pass_grade, far.approach_grade);
    crate::draw::draw_chart(&out, "vstol_far_from_the_spot", &far, None).unwrap();
    // Graded from the tramline: its guides go through the spot marker. Then with a deviation.
    let stern = CaseThreePass::over_the_stern();
    crate::draw::draw_chart(&out, "vstol_over_the_stern", &stern.fly().result, None).unwrap();
    let deviated = CaseThreePass {
        corrected_deviation_m: -12.0,
        ..stern
    };
    crate::draw::draw_chart(
        &out,
        "vstol_over_the_stern_deviated",
        &deviated.fly().result,
        None,
    )
    .unwrap();
    // Everything over the deck off its reference: high, off the tramline, short of the spot. With
    // the longest recovery label.
    let over_the_deck = CaseThreePass {
        level_climb_m: 5.0,
        level_drift_m: 6.0,
        hover_short_m: 12.0,
        ..stern
    };
    crate::draw::draw_chart(
        &out,
        "vstol_over_the_stern_deck",
        &over_the_deck.fly().result,
        Some("Case III (night), or Case II with NVG"),
    )
    .unwrap();
}

fn assessment(flown: &Flown) -> &crate::vstol_grading::VstolAssessment {
    flown
        .result
        .vstol_assessment
        .as_ref()
        .expect("a V/STOL pass carries the grading by episodes")
}

fn deciding_axes(flown: &Flown) -> Vec<(GradingAxis, ApproachZone)> {
    assessment(flown)
        .episodes
        .iter()
        .map(|episode| (episode.axis, episode.peak_zone))
        .collect()
}

#[test]
fn the_episode_grading_reads_the_textbook_pass_as_perfect() {
    let flown = fly(CaseOnePass::textbook());
    let assessment = assessment(&flown);
    assert_eq!(assessment.policy, "vstol-episodes-v6");
    assert_eq!(assessment.verdict_effect, "production_grade");
    assert_eq!(assessment.grade, "_OK_", "{}", assessment.reason);
    assert_eq!(assessment.points, Some(5.0));
    assert!(assessment.points_eligible);
    assert_eq!(assessment.cause, "graded");
    // Rolled out on the axis at 3/4 NM, confirmed 0.75 s later.
    let entry = assessment.groove.entry.as_ref().expect("groove entry");
    assert_eq!(entry.trigger, crate::track::CASE_I_GROOVE_TRIGGER);
    assert!(
        entry.distance_m > 1_300.0 && entry.distance_m < 1_389.0,
        "{}",
        entry.distance_m
    );
    assert_eq!(assessment.groove.end_basis, "abeam_the_spot");
    assert!(assessment.groove.coverage.unwrap().covered);
    assert_eq!(
        assessment.graded_phases,
        ["hover_abeam", "cross", "vertical_descent"]
    );
    assert!(assessment.episodes.is_empty());
    assert_eq!(assessment.touchdown_readings.len(), 3);
    assert!(assessment
        .touchdown_readings
        .iter()
        .all(|reading| reading.size == EpisodeSeverity::None));
    // The production grade is the grading by episodes, its reason too.
    assert_grade(&flown, PassGrade::Perfect, "production grade");
    assert_eq!(flown.result.grade_reason, assessment.reason);
    let json = serde_json::to_value(assessment).unwrap();
    assert_eq!(json["grade"], "_OK_");
    assert!(json["groove"]["entry"]["distance_m"].is_number());
    let former = serde_json::to_value(former(&flown)).unwrap();
    assert_eq!(former["policy"], "gate-average-plus-spot-bonus-v7");
    assert_eq!(former["grade"], "OK");
    assert_eq!(former["spot_bonus_points"], 1.0);
}

#[test]
fn the_episode_grading_does_not_depend_on_the_ship_or_on_how_the_landing_was_seen() {
    let ship = [(135.0, 15.0), (270.0, 25.0), (42.0, 0.0)].map(|(heading, kt)| {
        (
            format!("heading {heading}, {kt} kt"),
            CaseOnePass {
                ship_heading_deg: heading,
                ship_speed_mps: kt * NM / 3_600.0,
                ..CaseOnePass::textbook()
            },
        )
    });
    let landing = [
        (
            "no DCS event".to_string(),
            CaseOnePass {
                touchdown_event: false,
                on_deck_s: 12.0,
                ..CaseOnePass::textbook()
            },
        ),
        (
            "fall through the deck".to_string(),
            CaseOnePass {
                touchdown_event: false,
                fall_through_s: Some(8.0),
                on_deck_s: 12.0,
                ..CaseOnePass::textbook()
            },
        ),
        (
            "DCS waveoff call, landed anyway".to_string(),
            CaseOnePass {
                waveoff_call_before_contact_s: Some(5.0),
                ..CaseOnePass::textbook()
            },
        ),
    ];
    for (case, pass) in ship.into_iter().chain(landing) {
        let flown = fly(pass);
        let assessment = assessment(&flown);
        assert_eq!(assessment.grade, "_OK_", "{case}: {}", assessment.reason);
        assert_eq!(assessment.points, Some(5.0), "{case}");
    }
}

#[test]
fn the_groove_is_graded_from_its_roll_out_and_its_level_segment_is_on_reference() {
    // 300 ft is the bottom of the manual's groove: level there is not low.
    let level_300_ft = fly(CaseOnePass {
        groove_altitude_ft: 300.0,
        ..CaseOnePass::textbook()
    });
    assert_eq!(assessment(&level_300_ft).grade, "_OK_");
    assert!(
        former(&level_300_ft).points.unwrap() < 5.0,
        "the gates read it low"
    );

    // A roll-out inside 3/4 NM: the 3/4 NM gate taken in the turn no longer counts.
    for (groove_length_nm, closest_entry_m, farthest_entry_m) in
        [(0.6, 926.0, 1_111.0), (0.4, 463.0, 741.0)]
    {
        let flown = fly(CaseOnePass {
            groove_length_nm,
            ..CaseOnePass::textbook()
        });
        let assessment = assessment(&flown);
        let entry = assessment.groove.entry.as_ref().unwrap().distance_m;
        assert!(
            entry > closest_entry_m && entry < farthest_entry_m,
            "{groove_length_nm} NM: entry at {entry}"
        );
        assert_eq!(assessment.grade, "_OK_", "{groove_length_nm} NM");
    }
    let roll_out_at_04_nm = fly(CaseOnePass {
        groove_length_nm: 0.4,
        ..CaseOnePass::textbook()
    });
    assert_eq!(roll_out_at_04_nm.result.pass_grade, PassGrade::Perfect);
    assert_eq!(former(&roll_out_at_04_nm).grade, "NC");
}

#[test]
fn each_deviation_is_graded_in_the_phase_where_it_happens() {
    // The former gate grade read OK in every case; the episode grading reads the deviation.
    let ballooned = fly(CaseOnePass {
        ballooned_ft: 30.0,
        ..CaseOnePass::textbook()
    });
    assert_eq!(assessment(&ballooned).grade, "--");
    assert_eq!(
        deciding_axes(&ballooned),
        [
            (GradingAxis::Glideslope, ApproachZone::InClose),
            (GradingAxis::HoverHeight, ApproachZone::Hover),
            (GradingAxis::CrossHeight, ApproachZone::Cross),
        ]
    );

    let hover_ahead = fly(CaseOnePass {
        hover_ahead_m: 30.0,
        ..CaseOnePass::textbook()
    });
    assert_eq!(assessment(&hover_ahead).grade, "--");
    assert!(assessment(&hover_ahead)
        .reason
        .contains("stationnaire en avant du travers du spot, écart gros"));

    // A forward drift of 12 m in the middle of the cross, corrected before its end.
    let bulge = fly(CaseOnePass {
        cross_bulge_m: 12.0,
        ..CaseOnePass::textbook()
    });
    assert_eq!(assessment(&bulge).grade, "OK");
    assert_eq!(
        deciding_axes(&bulge),
        [(GradingAxis::CrossForeAft, ApproachZone::Cross)]
    );
    assert_eq!(
        assessment(&bulge).episodes[0].correction,
        CorrectionQuality::Good
    );

    // The spot distance is a touchdown reading; the letter is still shown.
    for (past_spot_m, grade, points_new) in [(2.0, "OK", 4.0), (4.0, "(OK)", 3.0), (8.0, "--", 2.0)]
    {
        let flown = fly(CaseOnePass {
            touchdown_past_spot_m: past_spot_m,
            ..CaseOnePass::textbook()
        });
        assert_eq!(
            assessment(&flown).grade,
            grade,
            "{past_spot_m} m past the spot"
        );
        assert_eq!(assessment(&flown).points, Some(points_new));
    }

    // Ten seconds of vertical descent read 1.5 m/s at the contact; three read 4.9 m/s, gross;
    // two and a half, 5.9 m/s: a hard landing, cut.
    let firm = fly(CaseOnePass {
        descent_s: 3.0,
        ..CaseOnePass::textbook()
    });
    assert_eq!(assessment(&firm).grade, "--");
    let hard = fly(CaseOnePass {
        descent_s: 2.5,
        ..CaseOnePass::textbook()
    });
    assert_eq!(assessment(&hard).grade, "C");
    assert_eq!(assessment(&hard).points, Some(0.0));
    assert!(assessment(&hard).cut_reason.is_some());
    for flown in [&ballooned, &hover_ahead, &bulge, &firm, &hard] {
        assert_eq!(flown.result.pass_grade.label(), assessment(flown).grade);
        assert_eq!(flown.result.grade_points, assessment(flown).points);
        assert_eq!(former(flown).grade, "OK");
    }
}

/// `path` never below `floor_ft` until it is abeam the spot, then a vertical descent of a minute to
/// the altitude it hovers at.
fn held_high(path: Vec<ShipRelative>, floor_ft: f64) -> Vec<ShipRelative> {
    let floor_m = floor_ft * FT;
    let hover = path
        .iter()
        .position(|state| state.nose_on_ship_heading)
        .expect("the simulated pass has a hover");
    let mut high: Vec<ShipRelative> = path[..hover]
        .iter()
        .map(|state| ShipRelative {
            altitude_m: state.altitude_m.max(floor_m),
            ..*state
        })
        .collect();
    high.extend((0..1_200).map(|step| ShipRelative {
        altitude_m: lerp(floor_m, path[hover].altitude_m, f64::from(step) / 1_200.0),
        ..path[hover]
    }));
    high.extend_from_slice(&path[hover..]);
    high
}

#[test]
fn a_final_flown_above_500_ft_all_the_way_is_graded() {
    let carrier_info = CarrierInfo::by_type("LHA_Tarawa").unwrap();
    let plane_info = AirplaneInfo::by_type("AV8BNA").unwrap();
    let case_one = CaseOnePass::textbook();
    for (case, path) in [
        (
            "Case 1",
            ship_relative_path(&case_one, carrier_info, plane_info),
        ),
        (
            "Case 3 offset to port",
            CaseThreePass::straight(CaseThreePass::port_axis_m()).path(),
        ),
        (
            "Case 3 over the stern",
            CaseThreePass::over_the_stern().path(),
        ),
    ] {
        let flown = fly_path(case_one, held_high(path, 550.0));
        assert!(
            matches!(flown.result.grading, Grading::Recovered { .. }),
            "{case}"
        );
        let assessment = assessment(&flown);
        assert!(assessment.groove.flown_above_ceiling, "{case}");
        assert!(assessment.groove.coverage.unwrap().covered, "{case}");
        assert_eq!(assessment.cause, "graded", "{case}: {}", assessment.reason);
        assert_grade(&flown, PassGrade::NoGrade, case);
        assert_eq!(flown.result.grade_points, Some(2.0), "{case}");
        assert_eq!(
            flown.result.grade_reason,
            "--: finale volée entièrement au-dessus de 500 ft (au plus bas 550 ft).",
            "{case}"
        );
    }

    // Between 300 and 500 ft all the way, the groove was measured but not the landing: the live
    // groove starts below 300 ft. Same grade, and its points.
    let path = ship_relative_path(&case_one, carrier_info, plane_info);
    let flown = fly_path(case_one, held_high(path, 400.0));
    let high = self::assessment(&flown);
    assert!(!high.groove.flown_above_ceiling);
    assert_eq!(high.cause, "graded", "{}", high.reason);
    assert_grade(&flown, PassGrade::NoGrade, "400 ft all the way");
    assert_eq!(flown.result.grade_points, Some(2.0));

    // The same pass on its slope is not concerned.
    let textbook = fly(case_one);
    assert!(!self::assessment(&textbook).groove.flown_above_ceiling);
}

/// `path` changed by `change`, given how far astern of the spot station the aircraft is, over the
/// approach alone: from the approach turn to the hover.
fn approach_changed(
    mut path: Vec<ShipRelative>,
    change: impl Fn(f64, &mut ShipRelative),
) -> Vec<ShipRelative> {
    let carrier_info = CarrierInfo::by_type("LHA_Tarawa").unwrap();
    let CarrierRecovery::Vstol { landing_point, .. } = &carrier_info.recovery else {
        unreachable!()
    };
    let turn = path.iter().position(|state| state.roll_deg != 0.0);
    for state in &mut path[turn.expect("the simulated pass has an approach turn")..] {
        if state.nose_on_ship_heading {
            break;
        }
        change(landing_point.z - state.forward_m, state);
    }
    path
}

fn case_one_path(pass: &CaseOnePass) -> Vec<ShipRelative> {
    ship_relative_path(
        pass,
        CarrierInfo::by_type("LHA_Tarawa").unwrap(),
        AirplaneInfo::by_type("AV8BNA").unwrap(),
    )
}

#[test]
fn an_unsteady_hover_and_a_hover_far_from_its_station_are_graded() {
    // Fifteen metres fore and aft in eight seconds: never two seconds slow. Each excursion is
    // moderate and corrected at once.
    let unsteady = fly(CaseOnePass {
        hover_wander_m: 15.0,
        hover_s: 8.0,
        ..CaseOnePass::textbook()
    });
    assert_eq!(
        assessment(&unsteady).graded_phases,
        ["hover_abeam", "cross", "vertical_descent"]
    );
    let hover = phases(&unsteady).phases.hover_abeam.as_ref().unwrap();
    assert_eq!(
        hover.interval.start_basis,
        "slowed_down_abeam_without_keeping_still"
    );
    assert_grade(&unsteady, PassGrade::Ok, "unsteady hover");
    assert!(
        assessment(&unsteady).reason.contains("stationnaire"),
        "{}",
        assessment(&unsteady).reason
    );

    // Beyond 30 m the hover is no longer abeam the spot, but it is still the hover flown, whether
    // the aircraft slid there after stopping abeam the spot or stopped nowhere else.
    for hover_ahead_m in [30.0, 45.0, 90.0] {
        let slid = CaseOnePass {
            hover_ahead_m,
            ..CaseOnePass::textbook()
        };
        let overshot = fly_path(CaseOnePass::textbook(), overshot(hover_ahead_m));
        for (what, flown) in [("slid", fly(slid)), ("overshot", overshot)] {
            let what = format!("{what} {hover_ahead_m} m ahead");
            let assessment = assessment(&flown);
            assert_eq!(assessment.graded_phases.len(), 3, "{what}");
            assert_grade(&flown, PassGrade::NoGrade, &what);
            assert!(
                assessment.reason.contains("en avant"),
                "{what}: {}",
                assessment.reason
            );
        }
    }
}

/// The textbook pass going past the station without slowing down there, stopping `ahead_m` ahead of
/// it, then crossing back to the spot.
fn overshot(ahead_m: f64) -> Vec<ShipRelative> {
    let pass = CaseOnePass::textbook();
    let groove_m = pass.groove_length_nm * NM;
    let mut path = approach_changed(case_one_path(&pass), |astern_m, state| {
        state.forward_m += ahead_m * (1.0 - astern_m / groove_m).max(0.0);
    });
    let hover = path.iter().position(|state| state.nose_on_ship_heading);
    let hover_samples = pass.hover_s / SAMPLE_PERIOD_S;
    let cross_samples = 8.0 / SAMPLE_PERIOD_S;
    for (step, state) in path[hover.unwrap()..].iter_mut().enumerate() {
        let crossed = (step as f64 - hover_samples) / cross_samples;
        state.forward_m += ahead_m * (1.0 - smoothstep(crossed));
    }
    path
}

#[test]
fn the_vstol_settings_change_the_grade_of_a_flown_pass() {
    // A hover 8 m too far ahead, brought back during the cross.
    let pass = CaseOnePass {
        hover_ahead_m: 8.0,
        ..CaseOnePass::textbook()
    };
    let under = |pass: CaseOnePass, settings: &str| {
        let config = crate::config::EffectiveConfig::from_toml_str(settings).unwrap();
        fly_path_under(pass, case_one_path(&pass), config)
    };
    let compiled = fly(pass).result.pass_grade;
    assert_ne!(compiled, PassGrade::NoGrade);
    assert_eq!(under(pass, "").result.pass_grade, compiled);
    // The CATOBAR tables leave it alone.
    let catobar = "[grading.catobar.lineup]\nsmall_deg = 0.1\nmoderate_deg = 0.2\n";
    assert_eq!(under(pass, catobar).result.pass_grade, compiled);

    let strict = under(
        pass,
        "[grading.vstol.hover_fore_aft]\nsmall_m = 1\nmoderate_m = 2\ngross_m = 4\n",
    );
    assert_eq!(strict.result.pass_grade, PassGrade::NoGrade);
    assert!(assessment(&strict).reason.contains("en avant"));

    // A landing the compiled values call a cut, and the limit that lets it through.
    let hard = CaseOnePass {
        descent_s: 2.5,
        ..CaseOnePass::textbook()
    };
    assert_eq!(fly(hard).result.pass_grade, PassGrade::Cut);
    let spared = under(hard, "[grading.vstol.cut]\ntouchdown_sink_rate_mps = 8\n");
    assert_eq!(spared.result.pass_grade, PassGrade::NoGrade);
}

#[test]
fn over_the_deck_too_a_poor_hover_is_graded() {
    // Stopped 40 m short of the spot, then moved up to it.
    let short = CaseThreePass {
        hover_short_m: 40.0,
        ..CaseThreePass::over_the_stern()
    }
    .fly();
    assert_grade(&short, PassGrade::NoGrade, "40 m short of the spot");
    assert!(
        assessment(&short)
            .reason
            .contains("stationnaire décalé du spot"),
        "{}",
        assessment(&short).reason
    );

    // Twelve metres fore and aft over the spot instead of three seconds still.
    let mut path = CaseThreePass::over_the_stern().path();
    let hover = path
        .iter()
        .position(|state| state.nose_on_ship_heading)
        .unwrap();
    let still = path[hover];
    let swaying = (0..240).map(|step| {
        let cycle = 2.0 * PI * f64::from(step) / 120.0;
        ShipRelative {
            forward_m: still.forward_m + 12.0 * cycle.sin(),
            ..still
        }
    });
    path.splice(hover..hover + 60, swaying);
    let swaying = fly_path(CaseOnePass::textbook(), path);
    let phases = &phases(&swaying).phases;
    assert_eq!(
        phases
            .hover_over_spot
            .as_ref()
            .unwrap()
            .interval
            .start_basis,
        "stopped_without_keeping_still"
    );
    assert!(assessment(&swaying)
        .graded_phases
        .contains(&"hover_over_spot"));
    assert_ne!(swaying.result.pass_grade, PassGrade::Perfect);
}

#[test]
fn nothing_the_pilot_flies_makes_a_capture_gap() {
    // Rolled out at 1.3 NM on the slope, which passes 500 ft at 1.2 NM, then 60 ft high for a
    // while: the aircraft goes back above 500 ft.
    let long = CaseOnePass {
        groove_length_nm: 1.3,
        groove_altitude_ft: 600.0,
        ..CaseOnePass::textbook()
    };
    let on_the_slope = fly(long);
    assert_eq!(assessment(&on_the_slope).cause, "graded");
    assert_grade(&on_the_slope, PassGrade::Perfect, "1.3 NM on the slope");
    let bump = |astern_m: f64| (PI * ((1.2 * NM - astern_m) / (0.25 * NM)).clamp(0.0, 1.0)).sin();
    let back_above = fly_path(
        long,
        approach_changed(case_one_path(&long), |astern_m, state| {
            state.altitude_m += 60.0 * FT * bump(astern_m);
        }),
    );
    assert_eq!(
        assessment(&back_above).cause,
        "graded",
        "back above 500 ft: {}",
        assessment(&back_above).reason
    );
    assert_eq!(back_above.result.pass_grade, PassGrade::Ok);

    // Four metres either side of the axis in the last 25 m, more than 10 degrees off it.
    let textbook = CaseOnePass::textbook();
    let swaying = fly_path(
        textbook,
        approach_changed(case_one_path(&textbook), |astern_m, state| {
            let ratio = ((25.0 - astern_m) / 20.0).clamp(0.0, 1.0);
            state.starboard_m += 4.0 * (2.0 * PI * ratio).sin();
        }),
    );
    assert_eq!(assessment(&swaying).cause, "graded");
    assert_eq!(swaying.result.pass_grade, PassGrade::Ok);
}

#[test]
fn a_final_turn_finished_above_600_ft_is_graded() {
    let pass = CaseOnePass {
        groove_length_nm: 1.0,
        ..CaseOnePass::textbook()
    };
    // Held at 700 ft to the roll-out, then down to the slope at 1/4 NM, or not at all.
    let high_until = |to_nm: f64| {
        fly_path(
            pass,
            approach_changed(case_one_path(&pass), |astern_m, state| {
                let kept = ((astern_m - to_nm * NM) / ((0.95 - to_nm) * NM)).clamp(0.0, 1.0);
                state.altitude_m += (700.0 * FT - state.altitude_m).max(0.0) * kept;
            }),
        )
    };
    let corrected = high_until(0.25);
    let entry = assessment(&corrected).groove.entry.as_ref();
    let entry = entry.expect("a roll-out above 600 ft is a roll-out");
    assert_eq!(entry.last_turn_arm_reason, "port_pattern_turn_above_600_ft");
    assert_eq!(assessment(&corrected).cause, "graded");
    assert_grade(&corrected, PassGrade::NoGrade, "high all along the groove");
    assert_eq!(corrected.result.grade_points, Some(2.0));

    let never = fly_path(pass, held_high(case_one_path(&pass), 700.0));
    assert!(assessment(&never).groove.flown_above_ceiling);
    assert_grade(&never, PassGrade::NoGrade, "700 ft to abeam the spot");
    assert_eq!(never.result.grade_points, Some(2.0));
}

#[test]
fn a_landing_dcs_did_not_report_is_read_whatever_came_before() {
    let silent = CaseOnePass {
        touchdown_event: false,
        on_deck_s: 15.0,
        ..CaseOnePass::textbook()
    };
    // The live groove starts below 300 ft: at 400 ft to abeam the spot it never did.
    let high = fly_path(silent, held_high(case_one_path(&silent), 400.0));
    assert!(matches!(high.result.grading, Grading::Recovered { .. }));
    assert_grade(&high, PassGrade::NoGrade, "400 ft, no event");
    assert_eq!(high.result.grade_points, Some(2.0));
    assert!(high.ended_at_s.is_some());

    // DCS called a waveoff and the pilot landed: the landing is the outcome, as with an event.
    let called = fly(CaseOnePass {
        waveoff_call_before_contact_s: Some(15.0),
        ..silent
    });
    assert!(matches!(called.result.grading, Grading::Recovered { .. }));
    assert_grade(&called, PassGrade::Perfect, "landed after the call");
    assert!(called
        .result
        .grade_reason
        .contains("DCS called a waveoff on this pass"));
}

#[test]
fn a_roll_out_beyond_three_quarter_nm_is_found_at_ten_samples_a_second() {
    let flown = fly(CaseOnePass {
        groove_length_nm: 1.0,
        sample_every: 2,
        touchdown_event: false,
        on_deck_s: 15.0,
        ..CaseOnePass::textbook()
    });
    let assessment = assessment(&flown);
    let entry = assessment.groove.entry.as_ref().expect("a groove entry");
    assert!(entry.distance_m > 1_500.0, "{}", entry.distance_m);
    assert_eq!(assessment.cause, "graded");
    assert_grade(&flown, PassGrade::Perfect, "10 Hz");
}

/// One simulated Case 3 pass. Lateral positions are those of the aircraft origin, in metres to
/// starboard of the ship's centreline; distances are measured astern of the spot station.
///
/// It starts at 2.9 NM, where the 3 degree glide slope to 120 ft abeam the spot passes 1 043 ft,
/// or nearer when the slope flown is above 1 070 ft there (2.6 NM on the ball of the DCS Tarawa):
/// `Track` stops above 1 100 ft or beyond 3.5 NM.
#[derive(Debug, Clone, Copy)]
struct CaseThreePass {
    /// Lateral position of the final, then of the last part of the approach.
    final_m: f64,
    visual_m: f64,
    /// Distances between which the aircraft moves from the one to the other.
    offset_from_nm: f64,
    offset_to_nm: f64,
    /// Lateral deviation flown between 450 and 200 m, largest at 325 m, then corrected.
    corrected_deviation_m: f64,
    /// Lateral deviation taken between 400 and 200 m and kept to the hover.
    kept_deviation_m: f64,
    slope: Slope,
    /// Height error taken between 400 and 100 m, and lost between the ramp and 20 m.
    ramp_error_m: f64,
    /// Height taken over the deck, between the ramp and 20 m astern of the spot, and kept in the
    /// hover (negative: lost).
    level_climb_m: f64,
    /// Lateral deviation over the deck, largest 30 m astern of the spot, then corrected.
    level_drift_m: f64,
    /// The aircraft first stops this far astern of the spot for 3 s, then moves up to it.
    hover_short_m: f64,
    /// How the aircraft comes down: vertically, or rolling on without ever stopping.
    rolling_landing: bool,
}

/// The slope flown.
#[derive(Debug, Clone, Copy)]
enum Slope {
    /// The one of the approach offset to port: 3 degrees to 120 ft abeam the spot.
    ToAbeamTheSpot,
    /// To the pilot's eye 50 ft above the deck at the ramp, then level: 3 degrees in the manual
    /// (§6.5.2.1), 3.5 degrees for the ball of the DCS Tarawa.
    ToTheRamp { degrees: f64 },
}

impl CaseThreePass {
    /// Lateral position of the tramline approach: the one that ends with the pilot reference
    /// over the spot.
    fn tramline_m() -> f64 {
        let CarrierRecovery::Vstol { landing_point, .. } =
            &CarrierInfo::by_type("LHA_Tarawa").unwrap().recovery
        else {
            unreachable!("the simulation flies a V/STOL carrier")
        };
        landing_point.x - AirplaneInfo::by_type("AV8BNA").unwrap().landing_reference.x
    }

    /// Lateral position of the port approach axis, one wingspan outside the deck edge.
    fn port_axis_m() -> f64 {
        let CarrierRecovery::Vstol {
            approach_axis_port_m,
            ..
        } = &CarrierInfo::by_type("LHA_Tarawa").unwrap().recovery
        else {
            unreachable!("the simulation flies a V/STOL carrier")
        };
        -approach_axis_port_m
    }

    /// Straight in at `lateral_m` all the way.
    fn straight(lateral_m: f64) -> Self {
        Self {
            final_m: lateral_m,
            visual_m: lateral_m,
            offset_from_nm: 1.5,
            offset_to_nm: 1.0,
            corrected_deviation_m: 0.0,
            kept_deviation_m: 0.0,
            slope: Slope::ToAbeamTheSpot,
            ramp_error_m: 0.0,
            level_climb_m: 0.0,
            level_drift_m: 0.0,
            hover_short_m: 0.0,
            rolling_landing: false,
        }
    }

    /// On the tramline, following the ball of the DCS Tarawa.
    fn over_the_stern() -> Self {
        Self {
            slope: Slope::ToTheRamp { degrees: 3.5 },
            ..Self::straight(Self::tramline_m())
        }
    }

    /// Final on the tramline, then offset to port between the two distances.
    fn offset_between(offset_from_nm: f64, offset_to_nm: f64) -> Self {
        Self {
            visual_m: Self::port_axis_m(),
            offset_from_nm,
            offset_to_nm,
            ..Self::straight(Self::tramline_m())
        }
    }

    /// The whole pass in the ship's frame, one state per sample.
    fn path(&self) -> Vec<ShipRelative> {
        let carrier_info = CarrierInfo::by_type("LHA_Tarawa").unwrap();
        let plane_info = AirplaneInfo::by_type("AV8BNA").unwrap();
        let CarrierRecovery::Vstol {
            landing_point,
            target_altitude_ft,
            ramp_astern_of_spot_m: ramp_m,
            ..
        } = &carrier_info.recovery
        else {
            unreachable!("the simulation flies a V/STOL carrier")
        };
        let altitude_m = |astern_m: f64| {
            let slope_m = match self.slope {
                Slope::ToTheRamp { degrees } => {
                    landing_point.y + 50.0 * FT - AV8B_PILOT_EYE_ABOVE_ORIGIN_M
                        + (astern_m - ramp_m).max(0.0) * degrees.to_radians().tan()
                }
                Slope::ToAbeamTheSpot => {
                    target_altitude_ft * FT + astern_m * plane_info.glide_slope.to_radians().tan()
                }
            };
            let over_deck = smoothstep((ramp_m - astern_m) / (ramp_m - 20.0));
            slope_m
                + self.ramp_error_m * (smoothstep((400.0 - astern_m) / 300.0) - over_deck)
                + self.level_climb_m * over_deck
        };
        let lateral_m = |astern_m: f64| {
            let offset_nm = self.offset_from_nm - self.offset_to_nm;
            let ratio = (self.offset_from_nm - astern_m / NM) / offset_nm;
            let corrected = (PI * ((450.0 - astern_m) / 250.0).clamp(0.0, 1.0)).sin();
            let over_deck = (PI * ((55.0 - astern_m) / 50.0).clamp(0.0, 1.0)).sin();
            lerp(self.final_m, self.visual_m, smoothstep(ratio))
                + self.corrected_deviation_m * corrected.powi(2)
                + self.kept_deviation_m * smoothstep((400.0 - astern_m) / 200.0)
                + self.level_drift_m * over_deck.powi(2)
        };
        let hover_m = lateral_m(0.0);
        let state = |astern_m: f64, starboard_m, altitude_m, hovering, on_deck| ShipRelative {
            forward_m: landing_point.z - astern_m,
            starboard_m,
            altitude_m,
            roll_deg: 0.0,
            nose_on_ship_heading: hovering,
            on_deck,
        };
        let mut path = Vec::new();

        let touchdown_m = Self::tramline_m();
        let touchdown_altitude_m = landing_point.y - plane_info.landing_reference.y;

        // Final at 55 m/s of closure, then, from hover stop at 0.65 NM, a constant deceleration
        // that stops the aircraft at the spot station, or short of it.
        let closure_mps = 55.0;
        let hover_stop_m = 0.65 * NM;
        let mut astern_m = 2.9 * NM;
        while altitude_m(astern_m) > 1_070.0 * FT {
            astern_m -= 0.05 * NM;
        }
        if self.rolling_landing {
            // Never slower than 20 m/s over the deck: down from the ramp to the spot, no stop.
            while astern_m > 0.0 {
                let descent = smoothstep(1.0 - astern_m / ramp_m);
                let altitude_m = lerp(altitude_m(astern_m), touchdown_altitude_m, descent);
                path.push(state(astern_m, touchdown_m, altitude_m, false, false));
                let speed_mps = lerp(closure_mps, 20.0, smoothstep(1.0 - astern_m / hover_stop_m));
                astern_m -= speed_mps * SAMPLE_PERIOD_S;
            }
            for _ in 0..60 {
                path.push(state(0.0, touchdown_m, touchdown_altitude_m, true, true));
            }
            return path;
        }
        while astern_m > hover_stop_m {
            path.push(state(
                astern_m,
                lateral_m(astern_m),
                altitude_m(astern_m),
                false,
                false,
            ));
            astern_m -= closure_mps * SAMPLE_PERIOD_S;
        }
        let deceleration_s = 2.0 * hover_stop_m / closure_mps;
        let mut elapsed_s = 0.0;
        while elapsed_s < deceleration_s {
            let astern_m = self.hover_short_m
                + (hover_stop_m - self.hover_short_m) * (1.0 - elapsed_s / deceleration_s).powi(2);
            path.push(state(
                astern_m,
                lateral_m(astern_m),
                altitude_m(astern_m),
                false,
                false,
            ));
            elapsed_s += SAMPLE_PERIOD_S;
        }

        // Hover for 3 s, cross in 8 s when the approach was not already over the tramline, then
        // the vertical landing of the textbook Case 1 pass.
        let steps = |seconds: f64| (seconds / SAMPLE_PERIOD_S).round() as usize;
        let hover_altitude_m = altitude_m(0.0);
        if self.hover_short_m > 0.0 {
            for _ in 0..steps(3.0) {
                let astern_m = self.hover_short_m;
                path.push(state(astern_m, hover_m, altitude_m(astern_m), true, false));
            }
            // Up to the spot at 1.5 m/s on average.
            let move_s = self.hover_short_m / 1.5;
            for step in 1..=steps(move_s) {
                let ratio = smoothstep(step as f64 / steps(move_s) as f64);
                let astern_m = self.hover_short_m * (1.0 - ratio);
                path.push(state(astern_m, hover_m, altitude_m(astern_m), true, false));
            }
        }
        for _ in 0..steps(3.0) {
            path.push(state(0.0, hover_m, hover_altitude_m, true, false));
        }
        if (hover_m - touchdown_m).abs() > 1.0 {
            for step in 1..=steps(8.0) {
                let ratio = smoothstep(step as f64 / steps(8.0) as f64);
                let starboard_m = lerp(hover_m, touchdown_m, ratio);
                path.push(state(0.0, starboard_m, hover_altitude_m, true, false));
            }
        }
        for step in 1..=steps(10.0) {
            let ratio = step as f64 / steps(10.0) as f64;
            path.push(state(
                0.0,
                touchdown_m,
                lerp(hover_altitude_m, touchdown_altitude_m, ratio),
                true,
                step == steps(10.0),
            ));
        }
        for _ in 0..steps(3.0) {
            path.push(state(0.0, touchdown_m, touchdown_altitude_m, true, true));
        }
        path
    }

    fn fly(self) -> Flown {
        fly_path(CaseOnePass::textbook(), self.path())
    }
}

#[test]
fn a_case_three_pass_offset_to_port_is_graded_like_the_case_one_groove() {
    for (case, pass) in [
        (
            "offset to port all the way",
            CaseThreePass::straight(CaseThreePass::port_axis_m()),
        ),
        (
            "offset between 1.5 and 1.0 NM",
            CaseThreePass::offset_between(1.5, 1.0),
        ),
        (
            "offset between 1.0 and 0.6 NM",
            CaseThreePass::offset_between(1.0, 0.6),
        ),
    ] {
        let flown = pass.fly();
        assert!(
            matches!(flown.result.grading, Grading::Recovered { .. }),
            "{case}"
        );
        assert_grade(&flown, PassGrade::Perfect, case);
        let assessment = assessment(&flown);
        assert_eq!(assessment.cause, "graded", "{case}");
        let entry = assessment.groove.entry.as_ref().expect("groove entry");
        assert_eq!(entry.trigger, "case_iii_straight_in_three_quarter_nm");
        assert_near(entry.distance_m, 0.75 * NM, 25.0, case);
        assert_eq!(
            assessment.graded_phases,
            ["hover_abeam", "cross", "vertical_descent"],
            "{case}"
        );
        assert!(assessment.episodes.is_empty(), "{case}");
        assert_eq!(axis(&flown), ApproachAxis::PortOffset, "{case}");
        assert_eq!(flown.result.graded_axis_offset_m(), 0.0, "{case}");
    }
}

#[test]
fn the_approach_flown_is_named_from_the_graded_groove() {
    use crate::flown_approach::FlownApproach;
    for (case, flown, expected) in [
        (
            "Case 1",
            fly(CaseOnePass::textbook()),
            FlownApproach::OverheadPattern,
        ),
        (
            "Case 1 over the stern",
            fly(CaseOnePass {
                over_the_stern: true,
                ..CaseOnePass::textbook()
            }),
            FlownApproach::OverheadPattern,
        ),
        (
            "Case 3 offset between 1.0 and 0.6 NM",
            CaseThreePass::offset_between(1.0, 0.6).fly(),
            FlownApproach::StraightIn,
        ),
        (
            "Case 3 over the stern",
            CaseThreePass::over_the_stern().fly(),
            FlownApproach::StraightIn,
        ),
    ] {
        let evidence = flown.result.flown_approach();
        assert_eq!(evidence.kind, expected, "{case}");
        let entry = assessment(&flown).groove.entry.as_ref().unwrap();
        let segment = evidence
            .longest_straight_segment
            .expect("the entry lies on a straight segment");
        assert!(
            (segment.start_time_dcs..=segment.end_time_dcs).contains(&entry.timestamp_dcs),
            "{case}: {segment:?}"
        );
        assert_eq!(
            segment.start_distance_m >= 2.0 * NM,
            expected == FlownApproach::StraightIn,
            "{case}: {segment:?}"
        );
    }
}

fn axis(flown: &Flown) -> ApproachAxis {
    assessment(flown)
        .approach_axis
        .as_ref()
        .expect("a graded groove has an approach axis")
        .axis
}

/// On the tramline, on the slope of the manual instead of the ball of the DCS ship.
fn over_the_stern_at_three_degrees() -> CaseThreePass {
    CaseThreePass {
        slope: Slope::ToTheRamp { degrees: 3.0 },
        ..CaseThreePass::over_the_stern()
    }
}

#[test]
fn a_pass_over_the_stern_is_graded_from_the_tramline() {
    let case_one = CaseOnePass {
        over_the_stern: true,
        ..CaseOnePass::textbook()
    };
    for (case, flown) in [
        (
            "Case 3 on the DCS ball",
            CaseThreePass::over_the_stern().fly(),
        ),
        (
            "Case 3 at 3 degrees",
            over_the_stern_at_three_degrees().fly(),
        ),
        // §6.3: over the stern "when circumstances dictate" in Case 1 as well.
        ("Case 1", fly(case_one)),
    ] {
        assert!(
            matches!(flown.result.grading, Grading::Recovered { .. }),
            "{case}"
        );
        assert_eq!(flown.result.spot_grade, Some(SpotGrade::A), "{case}");
        assert_grade(&flown, PassGrade::Perfect, case);
        let assessment = assessment(&flown);
        assert_eq!(assessment.cause, "graded", "{case}");
        assert_eq!(
            assessment.reason,
            "_OK_: groove over the stern, level flight over the deck, hover over the spot and \
             landing without any deviation, on the spot.",
            "{case}"
        );
        assert!(assessment.episodes.is_empty(), "{case}");
        // The hover and the cross abeam the spot do not exist on this approach.
        assert_eq!(
            assessment.graded_phases,
            ["level_over_deck", "hover_over_spot", "vertical_descent"],
            "{case}"
        );
        let found = &phases(&flown).phases;
        assert!(
            found.hover_abeam.is_none() && found.cross.is_none(),
            "{case}"
        );
        let level = found.level_over_deck.unwrap();
        let hover = found.hover_over_spot.unwrap();
        for height in [
            level.eye_height_above_deck_ft,
            hover.eye_height_above_deck_ft,
        ] {
            assert_near(height.min, 50.0, 0.1, case);
            assert_near(height.max, 50.0, 0.1, case);
        }
        assert!(hover.distance_from_spot_m.max < 1.0, "{case}: {hover:?}");
        assert_eq!(level.interval.end_time_dcs, hover.interval.start_time_dcs);

        let choice = assessment.approach_axis.as_ref().unwrap();
        assert_eq!(choice.axis, ApproachAxis::Tramline, "{case}");
        assert_near(choice.tramline_starboard_of_port_axis_m, 20.71, 1e-6, case);
        assert_near(
            choice.worst_lineup_from_port_axis_deg.unwrap(),
            7.86,
            0.01,
            case,
        );
        assert_near(
            choice.worst_lineup_from_tramline_deg.unwrap(),
            0.0,
            1e-6,
            case,
        );
        // The 10 degree guard follows the axis: from the port one, the groove would stop 117 m
        // astern of the spot. It ends at the ramp, where the level flight begins.
        let groove = &assessment.groove;
        assert_eq!(groove.end_basis, "ramp", "{case}");
        assert_near(
            groove.coverage.unwrap().closest_distance_m.unwrap(),
            59.29,
            1.0,
            case,
        );
        // The groove is measured from the smoothed ship position, the phases from the raw one.
        assert_near(
            groove.end_time_dcs.unwrap(),
            level.interval.start_time_dcs,
            0.5,
            case,
        );
    }
}

#[test]
fn over_the_stern_the_height_is_read_from_the_slope_to_the_ramp() {
    // Aimed at 120 ft over the spot, as on the port axis: 5 m above the slope at the ramp.
    let aimed_at_the_spot = CaseThreePass {
        slope: Slope::ToAbeamTheSpot,
        ..CaseThreePass::over_the_stern()
    };
    let flown = aimed_at_the_spot.fly();
    assert_eq!(axis(&flown), ApproachAxis::Tramline);
    assert_grade(&flown, PassGrade::NoGrade, "aimed at 120 ft over the spot");
    let assessment = assessment(&flown);
    // Still 5 m high just after the ramp, then down to 2 m over the spot, inside the first size.
    let read: Vec<_> = assessment
        .episodes
        .iter()
        .map(|episode| {
            (
                episode.axis,
                episode.peak_classification,
                episode.maximum_severity,
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (GradingAxis::Glideslope, "high", EpisodeSeverity::Large),
            (GradingAxis::LevelHeight, "high", EpisodeSeverity::Small)
        ]
    );
    assert_eq!(
        assessment.graded_phases,
        ["level_over_deck", "hover_over_spot", "vertical_descent"]
    );

    // Steeper or shallower than both published slopes, down to the same point.
    for (degrees, grade) in [
        (2.8, PassGrade::Perfect),
        (3.7, PassGrade::Perfect),
        (2.6, PassGrade::Ok),
        (3.95, PassGrade::Ok),
    ] {
        let flown = CaseThreePass {
            slope: Slope::ToTheRamp { degrees },
            ..CaseThreePass::over_the_stern()
        }
        .fly();
        assert_grade(&flown, grade, &format!("{degrees} degrees"));
    }

    // Off the slope at the ramp, then back at 50 ft over the deck: the eye at 47, 40 then 34 ft,
    // and at 52 then 66 ft.
    for (ramp_error_m, grade) in [
        (-0.8, PassGrade::Ok),
        (-3.0, PassGrade::OkParentheses),
        (-5.0, PassGrade::Cut),
        (0.6, PassGrade::Ok),
        (5.0, PassGrade::NoGrade),
    ] {
        let flown = CaseThreePass {
            ramp_error_m,
            ..CaseThreePass::over_the_stern()
        }
        .fly();
        assert_grade(&flown, grade, &format!("{ramp_error_m} m at the ramp"));
    }
}

#[test]
fn each_deviation_over_the_deck_is_graded_where_it_happens() {
    let level = ApproachZone::Level;
    let hover = ApproachZone::Hover;
    let stern = CaseThreePass::over_the_stern();
    for (case, pass, grade, expected) in [
        (
            "4 m of height taken over the deck",
            CaseThreePass {
                level_climb_m: 4.0,
                ..stern
            },
            PassGrade::OkParentheses,
            Some((GradingAxis::SpotHoverHeight, hover, "high")),
        ),
        (
            "4 m of height lost over the deck",
            CaseThreePass {
                level_climb_m: -4.0,
                ..stern
            },
            PassGrade::OkParentheses,
            Some((GradingAxis::SpotHoverHeight, hover, "low")),
        ),
        (
            "7 m of height taken over the deck",
            CaseThreePass {
                level_climb_m: 7.0,
                ..stern
            },
            PassGrade::NoGrade,
            Some((GradingAxis::SpotHoverHeight, hover, "high")),
        ),
        (
            "4 m to starboard of the tramline over the deck",
            CaseThreePass {
                level_drift_m: 4.0,
                ..stern
            },
            PassGrade::Perfect,
            None,
        ),
        (
            "7 m to starboard of the tramline over the deck, corrected",
            CaseThreePass {
                level_drift_m: 7.0,
                ..stern
            },
            PassGrade::Ok,
            Some((GradingAxis::LevelLateral, level, "right")),
        ),
        (
            "16 m to port of the tramline over the deck, corrected",
            CaseThreePass {
                level_drift_m: -16.0,
                ..stern
            },
            PassGrade::OkParentheses,
            Some((GradingAxis::LevelLateral, level, "left")),
        ),
        (
            "hover 7 m short of the spot, then over it",
            CaseThreePass {
                hover_short_m: 7.0,
                ..stern
            },
            PassGrade::Ok,
            Some((GradingAxis::SpotHoverDrift, hover, "off_spot")),
        ),
        (
            "hover 18 m short of the spot, then over it",
            CaseThreePass {
                hover_short_m: 18.0,
                ..stern
            },
            PassGrade::NoGrade,
            Some((GradingAxis::SpotHoverDrift, hover, "off_spot")),
        ),
    ] {
        let flown = pass.fly();
        assert_grade(&flown, grade, case);
        let assessment = assessment(&flown);
        assert_eq!(assessment.cause, "graded", "{case}");
        let deciding = assessment
            .episodes
            .iter()
            .max_by(|left, right| left.effective_severity.total_cmp(&right.effective_severity))
            .map(|episode| (episode.axis, episode.peak_zone, episode.peak_classification));
        assert_eq!(deciding, expected, "{case}: {:?}", assessment.episodes);
        // The groove, flown before, stays clean: a pilot reads where the deviation was.
        assert!(
            assessment
                .episodes
                .iter()
                .all(|episode| episode.axis.is_vstol_phase()),
            "{case}"
        );
    }
}

#[test]
fn the_reasons_over_the_deck_name_the_phase() {
    let stern = CaseThreePass::over_the_stern();
    for (pass, start) in [
        (
            CaseThreePass {
                level_climb_m: 7.0,
                ..stern
            },
            "--: stationnaire au-dessus du spot trop haut, écart moyen",
        ),
        (
            CaseThreePass {
                level_drift_m: -16.0,
                ..stern
            },
            "(OK): palier à gauche de la tramline, écart gros",
        ),
        (
            CaseThreePass {
                hover_short_m: 18.0,
                ..stern
            },
            "--: stationnaire décalé du spot, écart gros",
        ),
    ] {
        let flown = pass.fly();
        let reason = &flown.result.grade_reason;
        assert!(reason.starts_with(start), "{reason}");
    }
}

#[test]
fn a_rolling_landing_over_the_stern_has_no_phase_over_the_deck_to_grade() {
    let flown = CaseThreePass {
        rolling_landing: true,
        ..CaseThreePass::over_the_stern()
    }
    .fly();
    let assessment = assessment(&flown);
    assert_eq!(assessment.groove.end_basis, "ramp");
    assert!(assessment.graded_phases.is_empty());
    assert_eq!(assessment.cause, "graded", "{}", assessment.reason);
    assert!(assessment.episodes.is_empty(), "{:?}", assessment.episodes);
}

#[test]
fn the_phases_of_one_approach_are_never_graded_on_the_other() {
    // Offset to port all the way, on the slope of the OLS: the ramp ends nothing there.
    let port = CaseThreePass::straight(CaseThreePass::port_axis_m()).fly();
    assert_ne!(assessment(&port).groove.end_basis, "ramp");
    assert_eq!(
        assessment(&port).groove.slope.reference,
        "to_120_ft_abeam_the_spot"
    );
    let found = &phases(&port).phases;
    assert!(found.level_over_deck.is_none() && found.hover_over_spot.is_none());
}

#[test]
fn the_axis_does_not_depend_on_the_ship_heading_or_speed() {
    for (ship_heading_deg, ship_speed_kt) in [(135.0, 15.0), (270.0, 25.0), (42.0, 0.0)] {
        let ship = CaseOnePass {
            ship_heading_deg,
            ship_speed_mps: ship_speed_kt * NM / 3_600.0,
            ..CaseOnePass::textbook()
        };
        for (pass, expected) in [
            (CaseThreePass::over_the_stern(), ApproachAxis::Tramline),
            (
                CaseThreePass::offset_between(1.0, 0.6),
                ApproachAxis::PortOffset,
            ),
        ] {
            let case = format!("{expected:?}, heading {ship_heading_deg}, {ship_speed_kt} kt");
            let flown = fly_path(ship, pass.path());
            assert_eq!(axis(&flown), expected, "{case}");
            assert_grade(&flown, PassGrade::Perfect, &case);
        }
    }
}

#[test]
fn a_real_lineup_deviation_is_graded_on_either_axis() {
    for (name, on_axis, expected) in [
        (
            "port",
            CaseThreePass::straight(CaseThreePass::port_axis_m()),
            ApproachAxis::PortOffset,
        ),
        (
            "tramline",
            CaseThreePass::over_the_stern(),
            ApproachAxis::Tramline,
        ),
    ] {
        for side in [-1.0, 1.0] {
            // (corrected, kept, grade): metres off the axis inside 1/4 NM.
            for (corrected_m, kept_m, grade) in [
                (6.0, 0.0, PassGrade::Ok),
                (12.0, 0.0, PassGrade::OkParentheses),
                (0.0, 6.0, PassGrade::OkParentheses),
                (0.0, 12.0, PassGrade::NoGrade),
            ] {
                let case = format!("{name}: {side:+} x ({corrected_m} corrected, {kept_m} kept)");
                let flown = CaseThreePass {
                    corrected_deviation_m: side * corrected_m,
                    kept_deviation_m: side * kept_m,
                    ..on_axis
                }
                .fly();
                assert_grade(&flown, grade, &case);
                let lineup = assessment(&flown)
                    .episodes
                    .iter()
                    .find(|episode| episode.axis == GradingAxis::Lineup)
                    .unwrap_or_else(|| panic!("{case}: no lineup episode"));
                assert_eq!(lineup.peak_zone, ApproachZone::InClose, "{case}");
                // Twelve metres kept towards the other axis leave the aircraft nearer to it, but
                // gross from both: the slope it followed tells which approach it flew.
                assert_eq!(axis(&flown), expected, "{case}");
                assert_eq!(lineup.peak_value.signum(), side, "{case}");
            }
        }
    }
}

#[test]
fn an_aircraft_between_the_two_axes_is_graded_from_the_nearest() {
    // Metres to starboard of the port axis; the tramline is at 20.71 m.
    for (held_m, expected, grade) in [
        (5.0, ApproachAxis::PortOffset, PassGrade::OkParentheses),
        (7.0, ApproachAxis::PortOffset, PassGrade::OkParentheses),
        (9.0, ApproachAxis::PortOffset, PassGrade::NoGrade),
        (12.0, ApproachAxis::Tramline, PassGrade::NoGrade),
        (14.0, ApproachAxis::Tramline, PassGrade::OkParentheses),
        (17.0, ApproachAxis::Tramline, PassGrade::OkParentheses),
    ] {
        let case = format!("held {held_m} m to starboard of the port axis");
        let flown = CaseThreePass {
            slope: match expected {
                ApproachAxis::PortOffset => Slope::ToAbeamTheSpot,
                ApproachAxis::Tramline => Slope::ToTheRamp { degrees: 3.5 },
            },
            ..CaseThreePass::straight(CaseThreePass::port_axis_m() + held_m)
        }
        .fly();
        assert_eq!(axis(&flown), expected, "{case}");
        assert_grade(&flown, grade, &case);
    }
}

#[test]
fn the_slope_flown_settles_the_axis_only_when_neither_was_held() {
    // Metres to starboard of the port axis; the tramline is at 20.71 m, and a lineup error is
    // gross from 7.86 m.
    for held_m in [8.0, 9.0, 10.0, 11.0, 12.0, 12.8] {
        for (slope, expected) in [
            (Slope::ToAbeamTheSpot, ApproachAxis::PortOffset),
            (Slope::ToTheRamp { degrees: 3.5 }, ApproachAxis::Tramline),
            (Slope::ToTheRamp { degrees: 3.0 }, ApproachAxis::Tramline),
        ] {
            let case = format!("held {held_m} m, {slope:?}");
            let flown = CaseThreePass {
                slope,
                ..CaseThreePass::straight(CaseThreePass::port_axis_m() + held_m)
            }
            .fly();
            let choice = assessment(&flown).approach_axis.as_ref().expect("an axis");
            assert_eq!(choice.axis, expected, "{case}");
            assert_eq!(choice.basis, "nearest_slope_neither_axis_held", "{case}");
            assert_grade(&flown, PassGrade::NoGrade, &case);
        }
    }
    // Within 3 degrees of the port axis, the lineup decides, whatever the slope: following the
    // ship's OLS down to the ramp there stays far too low abeam the spot.
    let low_on_the_port_axis = CaseThreePass {
        slope: Slope::ToTheRamp { degrees: 3.5 },
        ..CaseThreePass::straight(CaseThreePass::port_axis_m() + 7.0)
    }
    .fly();
    let choice = assessment(&low_on_the_port_axis)
        .approach_axis
        .as_ref()
        .expect("an axis");
    assert_eq!(choice.axis, ApproachAxis::PortOffset);
    assert_eq!(choice.basis, "smallest_worst_lineup");
    assert_eq!(choice.worst_slope_from_port_deg, None);
    assert_grade(
        &low_on_the_port_axis,
        PassGrade::Cut,
        "low on the port axis",
    );
}

#[test]
fn the_later_the_offset_the_lower_the_grade() {
    for (from_nm, to_nm, grade) in [
        (1.0, 0.6, PassGrade::Perfect),
        (0.6, 0.4, PassGrade::Ok),
        (0.4, 0.2, PassGrade::Ok),
        (0.3, 0.1, PassGrade::Ok),
        (0.25, 0.05, PassGrade::OkParentheses),
        (0.2, 0.03, PassGrade::NoGrade),
    ] {
        let to_port = CaseThreePass::offset_between(from_nm, to_nm);
        let to_the_tramline = CaseThreePass {
            final_m: to_port.visual_m,
            visual_m: to_port.final_m,
            slope: Slope::ToTheRamp { degrees: 3.5 },
            ..to_port
        };
        for (pass, expected) in [
            (to_port, ApproachAxis::PortOffset),
            (to_the_tramline, ApproachAxis::Tramline),
        ] {
            let case = format!("to {expected:?} between {from_nm} and {to_nm} NM");
            let flown = pass.fly();
            assert_eq!(axis(&flown), expected, "{case}");
            assert_grade(&flown, grade, &case);
        }
    }
}

#[test]
fn an_offset_pass_that_follows_the_ball_down_to_the_ramp_reads_low() {
    // The ball leads over the stern. Offset to port, the manual ends the slope at 120 ft abeam the
    // spot (§6.3), 7 ft higher and 60 m further: following the ball all the way is low there.
    for degrees in [3.0, 3.5] {
        let flown = CaseThreePass {
            slope: Slope::ToTheRamp { degrees },
            ..CaseThreePass::straight(CaseThreePass::port_axis_m())
        }
        .fly();
        assert_eq!(axis(&flown), ApproachAxis::PortOffset);
        assert!(
            assessment(&flown).episodes.iter().any(|episode| {
                episode.axis == GradingAxis::Glideslope && episode.peak_classification == "low"
            }),
            "{degrees}"
        );
        assert_grade(&flown, PassGrade::Cut, &format!("{degrees} degrees"));
    }
}

#[test]
fn what_the_pilot_reads_follows_the_axis_and_the_report_keeps_the_port_one() {
    let flown = CaseThreePass::over_the_stern().fly();
    let result = &flown.result;
    let shown = result.displayed_gates();
    for (recorded, shown) in [
        (
            &result.gate_deviations.at_three_quarter_nm,
            &shown.at_three_quarter_nm,
        ),
        (&result.gate_deviations.at_half_nm, &shown.at_half_nm),
        (&result.gate_deviations.at_quarter_nm, &shown.at_quarter_nm),
    ] {
        let (recorded, shown) = (recorded.as_ref().unwrap(), shown.as_ref().unwrap());
        assert_near(recorded.lineup_ft, 20.71 / FT, 0.1, "recorded lineup");
        assert_near(shown.lineup_ft, 0.0, 0.1, "shown lineup");
        assert_near(shown.lineup_deg, 0.0, 0.01, "shown lineup angle");
        // The slope as well: on the ball of the DCS ship, the pass is on reference.
        // Half a foot for the smoothed ship position, which lags the raw one.
        assert_near(shown.gs_deviation_deg, 0.0, 0.03, "shown slope");
        assert_near(shown.gs_deviation_ft, 0.0, 0.6, "shown height");
    }
    let quarter = result.gate_deviations.at_quarter_nm.as_ref().unwrap();
    assert_near(quarter.gs_deviation_deg, -0.19, 0.03, "recorded slope");
    assert!(result
        .displayed_trajectory()
        .iter()
        .all(|sample| sample.distance_m >= 59.29));
    // The notes written without an episode or a DCS comment describe the same gates.
    let policy = crate::grading::CatobarGradingPolicy::default();
    let notes = |gates: &crate::track::GateDeviations, trajectory: &[_]| {
        crate::grading::describe_measured_deviations(gates, trajectory, &policy)
    };
    assert_eq!(notes(&shown, &result.displayed_trajectory()), "");
    assert!(
        notes(&result.gate_deviations, &result.trajectory_deviations)
            .contains("right of centerline")
    );

    // On the port axis, nothing is moved.
    let port = CaseThreePass::offset_between(1.5, 1.0).fly();
    assert_eq!(*port.result.displayed_gates(), port.result.gate_deviations);
    assert_eq!(
        *port.result.displayed_trajectory(),
        port.result.trajectory_deviations
    );

    let json = serde_json::to_value(assessment(&flown)).unwrap();
    let block = &json["approach_axis"];
    let slope = &json["groove"]["slope"];
    assert_eq!(
        slope["reference"],
        "to_the_eye_50_ft_above_the_deck_at_the_ramp"
    );
    assert_eq!(
        (&slope["lowest_deg"], &slope["highest_deg"]),
        (&3.0.into(), &3.5.into())
    );
    assert_eq!(block["axis"], "tramline");
    assert_eq!(block["basis"], "smallest_worst_lineup");
    assert_eq!(block["judged_from_m"], 463.0);
    assert_eq!(block["judged_to_m"], 50.0);
    assert!(block["sample_count"].as_u64().unwrap() > 100);
    assert!(block["reason"]
        .as_str()
        .unwrap()
        .starts_with("Flown over the stern on the tramline"));
}
