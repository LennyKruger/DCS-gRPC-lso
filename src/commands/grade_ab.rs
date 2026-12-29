//! PROTOTYPE (branch `feature/ramp-aoa-grading-prototype`): read-only offline re-grading of
//! recorded JSON reports under the `CatobarGradingPolicy` steps of `STEPS` (baseline, then each
//! candidate switch added cumulatively). Reuses persisted `datums` and the exact production
//! geometry helper, exactly like `groove-ab`; it never edits the input and never affects live
//! grading. Output is a Markdown table so it can be pasted into a review document as-is.
//!
//! When the active configuration (`--config <file>`, or `lso.toml` beside the executable)
//! grades differently from the compiled defaults, one more column re-grades every report
//! under it and a closing summary counts the grades that change, so a trial file can be
//! judged on recorded passes before it is used live. The CATOBAR and the V/STOL tables each get
//! theirs, only when the settings of their own tables differ.

use std::path::{Path, PathBuf};

use crate::data::{AirplaneInfo, CarrierInfo, CarrierRecovery};
use crate::grading::{
    compute_catobar_assessment_with_policy, CatobarAssessment, CatobarEvidence,
    CatobarGradingPolicy,
};
use crate::track::{
    replay_gate_trajectory_and_groove, Datum, GateCaptureMethod, GateDatum, GateDeviations,
    GateQuality, GateStatus, ReplaySample, TrajectoryDeviation,
};
use crate::vstol_grading::{VstolAssessment, VstolGradingPolicy};

use super::groove_ab::{collect_json_files, normalized_recorded_grade, parse_grading};

#[derive(clap::Parser)]
pub struct Opts {
    /// A JSON recovery report, or a directory searched recursively for JSON reports.
    input: PathBuf,
    /// Also list every grading episode of every report under each policy step (one indented
    /// line per episode after the table row).
    #[clap(long)]
    episodes: bool,
}

#[derive(serde::Deserialize)]
struct ReportInput {
    #[serde(default)]
    recording_started_at: String,
    aircraft_type: String,
    carrier_type: String,
    touchdown_time_dcs: Option<f64>,
    grading: serde_json::Value,
    pass_grade: String,
    #[serde(default)]
    outcome: String,
    #[serde(default)]
    dcs_grading: Option<String>,
    #[serde(default)]
    wind_reference_established: bool,
    groove_time_secs: Option<f64>,
    groove_entry: Option<GrooveEntryInput>,
    /// Recorded gates and continuous trajectory: the exact evidence the live grader saw. Used
    /// in preference to a geometry replay from `datums`, whose `alt` is clamped at zero in the
    /// report and therefore softens the last metres before touchdown.
    #[serde(default)]
    gate_deviations: Option<GateDeviationsInput>,
    #[serde(default)]
    trajectory_deviations: Vec<TrajectoryInput>,
    datums: Vec<DatumInput>,
    /// V/STOL only, for the grading by episodes (`crate::vstol_grading`).
    #[serde(default)]
    grade_points: Option<f64>,
    #[serde(default)]
    spot_distance_m: Option<f64>,
    #[serde(default)]
    vstol_phases: Option<crate::vstol_grading::PhaseInput>,
    #[serde(default)]
    telemetry_quality: Option<TelemetryCausesInput>,
}

#[derive(serde::Deserialize)]
struct TelemetryCausesInput {
    #[serde(default)]
    unavailability_causes: Vec<String>,
}

#[derive(serde::Deserialize)]
struct GrooveEntryInput {
    timestamp_dcs: f64,
}

#[derive(serde::Deserialize)]
struct GateDeviationsInput {
    at_three_quarter_nm: Option<GateInput>,
    at_half_nm: Option<GateInput>,
    at_quarter_nm: Option<GateInput>,
    three_quarter_quality: GateQualityInput,
    half_quality: GateQualityInput,
    quarter_quality: GateQualityInput,
    /// Absent (false) in reports without a Case III straight-in groove entry.
    #[serde(default)]
    case_iii_straight_in: bool,
}

#[derive(serde::Deserialize)]
struct GateInput {
    gs_deviation_deg: f64,
    lineup_deg: f64,
    #[serde(default)]
    gs_deviation_ft: f64,
    #[serde(default)]
    lineup_ft: f64,
    timestamp_dcs: f64,
    distance_m: f64,
    #[serde(default)]
    sample_gap_ms: f64,
    #[serde(default)]
    skew_ms: f64,
    #[serde(default = "interpolated")]
    method: String,
}

fn interpolated() -> String {
    "interpolated".to_string()
}

#[derive(serde::Deserialize)]
struct GateQualityInput {
    status: String,
    #[serde(default)]
    bracket_gap_ms: Option<f64>,
    #[serde(default)]
    bracket_start_time_dcs: Option<f64>,
    #[serde(default)]
    bracket_end_time_dcs: Option<f64>,
}

#[derive(serde::Deserialize)]
struct TrajectoryInput {
    timestamp_dcs: f64,
    distance_m: f64,
    gs_deviation_deg: f64,
    lineup_deg: f64,
    /// Absent from reports written before 12 September 2026 (`project-derived-v4` and earlier),
    /// whose `lineup_deg` was computed against the vertical 75 m reference rather than the fixed
    /// 150 m lineup reference every later report carries; see `into_trajectory_deviation`.
    #[serde(default)]
    lineup_deviation_m: Option<f64>,
    #[serde(default)]
    track_angle_deg: f64,
    #[serde(default)]
    alt_m: f64,
    #[serde(default)]
    bank_deg: f64,
    #[serde(default)]
    sink_rate_mps: f64,
}

impl TrajectoryInput {
    /// The grader reads `lineup_deg` as the angle the lateral offset makes at a fixed 150 m
    /// reference inside 150 m (`track::NEAR_TOUCHDOWN_LINEUP_REFERENCE_M`, since 12 September
    /// 2026). A report from before that date has no `lineup_deviation_m` and stored its lineup
    /// against the vertical 75 m reference instead; its offset is recovered with that reference
    /// and re-expressed at 150 m, so the two generations of reports are graded on the same
    /// lateral metres. Reports that carry the offset are used as recorded.
    fn into_trajectory_deviation(self) -> TrajectoryDeviation {
        let (lineup_deg, lineup_deviation_m) = match self.lineup_deviation_m {
            Some(offset_m) => (self.lineup_deg, offset_m),
            None => {
                let offset_m = self.lineup_deg.to_radians().tan()
                    * self
                        .distance_m
                        .max(crate::track::NEAR_TOUCHDOWN_ANGLE_REFERENCE_M);
                let lineup_deg = offset_m
                    .atan2(
                        self.distance_m
                            .max(crate::track::NEAR_TOUCHDOWN_LINEUP_REFERENCE_M),
                    )
                    .to_degrees();
                (lineup_deg, offset_m)
            }
        };
        TrajectoryDeviation {
            timestamp_dcs: self.timestamp_dcs,
            distance_m: self.distance_m,
            gs_deviation_deg: self.gs_deviation_deg,
            lineup_deg,
            lineup_deviation_m,
            track_angle_deg: self.track_angle_deg,
            alt_m: self.alt_m,
            bank_deg: self.bank_deg,
            sink_rate_mps: self.sink_rate_mps,
        }
    }
}

impl GateInput {
    fn into_gate(self) -> GateDatum {
        GateDatum {
            gs_deviation_deg: self.gs_deviation_deg,
            lineup_deg: self.lineup_deg,
            gs_deviation_ft: self.gs_deviation_ft,
            lineup_ft: self.lineup_ft,
            timestamp_dcs: self.timestamp_dcs,
            distance_m: self.distance_m,
            sample_gap_ms: self.sample_gap_ms,
            skew_ms: self.skew_ms,
            method: if self.method == "measured" {
                GateCaptureMethod::Measured
            } else {
                GateCaptureMethod::Interpolated
            },
        }
    }
}

impl GateQualityInput {
    fn into_quality(self) -> GateQuality {
        GateQuality {
            status: match self.status.as_str() {
                "valid" => GateStatus::Valid,
                "late" => GateStatus::Late,
                "missing" => GateStatus::Missing,
                _ => GateStatus::Invalid,
            },
            reason: None,
            bracket_gap_ms: self.bracket_gap_ms,
            bracket_start_time_dcs: self.bracket_start_time_dcs,
            bracket_end_time_dcs: self.bracket_end_time_dcs,
            coverage_source: None,
        }
    }
}

impl GateDeviationsInput {
    fn into_gates(self) -> GateDeviations {
        GateDeviations {
            at_three_quarter_nm: self.at_three_quarter_nm.map(GateInput::into_gate),
            at_half_nm: self.at_half_nm.map(GateInput::into_gate),
            at_quarter_nm: self.at_quarter_nm.map(GateInput::into_gate),
            three_quarter_quality: self.three_quarter_quality.into_quality(),
            half_quality: self.half_quality.into_quality(),
            quarter_quality: self.quarter_quality.into_quality(),
            case_iii_straight_in: self.case_iii_straight_in,
        }
    }
}

#[derive(serde::Deserialize)]
struct DatumInput {
    time: f64,
    x: f64,
    y: f64,
    alt: f64,
    #[serde(default = "nan")]
    aoa: f64,
    #[serde(default = "default_true")]
    telemetry_valid: bool,
    #[serde(default)]
    skew_ms: f64,
    #[serde(default)]
    roll_deg: f64,
}

fn nan() -> f64 {
    f64::NAN
}

fn default_true() -> bool {
    true
}

/// The ten cumulative policy steps compared by this command, in column order. P3 is
/// `CatobarGradingPolicy::PROTOTYPE` (the production default from 14 September 2026), P6 the
/// `CONVENTION` policy as switched on 15 September 2026, P9 `CatobarGradingPolicy::CONVENTION`
/// as it stands (with the three additions of that evening's review).
pub(crate) const STEPS: [(&str, CatobarGradingPolicy); 10] = [
    ("P0 baseline", CatobarGradingPolicy::BASELINE),
    (
        "P1 +touchdown ends correction",
        CatobarGradingPolicy {
            touchdown_ends_correction_assessment: true,
            ..CatobarGradingPolicy::BASELINE
        },
    ),
    (
        "P2 +AoA 1 s persistence",
        CatobarGradingPolicy {
            touchdown_ends_correction_assessment: true,
            aoa_min_episode_duration_s: 1.0,
            ..CatobarGradingPolicy::BASELINE
        },
    ),
    (
        "P3 +AoA calibrated types only (PROTOTYPE)",
        CatobarGradingPolicy::PROTOTYPE,
    ),
    (
        "P4 +LSO convention table",
        CatobarGradingPolicy {
            lso_convention_table: true,
            ..CatobarGradingPolicy::PROTOTYPE
        },
    ),
    (
        "P5 +gross AoA tier 2 deg",
        CatobarGradingPolicy {
            lso_convention_table: true,
            aoa_large_error_deg: 2.0,
            ..CatobarGradingPolicy::PROTOTYPE
        },
    ),
    (
        "P6 +AoA swing 1 deg",
        CatobarGradingPolicy {
            lso_convention_table: true,
            aoa_large_error_deg: 2.0,
            aoa_oscillation_min_swing_deg: 1.0,
            ..CatobarGradingPolicy::PROTOTYPE
        },
    ),
    (
        "P7 +gross AoA needs 1 s",
        CatobarGradingPolicy {
            lso_convention_table: true,
            aoa_large_error_deg: 2.0,
            aoa_oscillation_min_swing_deg: 1.0,
            aoa_large_min_duration_s: 1.0,
            ..CatobarGradingPolicy::PROTOTYPE
        },
    ),
    (
        "P8 +series end at physical touchdown",
        CatobarGradingPolicy {
            lso_convention_table: true,
            aoa_large_error_deg: 2.0,
            aoa_oscillation_min_swing_deg: 1.0,
            aoa_large_min_duration_s: 1.0,
            series_ends_at_physical_touchdown: true,
            ..CatobarGradingPolicy::PROTOTYPE
        },
    ),
    (
        "P9 +height inside 100 m (CONVENTION)",
        CatobarGradingPolicy::CONVENTION,
    ),
];

/// The active configuration as an extra column of each table, or `None` where it grades exactly
/// like the compiled defaults (another column already shows that).
struct Configured {
    label: String,
    catobar: Option<CatobarGradingPolicy>,
    vstol: Option<VstolGradingPolicy>,
}

impl Configured {
    fn of(config: &crate::config::EffectiveConfig) -> Self {
        let (catobar, vstol) = (config.catobar_policy(), config.vstol_policy());
        Self {
            label: format!("config {} ({})", config.profile, config.short_sha256()),
            catobar: (catobar != CatobarGradingPolicy::default()).then_some(catobar),
            vstol: (vstol != VstolGradingPolicy::COMPILED).then_some(vstol),
        }
    }

    fn catobar_label(&self) -> Option<&str> {
        self.catobar.as_ref().map(|_| self.label.as_str())
    }

    fn vstol_label(&self) -> Option<&str> {
        self.vstol.as_ref().map(|_| self.label.as_str())
    }
}

/// How many reports of one table the configuration grades, and which grades it changes.
#[derive(Default)]
struct Changes {
    graded: usize,
    changed: std::collections::BTreeMap<(String, String), usize>,
}

impl Changes {
    fn count(&mut self, grades: Option<(String, String)>) {
        let Some((default_grade, configured_grade)) = grades else {
            return;
        };
        self.graded += 1;
        if default_grade != configured_grade {
            *self
                .changed
                .entry((default_grade, configured_grade))
                .or_default() += 1;
        }
    }
}

pub fn execute(opts: Opts) -> Result<(), crate::error::Error> {
    let files = collect_json_files(&opts.input)?;
    let configured = Configured::of(&crate::config::active());
    println!("{}", table_header_with(configured.catobar_label()));
    let mut changes = Changes::default();
    let mut vstol_changes = Changes::default();
    let mut vstol_rows = Vec::new();
    for path in files {
        match analyze(&path, opts.episodes, &configured) {
            Ok(Some(Analysis::Vstol(row))) => {
                vstol_changes.count(row.configured);
                vstol_rows.push(row.line);
            }
            Ok(Some(Analysis::Catobar(row))) => {
                println!("{}", row.line);
                changes.count(row.configured);
            }
            Ok(None) => eprintln!("{}: skipped (unsupported aircraft/carrier)", path.display()),
            Err(error) => eprintln!("{}: skipped ({error})", path.display()),
        }
    }
    if let Some(label) = configured.catobar_label() {
        println!("\n{}", change_summary(label, &changes));
    }
    // V/STOL reports in their own table, after the CATOBAR one, which they leave unchanged.
    if !vstol_rows.is_empty() {
        println!("\n{}", vstol_table_header(configured.vstol_label()));
        for line in vstol_rows {
            println!("{line}");
        }
        if let Some(label) = configured.vstol_label() {
            println!("\n{}", change_summary(label, &vstol_changes));
        }
    }
    Ok(())
}

/// Header of the V/STOL table: the recorded grade (up to `project-derived-v7`, the mean of the
/// three gates plus the spot bonus; from v8, the grading by episodes itself) against the
/// grading by episodes of `crate::vstol_grading` replayed on the report.
fn vstol_table_header(configured: Option<&str>) -> String {
    let (title, rule) =
        configured.map_or((String::new(), ""), |label| (format!(" {label} |"), "---|"));
    format!(
        "| report | outcome | DCS LSO | recorded | {} | cause | groove entry | approach axis | groove end | phases graded | deciding |{title}\n|---|---|---|---|---|---|---|---|---|---|---|{rule}",
        crate::vstol_grading::VSTOL_GRADING_POLICY
    )
}

/// Closing lines of a run with a non-default configuration: how many reports it re-grades
/// differently from the compiled defaults, one line per kind of change.
fn change_summary(label: &str, changes: &Changes) -> String {
    let changed: usize = changes.changed.values().sum();
    let graded = changes.graded;
    let mut summary = format!(
        "{label}: {changed} of {graded} reports change grade against the compiled defaults."
    );
    for ((default_grade, configured_grade), count) in &changes.changed {
        summary.push_str(&format!(
            "\n- `{default_grade}` -> `{configured_grade}`: {count}"
        ));
    }
    summary
}

#[cfg(test)]
pub(crate) fn table_header() -> String {
    table_header_with(None)
}

fn table_header_with(configured: Option<&str>) -> String {
    let mut header = String::from("| report | type | outcome | DCS LSO | recorded |");
    let mut rule = String::from("|---|---|---|---|---|");
    for (label, _) in STEPS {
        header.push_str(&format!(" {label} |"));
        rule.push_str("---|");
    }
    // The DCS LSO's deviations against the CONVENTION episodes, axis by axis and zone by zone
    // (`crate::lso_notation::compare`).
    header.push_str(" DCS vs LSO (CONVENTION) |");
    rule.push_str("---|");
    if let Some(label) = configured {
        header.push_str(&format!(" {label} |"));
        rule.push_str("---|");
    }
    format!("{header}\n{rule}")
}

/// Indented listing of a policy step's reason and every episode it produced, for `--episodes`
/// and the live-fixture table test.
pub(crate) fn episode_listing(
    policy: &CatobarGradingPolicy,
    assessment: &CatobarAssessment,
) -> String {
    let step = STEPS
        .iter()
        .find(|(_, candidate)| candidate == policy)
        .map_or("?", |(label, _)| label);
    labelled_episode_listing(step, assessment)
}

fn labelled_episode_listing(step: &str, assessment: &CatobarAssessment) -> String {
    let mut lines = format!("\n    {step}: {}", assessment.reason);
    for episode in &assessment.episodes {
        lines.push_str(&format!(
            "\n      {:?} {} max={:?} corr={:?} ({}) eff={:.1} dur={:.2}s peak={:.2}@{:.2} affects={}{}",
            episode.axis,
            episode.most_severe_zone.label(),
            episode.maximum_severity,
            episode.correction,
            episode.correction_reason,
            episode.effective_severity,
            episode.duration_s,
            episode.peak_value,
            episode.peak_at_dcs,
            episode.affects_grade,
            episode
                .diagnostic
                .map_or(String::new(), |diagnostic| format!(" [{diagnostic}]")),
        ));
    }
    lines
}

/// One Markdown cell per policy step: the grade, then the axis, zone and effective severity of
/// the episode that decided it (blank when no scoring episode remains).
pub(crate) fn policy_cells(
    mut grade_under: impl FnMut(&CatobarGradingPolicy) -> CatobarAssessment,
) -> String {
    let mut cells = String::new();
    for (_, policy) in STEPS {
        cells.push_str(&policy_cell(&grade_under(&policy)));
    }
    cells
}

fn policy_cell(assessment: &CatobarAssessment) -> String {
    {
        let worst = assessment
            .episodes
            .iter()
            .filter(|episode| episode.affects_grade)
            .max_by(|left, right| {
                left.effective_severity
                    .total_cmp(&right.effective_severity)
                    .then_with(|| left.maximum_severity.cmp(&right.maximum_severity))
            });
        let detail = worst.map_or(String::new(), |episode| {
            format!(
                " ({} {} {:.1})",
                episode.axis.short_label(),
                episode.most_severe_zone.label().to_lowercase(),
                episode.effective_severity
            )
        });
        format!(" `{}`{detail} |", assessment.grade.label())
    }
}

/// What one report gave: a CATOBAR row, or a V/STOL row of the second table.
enum Analysis {
    Catobar(Row),
    Vstol(Row),
}

/// One table row, plus the grades under the compiled defaults and under the active
/// configuration when that configuration has its own column.
struct Row {
    line: String,
    configured: Option<(String, String)>,
}

fn analyze(
    path: &Path,
    list_episodes: bool,
    configured: &Configured,
) -> Result<Option<Analysis>, crate::error::Error> {
    let bytes = std::fs::read(path).map_err(|source| crate::error::Error::file_at(path, source))?;
    let mut input: ReportInput = serde_json::from_slice(&bytes)
        .map_err(|source| crate::error::Error::json_at(path, source))?;
    let Some(plane) = AirplaneInfo::by_type(&input.aircraft_type) else {
        return Ok(None);
    };
    let Some(carrier) = CarrierInfo::by_type(&input.carrier_type) else {
        return Ok(None);
    };
    if carrier.is_vstol() {
        return Ok(Some(Analysis::Vstol(vstol_row(
            path,
            input,
            plane,
            carrier,
            list_episodes,
            configured,
        ))));
    }
    let ideal_base_alt = match carrier.recovery {
        CarrierRecovery::Arrested => 0.0,
        CarrierRecovery::Vstol {
            target_altitude_ft, ..
        } => target_altitude_ft / 3.28084,
    };
    // Recorded evidence first (exact live gates/trajectory/groove entry); geometry replay from
    // `datums` only for a report that carries no continuous trajectory at all.
    let (gates, trajectory, entry_time, groove_time_secs, evidence_source) = match (
        input.gate_deviations.take(),
        input.trajectory_deviations.is_empty(),
    ) {
        (Some(gates), false) => (
            gates.into_gates(),
            std::mem::take(&mut input.trajectory_deviations)
                .into_iter()
                .map(TrajectoryInput::into_trajectory_deviation)
                .collect::<Vec<_>>(),
            input.groove_entry.as_ref().map(|entry| entry.timestamp_dcs),
            input.groove_time_secs,
            "recorded",
        ),
        _ => {
            let samples = input.datums.iter().map(|datum| ReplaySample {
                time: datum.time,
                x: datum.x,
                y: datum.y,
                alt: datum.alt,
                valid: datum.telemetry_valid,
                skew_ms: datum.skew_ms,
                roll_deg: datum.roll_deg,
            });
            let (gates, trajectory, entry) = replay_gate_trajectory_and_groove(
                samples,
                ideal_base_alt,
                plane.glide_slope,
                carrier.is_vstol(),
            );
            let entry_time = entry.as_ref().map(|evidence| evidence.timestamp_dcs);
            let groove_time_secs = input
                .touchdown_time_dcs
                .zip(entry_time)
                .and_then(|(touchdown, entry)| (touchdown > entry).then_some(touchdown - entry));
            (gates, trajectory, entry_time, groove_time_secs, "replayed")
        }
    };
    // Only `time`, `x` and `aoa` feed the AoA classifier; the rest is filler.
    let datums = input
        .datums
        .iter()
        .map(|datum| Datum {
            time: datum.time,
            corrected_time_dcs: datum.time,
            x: datum.x,
            y: datum.y,
            aoa: datum.aoa,
            alt: datum.alt,
            roll_deg: datum.roll_deg,
            carrier_time: datum.time,
            plane_time: datum.time,
            carrier_received_unix_ms: 0,
            plane_received_unix_ms: 0,
            sample_gap_ms: 0.0,
            capture_gap_ms: 0.0,
            delivery_age_ms: 0.0,
            skew_ms: datum.skew_ms,
            alignment: Default::default(),
            telemetry_valid: datum.telemetry_valid,
            raw_carrier_position: [0.0; 3],
            corrected_carrier_position: [0.0; 3],
            filtered_carrier_position: [0.0; 3],
        })
        .collect::<Vec<_>>();
    let grading = parse_grading(&input.grading);
    let mut episode_lines = String::new();
    let mut convention: Option<CatobarAssessment> = None;
    let grade_under = |policy: &CatobarGradingPolicy| {
        let mut assessment = compute_catobar_assessment_with_policy(
            CatobarEvidence {
                grading: &grading,
                gates: &gates,
                trajectory: &trajectory,
                datums: &datums,
                plane_info: plane,
                aoa_reliable: input.wind_reference_established,
                groove_time_secs,
                groove_entry_time: entry_time,
            },
            policy,
        );
        // Same post-step as `Track::finish`: a DCS mark naming the waveoff initiator turns the
        // neutral `WO?` into `WO` or `OWO`, so the columns compare with the recorded grade.
        assessment.grade = crate::grading::apply_dcs_waveoff_initiator(
            assessment.grade,
            input.dcs_grading.as_deref(),
        );
        assessment
    };
    let cells = policy_cells(|policy| {
        let assessment = grade_under(policy);
        if list_episodes {
            episode_lines.push_str(&episode_listing(policy, &assessment));
        }
        if *policy == CatobarGradingPolicy::default() {
            convention = Some(assessment.clone());
        }
        assessment
    });
    let configured = configured.catobar.as_ref().map(|policy| {
        let assessment = grade_under(policy);
        if list_episodes {
            episode_lines.push_str(&labelled_episode_listing(&configured.label, &assessment));
        }
        assessment
    });
    // DCS's own deviations against the production grader's episodes, per axis and zone.
    let comparison = match (input.dcs_grading.as_deref(), convention.as_ref()) {
        (Some(comment), Some(assessment)) => {
            crate::lso_notation::compare(&crate::lso_notation::parse(comment), &assessment.episodes)
                .summary()
        }
        (None, _) => "no DCS comment".to_string(),
        (Some(_), None) => String::new(),
    };
    let report = report_name(path, &input);
    let dcs = input
        .dcs_grading
        .as_deref()
        .and_then(|comment| crate::lso_notation::parse(comment).grade)
        .unwrap_or("none")
        .to_string();
    let configured_cell = configured.as_ref().map_or(String::new(), policy_cell);
    let line = format!(
        "| {report} | {} | {} | {dcs} | `{}` ({evidence_source}) |{cells} {comparison} |{configured_cell}{episode_lines}",
        input.aircraft_type,
        input.outcome,
        normalized_recorded_grade(&input.pass_grade),
    );
    Ok(Some(Analysis::Catobar(Row {
        line,
        configured: configured.zip(convention).map(|(configured, convention)| {
            (
                convention.grade.label().to_string(),
                configured.grade.label().to_string(),
            )
        }),
    })))
}

fn report_name(path: &Path, input: &ReportInput) -> String {
    if input.recording_started_at.is_empty() {
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("unknown")
            .to_string()
    } else {
        input.recording_started_at.clone()
    }
}

fn points_label(points: Option<f64>) -> String {
    points.map_or("no points".to_string(), |points| format!("{points:.2}"))
}

/// One row of the V/STOL table: the grading by episodes recomputed from the report's `datums`
/// and `vstol_phases`, exactly as `Track::finish` computes it live.
fn vstol_row(
    path: &Path,
    input: ReportInput,
    plane: &'static AirplaneInfo,
    carrier: &'static CarrierInfo,
    list_episodes: bool,
    configured: &Configured,
) -> Row {
    let report = report_name(path, &input);
    let grading = parse_grading(&input.grading);
    let blocking_cause = input.telemetry_quality.as_ref().and_then(|quality| {
        quality
            .unavailability_causes
            .iter()
            .find_map(|cause| match cause.as_str() {
                "telemetry_gap" => Some("telemetry_gap"),
                "invalid_telemetry" => Some("invalid_telemetry"),
                "buffer_limit" => Some("buffer_limit"),
                _ => None,
            })
    });
    let grade_under = |policy: VstolGradingPolicy| {
        crate::vstol_grading::VstolReference::for_pass(carrier, plane).map(|reference| {
            crate::vstol_grading::assess(crate::vstol_grading::VstolGradingInput {
                grading: &grading,
                dcs_grading: input.dcs_grading.as_deref(),
                samples: input
                    .datums
                    .iter()
                    .map(|datum| ReplaySample {
                        time: datum.time,
                        x: datum.x,
                        y: datum.y,
                        alt: datum.alt,
                        valid: datum.telemetry_valid,
                        skew_ms: datum.skew_ms,
                        roll_deg: datum.roll_deg,
                    })
                    .collect(),
                reference,
                phases: input.vstol_phases.clone(),
                spot_distance_m: input.spot_distance_m,
                blocking_cause,
                policy,
            })
        })
    };
    let assessment = grade_under(VstolGradingPolicy::COMPILED);
    let configured_assessment = configured.vstol.and_then(grade_under);
    let dcs = input
        .dcs_grading
        .as_deref()
        .and_then(|comment| crate::lso_notation::parse(comment).grade)
        .unwrap_or("none");
    let recorded = format!(
        "`{}` {}",
        normalized_recorded_grade(&input.pass_grade),
        points_label(input.grade_points)
    );
    let Some(assessment) = assessment else {
        return Row {
            line: format!(
                "| {report} | {} | {dcs} | {recorded} | not a V/STOL carrier | | | | | | |",
                input.outcome
            ),
            configured: None,
        };
    };
    let entry = assessment
        .groove
        .entry
        .as_ref()
        .map_or("none".to_string(), |entry| {
            format!("{} @ {:.0} m", entry.trigger, entry.distance_m)
        });
    let axis = assessment
        .approach_axis
        .as_ref()
        .map_or("none".to_string(), |choice| {
            let angle = |angle: Option<f64>| {
                angle.map_or("?".to_string(), |angle| format!("{:.1}°", angle.abs()))
            };
            format!(
                "{} (worst from port {}, tramline {})",
                match choice.axis {
                    crate::vstol_grading::ApproachAxis::PortOffset => "port",
                    crate::vstol_grading::ApproachAxis::Tramline => "tramline",
                },
                angle(choice.worst_lineup_from_port_axis_deg),
                angle(choice.worst_lineup_from_tramline_deg),
            )
        });
    let mut line = format!(
        "| {report} | {} | {dcs} | {recorded} | `{}` {} | {} | {entry} | {axis} | {} ({} samples) | {} | {} |",
        input.outcome,
        assessment.grade,
        points_label(assessment.points),
        assessment.cause,
        assessment.groove.end_basis,
        assessment.groove.sample_count,
        if assessment.graded_phases.is_empty() {
            "none".to_string()
        } else {
            assessment.graded_phases.join(", ")
        },
        assessment.reason,
    );
    if let Some(configured) = &configured_assessment {
        line.push_str(&format!(
            " `{}` {}, {} |",
            configured.grade,
            points_label(configured.points),
            configured.reason
        ));
    }
    if list_episodes {
        line.push_str(&vstol_episode_listing(&assessment));
        if let Some(assessment) = &configured_assessment {
            line.push_str(&format!("\n    {}:", configured.label));
            line.push_str(&vstol_episode_listing(assessment));
        }
    }
    Row {
        line,
        configured: configured_assessment
            .map(|configured| (assessment.grade.to_string(), configured.grade.to_string())),
    }
}

fn vstol_episode_listing(assessment: &VstolAssessment) -> String {
    let mut lines = String::new();
    for episode in &assessment.episodes {
        lines.push_str(&format!(
            "\n      {:?} {} max={:?} corr={:?} ({}) eff={:.2} dur={:.2}s peak={:.2}@{:.2}",
            episode.axis,
            episode.most_severe_zone.label(),
            episode.maximum_severity,
            episode.correction,
            episode.correction_reason,
            episode.effective_severity,
            episode.duration_s,
            episode.peak_value,
            episode.peak_at_dcs,
        ));
    }
    for reading in &assessment.touchdown_readings {
        lines.push_str(&format!(
            "\n      {} {:.2} {} size={:?}",
            reading.measure, reading.value, reading.unit, reading.size
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_configuration_equal_to_the_compiled_defaults_adds_no_column() {
        let compiled = Configured::of(&crate::config::EffectiveConfig::compiled());
        assert_eq!(compiled.catobar_label(), None);
        assert_eq!(compiled.vstol_label(), None);
        assert_eq!(table_header_with(None), table_header());
    }

    #[test]
    fn a_configuration_that_grades_differently_gets_its_own_labelled_column() {
        let config = crate::config::EffectiveConfig::from_toml_str(
            "profile = \"strict\"\n[grading.catobar.corrections]\nbenefit_of_doubt_at_touchdown = false\n",
        )
        .unwrap();
        let configured = Configured::of(&config);
        let label = format!("config strict ({})", config.short_sha256());
        assert_eq!(configured.catobar_label(), Some(label.as_str()));
        assert_eq!(configured.vstol_label(), None);
        assert!(
            !configured
                .catobar
                .unwrap()
                .touchdown_ends_correction_assessment
        );
        let harrier = crate::config::EffectiveConfig::from_toml_str(
            "[grading.vstol.spot_distance]\ngross_m = 8\n",
        )
        .unwrap();
        let harrier = Configured::of(&harrier);
        assert_eq!(harrier.catobar_label(), None);
        assert_eq!(harrier.vstol.unwrap().spot_distance_m.gross, 8.0);
        for header in [
            table_header_with(Some(&label)),
            vstol_table_header(Some(&label)),
        ] {
            let (titles, rule) = header.split_once('\n').unwrap();
            assert!(titles.ends_with(&format!(" {label} |")));
            assert_eq!(titles.matches('|').count(), rule.matches('|').count());
        }
    }

    #[test]
    fn the_change_summary_counts_each_kind_of_grade_change() {
        let mut changes = Changes::default();
        for index in 0..110 {
            let configured = if index < 23 { "--" } else { "(OK)" };
            changes.count(Some(("(OK)".to_string(), configured.to_string())));
        }
        changes.count(None);
        assert_eq!(
            change_summary("config strict (abc)", &changes),
            "config strict (abc): 23 of 110 reports change grade against the compiled defaults.\n- `(OK)` -> `--`: 23"
        );
    }
}
