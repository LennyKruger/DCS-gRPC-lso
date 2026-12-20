//! Deterministic AV-8B / LHA Tarawa Case 1 pass, flown through the real `Track` from the
//! downwind leg to the vertical landing.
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

use std::f64::consts::PI;

use ultraviolet::{DRotor3, DVec3};

use crate::data::{AirplaneInfo, CarrierInfo, CarrierRecovery};
use crate::grading::{PassGrade, SpotGrade};
use crate::track::{Completeness, GateStatus, Grading, Track, TrackResult};
use crate::transform::Transform;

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
    /// Distance astern of the spot at which the aircraft rolls out wings level on the axis.
    groove_length_nm: f64,
    /// Altitude held from roll-out until the 3 degree glide slope is intercepted. A roll-out
    /// that is already under the glide slope starts on it instead.
    groove_altitude_ft: f64,
    /// Where the pilot reference touches down, forward of the spot.
    touchdown_past_spot_m: f64,
}

impl CaseOnePass {
    fn textbook() -> Self {
        Self {
            ship_heading_deg: 0.0,
            ship_speed_mps: 15.0 * NM / 3_600.0,
            abeam_distance_nm: 0.9,
            groove_length_nm: 0.75,
            groove_altitude_ft: 350.0,
            touchdown_past_spot_m: 0.0,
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
    } = &carrier_info.recovery
    else {
        unreachable!("the simulation flies a V/STOL carrier")
    };
    let glide_slope_tan = plane_info.glide_slope.to_radians().tan();
    let hover_altitude_m = target_altitude_ft * FT;
    let glide_slope_altitude_m = |astern_m: f64| hover_altitude_m + astern_m * glide_slope_tan;

    let station_m = landing_point.z;
    let axis_m = -approach_axis_port_m;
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
            roll_out_altitude_m.min(glide_slope_altitude_m(astern_m)),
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
    let steps = |seconds: f64| (seconds / SAMPLE_PERIOD_S).round() as usize;
    for _ in 0..steps(3.0) {
        path.push(hovering(station_m, axis_m, hover_altitude_m, false));
    }
    for step in 1..=steps(8.0) {
        let ratio = smoothstep(step as f64 / steps(8.0) as f64);
        path.push(hovering(
            lerp(station_m, touchdown_forward_m, ratio),
            lerp(axis_m, touchdown_starboard_m, ratio),
            hover_altitude_m,
            false,
        ));
    }
    for step in 1..=steps(10.0) {
        let ratio = step as f64 / steps(10.0) as f64;
        path.push(hovering(
            touchdown_forward_m,
            touchdown_starboard_m,
            lerp(hover_altitude_m, touchdown_altitude_m, ratio),
            step == steps(10.0),
        ));
    }
    for _ in 0..steps(3.0) {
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
}

fn fly(pass: CaseOnePass) -> Flown {
    let carrier_info = CarrierInfo::by_type("LHA_Tarawa").unwrap();
    let plane_info = AirplaneInfo::by_type("AV8BNA").unwrap();
    let path = ship_relative_path(&pass, carrier_info, plane_info);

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

    let mut track = Track::new("pilot", carrier_info, plane_info);
    let mut landed = false;
    let mut duplicate_land_accepted = false;
    let mut samples_on_deck = 0;
    for (index, state) in path.iter().enumerate() {
        let time = index as f64 * SAMPLE_PERIOD_S;
        let position = world_position(index);
        let velocity = if index == 0 {
            (world_position(1) - position) / SAMPLE_PERIOD_S
        } else {
            (position - world_position(index - 1)) / SAMPLE_PERIOD_S
        };
        let plane_heading_deg = if state.nose_on_ship_heading {
            pass.ship_heading_deg
        } else {
            velocity.x.atan2(velocity.z).to_degrees().rem_euclid(360.0)
        };
        let plane_heading_rad = plane_heading_deg.to_radians();
        let plane = Transform {
            time,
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
        };
        let carrier = ship_at(time);
        assert!(
            track.next(&carrier, &plane, None),
            "the track ended at {time:.2} s, before the pass was over"
        );
        if state.on_deck {
            samples_on_deck += 1;
            if !landed {
                assert!(track.landed(&carrier, &plane), "touchdown event refused");
                landed = true;
            } else if samples_on_deck == (1.0 / SAMPLE_PERIOD_S) as usize {
                duplicate_land_accepted = track.landed(&carrier, &plane);
            }
        }
    }
    assert!(landed, "the simulated pass never reached the deck");
    Flown {
        result: track.finish(),
        duplicate_land_accepted,
    }
}

fn points(flown: &Flown) -> f64 {
    flown
        .result
        .grade_points
        .expect("a recovered pass with three valid gates earns points")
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
    assert_eq!(result.approach_grade, PassGrade::Ok);
    assert_eq!(result.pass_grade, PassGrade::Ok);
    assert_close(points(&flown), 5.0, "points");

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
        assert_eq!(flown.result.pass_grade, PassGrade::Ok, "{case}");
        assert_close(points(&flown), 5.0, &case);
        assert_eq!(flown.result.spot_grade, Some(SpotGrade::A), "{case}");
    }
}

#[test]
fn the_touchdown_distance_sets_the_spot_bonus_of_a_flown_pass() {
    for (touchdown_past_spot_m, spot_grade, expected_points) in [
        (0.0, SpotGrade::A, 5.0),
        (2.0, SpotGrade::B, 4.75),
        (4.0, SpotGrade::C, 4.5),
        (8.0, SpotGrade::D, 4.0),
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
        assert_eq!(flown.result.approach_grade, PassGrade::Ok, "{case}");
        assert_eq!(flown.result.pass_grade, PassGrade::Ok, "{case}");
        assert_close(points(&flown), expected_points, &case);
    }
}

// The three tests below record how the gates-only V/STOL rule reads variations that the manual
// allows or names. They describe the rule as it stands and are expected to change with it.

#[test]
fn a_short_doctrinal_groove_has_its_three_quarter_nm_gate_read_in_the_turn() {
    // The manual's groove is one-half to three-quarters of a nautical mile long, so an aircraft
    // rolling out at the short end is still turning when it passes 3/4 NM. The gate is valid
    // (inside the 10 degree lineup guard) and carries the lineup of the turn, which costs the
    // approach a grade although the groove itself is flown on the axis.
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
        assert_eq!(
            flown.result.approach_grade,
            PassGrade::OkParentheses,
            "{case}"
        );
        assert_eq!(flown.result.spot_grade, Some(SpotGrade::A), "{case}");
        assert_eq!(flown.result.pass_grade, PassGrade::Ok, "{case}");
        assert_close(points(&flown), 10.0 / 3.0 + 1.0, &case);
    }
}

#[test]
fn a_300_ft_groove_reads_slightly_low_at_three_quarter_nm() {
    // The manual's groove altitude is 300 to 350 ft. The reference path is a straight 3 degree
    // line to 120 ft abeam the spot, which stands at 359 ft at 3/4 NM: the lower end of the
    // manual's band is read as a slight low there.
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
    assert_eq!(flown.result.approach_grade, PassGrade::Ok);
    assert_close(points(&flown), 11.0 / 3.0 + 1.0, "points");
}

#[test]
fn a_groove_shorter_than_the_manual_allows_is_not_graded() {
    // Rolling out at 0.4 NM leaves the aircraft outside the 10 degree lineup guard at 3/4 NM:
    // the gate is not valid, and with three gates required the pass earns no grade and no
    // points, although the landing and its spot distance are recorded.
    let flown = fly(CaseOnePass {
        groove_length_nm: 0.4,
        ..CaseOnePass::textbook()
    });
    let result = &flown.result;
    assert_ne!(
        result.gate_deviations.three_quarter_quality.status,
        GateStatus::Valid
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
        Completeness::InsufficientGates
    );
    assert_eq!(result.pass_grade, PassGrade::Incomplete);
    assert_eq!(result.grade_points, None);
    assert_eq!(result.spot_grade, Some(SpotGrade::A));
}
