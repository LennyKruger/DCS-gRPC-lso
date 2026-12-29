//! Runtime tuning configuration (`lso.toml`).
//!
//! The file is optional. Without it LSO grades with the values compiled into the binary, and a
//! file only has to name the settings it changes: every absent key keeps its compiled value.
//! An unknown key, a value of the wrong type or an unsupported `schema_version` stops LSO at
//! startup instead of being ignored, so a typo can never silently leave a setting unchanged.
//!
//! The configuration is read once, before anything is recorded, and never reloaded. Each
//! `Track` keeps the configuration it started with and every report carries it, with a SHA-256
//! of the effective settings, so two passes graded under different settings can always be told
//! apart.

use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::Error;
use crate::grading::{CatobarGradingPolicy, DeviationSizes};
use crate::vstol_grading::VstolGradingPolicy;

/// File looked up beside the executable when `--config` is not given.
pub const CONFIG_FILE_NAME: &str = "lso.toml";
/// The only `schema_version` this build reads.
pub const CONFIG_SCHEMA_VERSION: u32 = 1;
/// `profile` of the values compiled into the binary.
pub const COMPILED_PROFILE: &str = "default";
/// `profile` of a file that does not name itself.
pub const UNNAMED_PROFILE: &str = "unnamed";
const MAX_PROFILE_CHARS: usize = 64;
/// Accepted range of a deviation size. Below the minimum, measurement noise would be graded.
const MIN_SIZE_DEG: f64 = 0.1;
const MAX_SIZE_DEG: f64 = 20.0;
/// The indexer of every supported type already reads fully fast or slow (moderate) 0.5 degrees
/// outside its on-speed band, so a gross tier cannot start closer.
const AOA_GROSS_RANGE_DEG: RangeInclusive<f64> = 0.5..=MAX_SIZE_DEG;
const AOA_DURATION_RANGE_S: RangeInclusive<f64> = 0.0..=10.0;
const SWING_RANGE_DEG: RangeInclusive<f64> = 0.1..=5.0;
/// The Cut limits stay between what an ordinary pass never reaches and what no pass should be
/// forgiven: a normal approach descends at 3 to 4 m/s and rolls out under 10 degrees of bank.
const CUT_LOW_RANGE_DEG: RangeInclusive<f64> = 1.5..=4.0;
const CUT_SINK_RANGE_MPS: RangeInclusive<f64> = 6.0..=12.0;
const CUT_BANK_RANGE_DEG: RangeInclusive<f64> = 15.0..=45.0;
/// A perfect pass stays a strict one.
const PERFECT_RANGE_DEG: RangeInclusive<f64> = 0.1..=1.0;
const PERFECT_GROOVE_RANGE_S: RangeInclusive<f64> = 5.0..=40.0;
/// Longer than any groove: past it a deadline never matters.
const MAX_DEADLINE_S: f64 = 60.0;
/// Same bounds for the V/STOL sizes in metres and in metres per second. DCS moves an aircraft
/// standing on the deck by a few centimetres, and nobody holds a hover to the decimetre.
const SIZE_RANGE_M: RangeInclusive<f64> = 0.5..=50.0;
const SIZE_RANGE_MPS: RangeInclusive<f64> = 0.1..=20.0;
const SWING_RANGE_M: RangeInclusive<f64> = 0.3..=10.0;
/// A hard landing can be moved, not switched off.
const HARD_LANDING_RANGE_MPS: RangeInclusive<f64> = 4.0..=10.0;

/// Every tunable value, always complete: a file's absent keys are filled from `Default`, which
/// is the behaviour compiled into the binary (`CatobarGradingPolicy::default()` for the grading
/// part; a test keeps the two in step).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub grading: GradingSettings,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GradingSettings {
    pub catobar: CatobarSettings,
    pub vstol: VstolSettings,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CatobarSettings {
    pub corrections: CorrectionSettings,
    pub aoa: AoaSettings,
    pub glideslope: GlideslopeSettings,
    pub lineup: LineupSettings,
    pub cut: CutSettings,
    pub perfect: PerfectSettings,
}

/// Limits of a dangerous approach (`C`), checked inside 1/4 NM. Bounded on both sides: a file can
/// move them, not switch them off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CutSettings {
    /// Degrees below the glideslope, written as a positive number.
    pub glideslope_low_deg: f64,
    pub sink_rate_mps: f64,
    pub bank_deg: f64,
}

impl Default for CutSettings {
    fn default() -> Self {
        let compiled = crate::grading::CutLimits::COMPILED;
        Self {
            glideslope_low_deg: compiled.glideslope_low_deg,
            sink_rate_mps: compiled.sink_rate_mps,
            bank_deg: compiled.bank_deg,
        }
    }
}

/// Tolerances of a perfect pass (`_OK_`). The groove time does not apply to a Case III
/// straight-in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PerfectSettings {
    pub glideslope_high_deg: f64,
    pub glideslope_low_deg: f64,
    pub lineup_deg: f64,
    pub groove_time_min_s: f64,
    pub groove_time_max_s: f64,
}

impl Default for PerfectSettings {
    fn default() -> Self {
        let compiled = crate::grading::PerfectLimits::COMPILED;
        Self {
            glideslope_high_deg: compiled.glideslope_high_deg,
            glideslope_low_deg: compiled.glideslope_low_deg,
            lineup_deg: compiled.lineup_deg,
            groove_time_min_s: compiled.groove_time_min_s,
            groove_time_max_s: compiled.groove_time_max_s,
        }
    }
}

/// From how many degrees off the glideslope, high or low, a deviation is small, moderate, gross.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GlideslopeSettings {
    pub small_deg: f64,
    pub moderate_deg: f64,
    pub gross_deg: f64,
}

impl Default for GlideslopeSettings {
    fn default() -> Self {
        let sizes = crate::grading::DeviationSizes::GLIDESLOPE;
        Self {
            small_deg: sizes.small,
            moderate_deg: sizes.moderate,
            gross_deg: sizes.gross,
        }
    }
}

/// From how many degrees off the centerline, left or right, a deviation is small, moderate, gross.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LineupSettings {
    pub small_deg: f64,
    pub moderate_deg: f64,
    pub gross_deg: f64,
}

impl Default for LineupSettings {
    fn default() -> Self {
        let sizes = crate::grading::DeviationSizes::LINEUP;
        Self {
            small_deg: sizes.small,
            moderate_deg: sizes.moderate,
            gross_deg: sizes.gross,
        }
    }
}

/// Tolerances of the AV-8B on the Tarawa (`crate::vstol_grading`). Over the stern, the level
/// flight over the deck and the hover over the spot take those of the cross and of the hover.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VstolSettings {
    pub glideslope: VstolGlideslopeSettings,
    pub lineup: VstolLineupSettings,
    pub hover_height: HoverHeightSettings,
    pub hover_fore_aft: HoverForeAftSettings,
    pub hover_lateral: HoverLateralSettings,
    pub cross_height: CrossHeightSettings,
    pub cross_fore_aft: CrossForeAftSettings,
    pub descent_drift: DescentDriftSettings,
    pub touchdown_sink_rate: TouchdownSinkRateSettings,
    pub touchdown_drift: TouchdownDriftSettings,
    pub spot_distance: SpotDistanceSettings,
    pub corrections: VstolCorrectionSettings,
    pub cut: VstolCutSettings,
}

/// One table of three sizes with its own compiled values, so that a key left out of a table keeps
/// the one of that table.
macro_rules! size_settings {
    ($($(#[$doc:meta])* $name:ident { $small:ident, $moderate:ident, $gross:ident } = $compiled:expr;)*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct $name {
            pub $small: f64,
            pub $moderate: f64,
            pub $gross: f64,
        }

        impl $name {
            pub fn sizes(&self) -> DeviationSizes {
                DeviationSizes {
                    small: self.$small,
                    moderate: self.$moderate,
                    gross: self.$gross,
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                let compiled: DeviationSizes = $compiled;
                Self {
                    $small: compiled.small,
                    $moderate: compiled.moderate,
                    $gross: compiled.gross,
                }
            }
        }
    )*};
}

size_settings! {
    /// Groove, from the slope of the approach flown.
    VstolGlideslopeSettings { small_deg, moderate_deg, gross_deg } =
        VstolGradingPolicy::COMPILED.groove.glideslope_sizes;
    /// Groove, from the axis of the approach flown.
    VstolLineupSettings { small_deg, moderate_deg, gross_deg } =
        VstolGradingPolicy::COMPILED.groove.lineup_sizes;
    /// Hover, from 120 ft above the water (over the stern, eye 50 ft above the deck).
    HoverHeightSettings { small_m, moderate_m, gross_m } =
        VstolGradingPolicy::COMPILED.hover_height_m;
    /// Hover, ahead of or behind abeam the spot.
    HoverForeAftSettings { small_m, moderate_m, gross_m } =
        VstolGradingPolicy::COMPILED.hover_fore_aft_m;
    /// Hover, from the approach axis (over the stern, from the tramline and from the spot).
    HoverLateralSettings { small_m, moderate_m, gross_m } =
        VstolGradingPolicy::COMPILED.hover_lateral_m;
    /// Cross, from 50 ft above the deck (over the stern, level flight, eye 50 ft above it).
    CrossHeightSettings { small_m, moderate_m, gross_m } =
        VstolGradingPolicy::COMPILED.cross_height_m;
    /// Cross, ahead of or behind the spot.
    CrossForeAftSettings { small_m, moderate_m, gross_m } =
        VstolGradingPolicy::COMPILED.cross_fore_aft_m;
    /// Vertical descent, from the point of touchdown.
    DescentDriftSettings { small_m, moderate_m, gross_m } =
        VstolGradingPolicy::COMPILED.descent_drift_m;
    /// Rate of descent at the contact.
    TouchdownSinkRateSettings { small_mps, moderate_mps, gross_mps } =
        VstolGradingPolicy::COMPILED.contact_sink_rate_mps;
    /// Drift over the deck at the contact, after a vertical descent.
    TouchdownDriftSettings { small_mps, moderate_mps, gross_mps } =
        VstolGradingPolicy::COMPILED.contact_drift_mps;
    /// Landing, from the spot.
    SpotDistanceSettings { small_m, moderate_m, gross_m } =
        VstolGradingPolicy::COMPILED.spot_distance_m;
}

/// How a deviation of the hover, the cross or the descent is judged corrected. The groove keeps
/// the compiled deadlines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VstolCorrectionSettings {
    /// `corrections.deadlines` for the hover and the cross.
    pub hold_deadline_s: f64,
    pub descent_deadline_s: f64,
    /// `corrections.oscillation_swing_deg`, in metres.
    pub oscillation_swing_m: f64,
}

impl Default for VstolCorrectionSettings {
    fn default() -> Self {
        let compiled = VstolGradingPolicy::COMPILED;
        Self {
            hold_deadline_s: compiled.hold.correction_deadlines.start,
            descent_deadline_s: compiled.descent.correction_deadlines.in_close,
            oscillation_swing_m: compiled.hold.oscillation_min_swing_deg,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VstolCutSettings {
    /// A landing this hard is a `C`.
    pub touchdown_sink_rate_mps: f64,
}

impl Default for VstolCutSettings {
    fn default() -> Self {
        Self {
            touchdown_sink_rate_mps: VstolGradingPolicy::COMPILED.hard_landing_cut_mps,
        }
    }
}

impl VstolSettings {
    fn validate(&self) -> Result<(), String> {
        let deg = MIN_SIZE_DEG..=MAX_SIZE_DEG;
        for (table, unit, sizes, range) in [
            ("glideslope", "deg", self.glideslope.sizes(), &deg),
            ("lineup", "deg", self.lineup.sizes(), &deg),
            (
                "hover_height",
                "m",
                self.hover_height.sizes(),
                &SIZE_RANGE_M,
            ),
            (
                "hover_fore_aft",
                "m",
                self.hover_fore_aft.sizes(),
                &SIZE_RANGE_M,
            ),
            (
                "hover_lateral",
                "m",
                self.hover_lateral.sizes(),
                &SIZE_RANGE_M,
            ),
            (
                "cross_height",
                "m",
                self.cross_height.sizes(),
                &SIZE_RANGE_M,
            ),
            (
                "cross_fore_aft",
                "m",
                self.cross_fore_aft.sizes(),
                &SIZE_RANGE_M,
            ),
            (
                "descent_drift",
                "m",
                self.descent_drift.sizes(),
                &SIZE_RANGE_M,
            ),
            (
                "touchdown_sink_rate",
                "mps",
                self.touchdown_sink_rate.sizes(),
                &SIZE_RANGE_MPS,
            ),
            (
                "touchdown_drift",
                "mps",
                self.touchdown_drift.sizes(),
                &SIZE_RANGE_MPS,
            ),
            (
                "spot_distance",
                "m",
                self.spot_distance.sizes(),
                &SIZE_RANGE_M,
            ),
        ] {
            validate_sizes(&format!("grading.vstol.{table}"), unit, &sizes, range)?;
        }
        let deadline = 0.0..=MAX_DEADLINE_S;
        validate_ranges(
            "grading.vstol",
            &[
                (
                    "corrections.hold_deadline_s",
                    self.corrections.hold_deadline_s,
                    &deadline,
                ),
                (
                    "corrections.descent_deadline_s",
                    self.corrections.descent_deadline_s,
                    &deadline,
                ),
                (
                    "corrections.oscillation_swing_m",
                    self.corrections.oscillation_swing_m,
                    &SWING_RANGE_M,
                ),
                (
                    "cut.touchdown_sink_rate_mps",
                    self.cut.touchdown_sink_rate_mps,
                    &HARD_LANDING_RANGE_MPS,
                ),
            ],
        )
    }
}

/// Refuse a table of sizes out of range, out of order or not finite.
fn validate_sizes(
    table: &str,
    unit: &str,
    sizes: &DeviationSizes,
    range: &RangeInclusive<f64>,
) -> Result<(), String> {
    let DeviationSizes {
        small,
        moderate,
        gross,
    } = *sizes;
    let (min, max) = (range.start(), range.end());
    // Written so that a NaN fails it.
    if small >= *min && small < moderate && moderate < gross && gross <= *max {
        return Ok(());
    }
    Err(format!(
        "{table}: need {min} <= small_{unit} < moderate_{unit} < gross_{unit} <= {max}, got \
         {small}, {moderate}, {gross} (a key left out keeps its compiled value)"
    ))
}

/// Refuse a value out of its own range. A NaN is in no range.
fn validate_ranges(
    prefix: &str,
    values: &[(&str, f64, &RangeInclusive<f64>)],
) -> Result<(), String> {
    match values
        .iter()
        .find(|(_, value, range)| !range.contains(value))
    {
        None => Ok(()),
        Some((key, value, range)) => Err(format!(
            "{prefix}.{key} must be between {} and {}, got {value}",
            range.start(),
            range.end()
        )),
    }
}

impl CatobarSettings {
    /// Refuse numbers that parse but cannot grade: not finite, out of range or out of order.
    fn validate(&self) -> Result<(), String> {
        let policy = CatobarGradingPolicy::from_settings(self);
        for (table, sizes) in [
            ("glideslope", &policy.glideslope_sizes),
            ("lineup", &policy.lineup_sizes),
        ] {
            validate_sizes(
                &format!("grading.catobar.{table}"),
                "deg",
                sizes,
                &(MIN_SIZE_DEG..=MAX_SIZE_DEG),
            )?;
        }
        let DeadlineSettings {
            start_s,
            middle_s,
            in_close_s,
            ramp_s,
        } = self.corrections.deadlines;
        // Written so that a NaN fails it.
        if !(start_s <= MAX_DEADLINE_S
            && start_s >= middle_s
            && middle_s >= in_close_s
            && in_close_s >= ramp_s
            && ramp_s >= 0.0)
        {
            return Err(format!(
                "grading.catobar.corrections.deadlines: need {MAX_DEADLINE_S} >= start_s >= \
                 middle_s >= in_close_s >= ramp_s >= 0, got {start_s}, {middle_s}, {in_close_s}, \
                 {ramp_s} (a key left out keeps its compiled value)"
            ));
        }
        let CatobarSettings {
            aoa,
            corrections,
            cut,
            perfect,
            ..
        } = self;
        validate_ranges(
            "grading.catobar",
            &[
                ("aoa.gross_deg", aoa.gross_deg, &AOA_GROSS_RANGE_DEG),
                (
                    "aoa.min_duration_s",
                    aoa.min_duration_s,
                    &AOA_DURATION_RANGE_S,
                ),
                (
                    "aoa.gross_min_duration_s",
                    aoa.gross_min_duration_s,
                    &AOA_DURATION_RANGE_S,
                ),
                (
                    "aoa.oscillation_swing_deg",
                    aoa.oscillation_swing_deg,
                    &SWING_RANGE_DEG,
                ),
                (
                    "corrections.oscillation_swing_deg",
                    corrections.oscillation_swing_deg,
                    &SWING_RANGE_DEG,
                ),
                (
                    "cut.glideslope_low_deg",
                    cut.glideslope_low_deg,
                    &CUT_LOW_RANGE_DEG,
                ),
                ("cut.sink_rate_mps", cut.sink_rate_mps, &CUT_SINK_RANGE_MPS),
                ("cut.bank_deg", cut.bank_deg, &CUT_BANK_RANGE_DEG),
                (
                    "perfect.glideslope_high_deg",
                    perfect.glideslope_high_deg,
                    &PERFECT_RANGE_DEG,
                ),
                (
                    "perfect.glideslope_low_deg",
                    perfect.glideslope_low_deg,
                    &PERFECT_RANGE_DEG,
                ),
                ("perfect.lineup_deg", perfect.lineup_deg, &PERFECT_RANGE_DEG),
                (
                    "perfect.groove_time_min_s",
                    perfect.groove_time_min_s,
                    &PERFECT_GROOVE_RANGE_S,
                ),
                (
                    "perfect.groove_time_max_s",
                    perfect.groove_time_max_s,
                    &PERFECT_GROOVE_RANGE_S,
                ),
            ],
        )?;
        let (min, max) = (
            self.perfect.groove_time_min_s,
            self.perfect.groove_time_max_s,
        );
        if min >= max {
            return Err(format!(
                "grading.catobar.perfect: groove_time_min_s must be below groove_time_max_s, got \
                 {min} and {max} (a key left out keeps its compiled value)"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AoaSettings {
    /// From how many degrees outside the aircraft's own on-speed band a too-fast or too-slow
    /// reading is gross. Small and moderate come from the cockpit indexer of each type.
    pub gross_deg: f64,
    /// `true`: angle of attack alone never takes a pass below `(OK)`. `false` (compiled): a gross
    /// or uncorrected AoA deviation can give `--`, like glideslope and lineup.
    pub cap_at_ok_parentheses: bool,
    /// A shorter too-fast or too-slow spell is reported but never graded.
    pub min_duration_s: f64,
    /// A gross spell shorter than this counts as moderate.
    pub gross_min_duration_s: f64,
    /// `corrections.oscillation_swing_deg` for AoA, whose measurement is noisier.
    pub oscillation_swing_deg: f64,
}

impl Default for AoaSettings {
    fn default() -> Self {
        Self {
            gross_deg: CatobarGradingPolicy::CONVENTION.aoa_large_error_deg,
            cap_at_ok_parentheses: false,
            min_duration_s: CatobarGradingPolicy::CONVENTION.aoa_min_episode_duration_s,
            gross_min_duration_s: CatobarGradingPolicy::CONVENTION.aoa_large_min_duration_s,
            oscillation_swing_deg: CatobarGradingPolicy::CONVENTION.aoa_oscillation_min_swing_deg,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CorrectionSettings {
    /// A deviation still open when the graded series ends (touchdown) could not be corrected.
    /// `true` gives the pilot the benefit of the doubt: the correction counts as average.
    /// `false` counts it as poor, which turns a moderate deviation from `(OK)` into `--`.
    pub benefit_of_doubt_at_touchdown: bool,
    /// Back-and-forth swings of height or lineup smaller than this are not an oscillation. Two
    /// reversals past it make a poor correction.
    pub oscillation_swing_deg: f64,
    pub deadlines: DeadlineSettings,
}

/// Longest time from the worst point of a deviation to its first durable improvement for the
/// correction to be good, by where that worst point was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DeadlineSettings {
    pub start_s: f64,
    pub middle_s: f64,
    pub in_close_s: f64,
    pub ramp_s: f64,
}

impl Default for DeadlineSettings {
    fn default() -> Self {
        let compiled = crate::grading::CorrectionDeadlines::COMPILED;
        Self {
            start_s: compiled.start,
            middle_s: compiled.middle,
            in_close_s: compiled.in_close,
            ramp_s: compiled.ramp,
        }
    }
}

impl Default for CorrectionSettings {
    fn default() -> Self {
        Self {
            benefit_of_doubt_at_touchdown: true,
            oscillation_swing_deg: CatobarGradingPolicy::CONVENTION.oscillation_min_swing_deg,
            deadlines: DeadlineSettings::default(),
        }
    }
}

/// Where the effective settings came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigSource {
    /// No file: the values compiled into the binary.
    CompiledDefaults,
    /// A file was read (its absent keys still come from the compiled values).
    File,
}

/// The configuration a pass was graded with, as written into its report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EffectiveConfig {
    pub schema_version: u32,
    /// Human-readable name of this set of values. Not part of `sha256`.
    pub profile: String,
    pub source: ConfigSource,
    /// SHA-256 of the effective settings alone, in a canonical form: comments, spacing, key
    /// order, the profile name and which keys the file spelled out do not change it; any
    /// effective value does. It also changes when a later build adds a setting.
    pub sha256: String,
    pub settings: Settings,
}

/// The file as written: only the top level differs from `Settings`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    schema_version: Option<u32>,
    profile: Option<String>,
    #[serde(default)]
    grading: GradingSettings,
}

impl EffectiveConfig {
    /// The values compiled into the binary.
    pub fn compiled() -> Self {
        Self::new(
            COMPILED_PROFILE.to_string(),
            ConfigSource::CompiledDefaults,
            Settings::default(),
        )
    }

    fn new(profile: String, source: ConfigSource, settings: Settings) -> Self {
        let canonical =
            serde_json::to_vec(&settings).expect("settings serialise to JSON without failure");
        let sha256 = Sha256::digest(&canonical)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            profile,
            source,
            sha256,
            settings,
        }
    }

    /// Parse the text of a configuration file. The error is a plain sentence; the caller adds
    /// the path.
    pub fn from_toml_str(text: &str) -> Result<Self, String> {
        // Windows editors may save a UTF-8 byte order mark, which is not TOML.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let file: ConfigFile = toml::from_str(text).map_err(|error| error.to_string())?;
        if let Some(version) = file.schema_version {
            if version != CONFIG_SCHEMA_VERSION {
                return Err(format!(
                    "schema_version {version} is not supported; this build reads schema_version \
                     {CONFIG_SCHEMA_VERSION}"
                ));
            }
        }
        let profile = match file.profile {
            Some(profile) => validated_profile(profile)?,
            None => UNNAMED_PROFILE.to_string(),
        };
        file.grading.catobar.validate()?;
        file.grading.vstol.validate()?;
        Ok(Self::new(
            profile,
            ConfigSource::File,
            Settings {
                grading: file.grading,
            },
        ))
    }

    /// Read and validate a configuration file.
    pub fn load(path: &Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path).map_err(|source| Error::file_at(path, source))?;
        Self::from_toml_str(&text).map_err(|reason| {
            Error::InvalidConfiguration(format!("`{}`: {reason}", path.display()))
        })
    }

    /// The CATOBAR grading policy these settings select.
    pub fn catobar_policy(&self) -> CatobarGradingPolicy {
        CatobarGradingPolicy::from_settings(&self.settings.grading.catobar)
    }

    /// The V/STOL tolerances these settings select.
    pub fn vstol_policy(&self) -> VstolGradingPolicy {
        VstolGradingPolicy::from_settings(&self.settings.grading.vstol)
    }

    /// First twelve characters of `sha256`, for logs and table headers.
    pub fn short_sha256(&self) -> &str {
        &self.sha256[..12]
    }
}

/// A profile name ends up in reports, the database and the log: keep it short and plain.
fn validated_profile(profile: String) -> Result<String, String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ');
    if profile.is_empty()
        || profile.chars().count() > MAX_PROFILE_CHARS
        || !profile.chars().all(plain)
        || profile.trim() != profile
    {
        return Err(format!(
            "profile must be 1 to {MAX_PROFILE_CHARS} characters among letters, digits, space, \
             `-`, `_` and `.`, without leading or trailing space"
        ));
    }
    Ok(profile)
}

/// The file to read: `--config` when given, otherwise `lso.toml` beside the executable when it
/// exists, otherwise none (compiled values). An explicit path is returned even when the file is
/// missing, so that the load fails loudly instead of falling back.
pub fn resolve_path(explicit: Option<&Path>, exe_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return Some(path.to_path_buf());
    }
    let candidate = exe_dir?.join(CONFIG_FILE_NAME);
    candidate.is_file().then_some(candidate)
}

/// Folder of the running executable, when the system tells.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
}

/// Resolve and load the configuration for this process; the path is returned for the log.
pub fn load_for_startup(
    explicit: Option<&Path>,
) -> Result<(EffectiveConfig, Option<PathBuf>), Error> {
    match resolve_path(explicit, exe_dir().as_deref()) {
        Some(path) => Ok((EffectiveConfig::load(&path)?, Some(path))),
        None => Ok((EffectiveConfig::compiled(), None)),
    }
}

static ACTIVE: OnceLock<Arc<EffectiveConfig>> = OnceLock::new();

/// Set the process-wide configuration, once, before any track exists. A second call is ignored.
pub fn install(config: EffectiveConfig) {
    let _ = ACTIVE.set(Arc::new(config));
}

/// The process-wide configuration: what `install` set, or the compiled values (tests, and any
/// command that runs without `main` installing one).
pub fn active() -> Arc<EffectiveConfig> {
    ACTIVE
        .get_or_init(|| Arc::new(EffectiveConfig::compiled()))
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiled_settings_select_the_production_grading_policy() {
        let compiled = EffectiveConfig::compiled();
        assert_eq!(compiled.catobar_policy(), CatobarGradingPolicy::default());
        assert_eq!(compiled.vstol_policy(), VstolGradingPolicy::COMPILED);
        assert_eq!(compiled.profile, COMPILED_PROFILE);
        assert_eq!(compiled.source, ConfigSource::CompiledDefaults);
        assert_eq!(compiled.schema_version, CONFIG_SCHEMA_VERSION);
    }

    #[test]
    fn an_empty_or_partial_file_keeps_every_compiled_value() {
        let compiled = EffectiveConfig::compiled();
        for text in [
            "",
            "# only a comment\n",
            "schema_version = 1\n",
            "[grading]\n",
            "[grading.catobar.corrections]\n",
        ] {
            let config = EffectiveConfig::from_toml_str(text).expect(text);
            assert_eq!(config.settings, compiled.settings, "{text}");
            assert_eq!(config.sha256, compiled.sha256, "{text}");
            assert_eq!(config.source, ConfigSource::File);
            assert_eq!(config.profile, UNNAMED_PROFILE);
            assert_eq!(config.catobar_policy(), CatobarGradingPolicy::default());
        }
    }

    #[test]
    fn every_vstol_key_reaches_its_own_tolerance_and_leaves_catobar_alone() {
        let config = EffectiveConfig::from_toml_str(
            "[grading.vstol]\n\
             glideslope.small_deg = 0.7\nlineup.gross_deg = 4\n\
             hover_height.small_m = 4\nhover_fore_aft.moderate_m = 12\n\
             hover_lateral.gross_m = 18\ncross_height.gross_m = 13\n\
             cross_fore_aft.small_m = 6\ndescent_drift.small_m = 3\n\
             touchdown_sink_rate.small_mps = 2.5\ntouchdown_drift.gross_mps = 2.5\n\
             spot_distance.gross_m = 6\n\
             corrections.hold_deadline_s = 6\ncorrections.descent_deadline_s = 4\n\
             corrections.oscillation_swing_m = 2\ncut.touchdown_sink_rate_mps = 6\n",
        )
        .unwrap();
        let mut expected = VstolGradingPolicy::COMPILED;
        expected.groove.glideslope_sizes.small = 0.7;
        expected.groove.lineup_sizes.gross = 4.0;
        expected.hover_height_m.small = 4.0;
        expected.hover_fore_aft_m.moderate = 12.0;
        expected.hover_lateral_m.gross = 18.0;
        expected.cross_height_m.gross = 13.0;
        expected.cross_fore_aft_m.small = 6.0;
        expected.descent_drift_m.small = 3.0;
        expected.contact_sink_rate_mps.small = 2.5;
        expected.contact_drift_mps.gross = 2.5;
        expected.spot_distance_m.gross = 6.0;
        for engine in [&mut expected.hold, &mut expected.descent] {
            engine.correction_deadlines = crate::grading::CorrectionDeadlines {
                start: 6.0,
                middle: 6.0,
                in_close: 4.0,
                ramp: 4.0,
            };
            engine.oscillation_min_swing_deg = 2.0;
        }
        expected.hard_landing_cut_mps = 6.0;
        assert_eq!(config.vstol_policy(), expected);
        assert_eq!(config.catobar_policy(), CatobarGradingPolicy::default());
        assert_ne!(config.sha256, EffectiveConfig::compiled().sha256);

        let catobar = "[grading.catobar.glideslope]\nsmall_deg = 0.7\n";
        let catobar = EffectiveConfig::from_toml_str(catobar).unwrap();
        assert_eq!(catobar.vstol_policy(), VstolGradingPolicy::COMPILED);
    }

    #[test]
    fn vstol_sizes_and_limits_that_cannot_grade_are_refused() {
        for (line, expected) in [
            (
                "hover_height.small_m = 7",
                "grading.vstol.hover_height: need 0.5 <= small_m",
            ),
            ("hover_lateral.gross_m = 51", "hover_lateral"),
            ("spot_distance.small_m = 0.1", "spot_distance"),
            ("touchdown_drift.moderate_mps = nan", "touchdown_drift"),
            ("lineup.small_deg = 0", "grading.vstol.lineup"),
            (
                "cut.touchdown_sink_rate_mps = 100",
                "cut.touchdown_sink_rate_mps must be between",
            ),
            (
                "corrections.hold_deadline_s = -1",
                "corrections.hold_deadline_s",
            ),
            (
                "corrections.oscillation_swing_m = 0",
                "corrections.oscillation_swing_m",
            ),
            ("hover_height.small_deg = 1", "unknown field"),
            ("touchdown_sink_rate.cut_mps = 5", "unknown field"),
            ("aoa.gross_deg = 2", "unknown field"),
        ] {
            let error = EffectiveConfig::from_toml_str(&format!("[grading.vstol]\n{line}\n"))
                .expect_err(line);
            assert!(error.contains(expected), "{line:?} gave {error:?}");
        }
    }

    #[test]
    fn the_shipped_lso_toml_is_valid_and_equals_the_compiled_values() {
        let shipped = EffectiveConfig::from_toml_str(include_str!("../lso.toml"))
            .expect("the repository's lso.toml must load");
        assert_eq!(shipped.settings, Settings::default());
        assert_eq!(shipped.sha256, EffectiveConfig::compiled().sha256);
    }

    #[test]
    fn the_switch_reaches_the_grading_policy() {
        let config = EffectiveConfig::from_toml_str(
            "profile = \"strict-touchdown\"\n\
             [grading.catobar.corrections]\n\
             benefit_of_doubt_at_touchdown = false\n",
        )
        .unwrap();
        assert_eq!(config.profile, "strict-touchdown");
        assert!(
            !config
                .settings
                .grading
                .catobar
                .corrections
                .benefit_of_doubt_at_touchdown
        );
        assert_eq!(
            config.catobar_policy(),
            CatobarGradingPolicy {
                touchdown_ends_correction_assessment: false,
                ..CatobarGradingPolicy::default()
            }
        );
        assert_ne!(config.sha256, EffectiveConfig::compiled().sha256);
    }

    #[test]
    fn the_aoa_cap_is_off_by_default_and_reaches_the_grading_policy() {
        assert!(!CatobarGradingPolicy::default().aoa_capped_at_ok_parentheses);
        let config =
            EffectiveConfig::from_toml_str("[grading.catobar.aoa]\ncap_at_ok_parentheses = true\n")
                .unwrap();
        assert_eq!(
            config.catobar_policy(),
            CatobarGradingPolicy {
                aoa_capped_at_ok_parentheses: true,
                ..CatobarGradingPolicy::default()
            }
        );
        assert_ne!(config.sha256, EffectiveConfig::compiled().sha256);
    }

    #[test]
    fn deviation_sizes_reach_the_grading_policy_one_key_at_a_time() {
        let config = EffectiveConfig::from_toml_str(
            "[grading.catobar.glideslope]\nsmall_deg = 0.7\n\
             [grading.catobar.lineup]\ngross_deg = 4\n\
             [grading.catobar.aoa]\ngross_deg = 3.0\n",
        )
        .unwrap();
        let default = CatobarGradingPolicy::default();
        assert_eq!(
            config.catobar_policy(),
            CatobarGradingPolicy {
                glideslope_sizes: crate::grading::DeviationSizes {
                    small: 0.7,
                    ..default.glideslope_sizes
                },
                lineup_sizes: crate::grading::DeviationSizes {
                    gross: 4.0,
                    ..default.lineup_sizes
                },
                aoa_large_error_deg: 3.0,
                ..default
            }
        );
    }

    #[test]
    fn deviation_sizes_out_of_order_out_of_range_or_not_finite_are_refused() {
        for (text, expected) in [
            // Above the compiled moderate size, which the file left alone.
            (
                "[grading.catobar.glideslope]\nsmall_deg = 1.2\n",
                "glideslope",
            ),
            (
                "[grading.catobar.glideslope]\nsmall_deg = 1.0\n",
                "glideslope",
            ),
            (
                "[grading.catobar.glideslope]\nsmall_deg = 0.0\n",
                "glideslope",
            ),
            (
                "[grading.catobar.glideslope]\nmoderate_deg = nan\n",
                "glideslope",
            ),
            ("[grading.catobar.lineup]\nsmall_deg = -1.0\n", "lineup"),
            ("[grading.catobar.lineup]\ngross_deg = inf\n", "lineup"),
            ("[grading.catobar.lineup]\ngross_deg = 1.5\n", "lineup"),
            ("[grading.catobar.aoa]\ngross_deg = 0.0\n", "aoa.gross_deg"),
            ("[grading.catobar.aoa]\ngross_deg = nan\n", "aoa.gross_deg"),
            (
                "[grading.catobar.lineup]\nsmall_deg = \"1\"\n",
                "invalid type",
            ),
        ] {
            let error = EffectiveConfig::from_toml_str(text).expect_err(text);
            assert!(error.contains(expected), "{text:?} gave {error:?}");
        }
    }

    #[test]
    fn correction_deadlines_reach_the_grading_policy_and_must_shrink_towards_the_deck() {
        let table = "[grading.catobar.corrections.deadlines]\n";
        let config = EffectiveConfig::from_toml_str(&format!("{table}ramp_s = 1.2\n")).unwrap();
        let default = CatobarGradingPolicy::default();
        assert_eq!(
            config.catobar_policy(),
            CatobarGradingPolicy {
                correction_deadlines: crate::grading::CorrectionDeadlines {
                    ramp: 1.2,
                    ..default.correction_deadlines
                },
                ..default
            }
        );
        for bad in [
            "ramp_s = 2.0\n", // longer than the compiled in_close_s
            "ramp_s = -0.1\n",
            "middle_s = nan\n",
            "start_s = inf\n",
            "start_s = 2.0\n",
        ] {
            let error = EffectiveConfig::from_toml_str(&format!("{table}{bad}")).expect_err(bad);
            assert!(
                error.contains("corrections.deadlines"),
                "{bad:?} gave {error:?}"
            );
        }
    }

    #[test]
    fn cut_and_perfect_limits_reach_the_policy_and_cannot_be_switched_off() {
        let config = EffectiveConfig::from_toml_str(
            "[grading.catobar.cut]\nsink_rate_mps = 7\n\
             [grading.catobar.perfect]\ngroove_time_max_s = 20.0\n",
        )
        .unwrap();
        let default = CatobarGradingPolicy::default();
        assert_eq!(
            config.catobar_policy(),
            CatobarGradingPolicy {
                cut: crate::grading::CutLimits {
                    sink_rate_mps: 7.0,
                    ..default.cut
                },
                perfect: crate::grading::PerfectLimits {
                    groove_time_max_s: 20.0,
                    ..default.perfect
                },
                ..default
            }
        );
        for (table, line) in [
            ("cut", "glideslope_low_deg = 10.0"),
            ("cut", "glideslope_low_deg = -2.5"),
            ("cut", "sink_rate_mps = 100"),
            ("cut", "sink_rate_mps = inf"),
            ("cut", "bank_deg = nan"),
            ("cut", "bank_deg = 5"),
            ("perfect", "lineup_deg = 3.0"),
            ("perfect", "glideslope_low_deg = -0.3"),
            ("perfect", "groove_time_min_s = 0"),
            ("perfect", "groove_time_min_s = 19"),
        ] {
            let text = format!("[grading.catobar.{table}]\n{line}\n");
            let error = EffectiveConfig::from_toml_str(&text).expect_err(line);
            assert!(
                error.contains(&format!("grading.catobar.{table}")),
                "{line:?} gave {error:?}"
            );
        }
    }

    #[test]
    fn durations_and_oscillation_swings_reach_the_grading_policy() {
        let config = EffectiveConfig::from_toml_str(
            "[grading.catobar.corrections]\noscillation_swing_deg = 0.5\n\
             [grading.catobar.aoa]\nmin_duration_s = 2\ngross_min_duration_s = 1.5\n\
             oscillation_swing_deg = 1.2\n",
        )
        .unwrap();
        assert_eq!(
            config.catobar_policy(),
            CatobarGradingPolicy {
                oscillation_min_swing_deg: 0.5,
                aoa_min_episode_duration_s: 2.0,
                aoa_large_min_duration_s: 1.5,
                aoa_oscillation_min_swing_deg: 1.2,
                ..CatobarGradingPolicy::default()
            }
        );
        for bad in [
            "[grading.catobar.corrections]\noscillation_swing_deg = 0\n",
            "[grading.catobar.aoa]\nmin_duration_s = -1\n",
            "[grading.catobar.aoa]\ngross_min_duration_s = nan\n",
        ] {
            let error = EffectiveConfig::from_toml_str(bad).expect_err(bad);
            assert!(error.contains("must be between"), "{bad:?} gave {error:?}");
        }
    }

    /// Leaves of the settings tree as `(dotted key, value)`.
    fn flatten(
        prefix: &str,
        value: &serde_json::Value,
        out: &mut Vec<(String, serde_json::Value)>,
    ) {
        match value.as_object() {
            Some(table) => {
                for (key, value) in table {
                    let key = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}.{key}")
                    };
                    flatten(&key, value, out);
                }
            }
            None => out.push((prefix.to_string(), value.clone())),
        }
    }

    #[test]
    fn the_settings_page_knows_every_key_with_its_compiled_value_and_range() {
        let page = include_str!("../tools/reglages-lso.html");
        let start = "<script type=\"application/json\" id=\"schema\">";
        let block = page.split_once(start).expect("schema block").1;
        let block = block.split_once("</script>").expect("end of block").0;
        let schema: Vec<serde_json::Value> = serde_json::from_str(block).expect("schema JSON");

        let mut expected = Vec::new();
        flatten(
            "",
            &serde_json::to_value(Settings::default()).unwrap(),
            &mut expected,
        );
        let mut on_page = schema
            .iter()
            .map(|entry| {
                let default = match entry["def"].as_f64() {
                    Some(number) => serde_json::json!(number),
                    None => entry["def"].clone(),
                };
                (entry["key"].as_str().unwrap().to_string(), default)
            })
            .collect::<Vec<_>>();
        expected.sort_by(|left, right| left.0.cmp(&right.0));
        on_page.sort_by(|left, right| left.0.cmp(&right.0));
        assert_eq!(on_page, expected);

        // Ranges of the keys that have no order to keep with their neighbours.
        for entry in schema.iter().filter(|entry| entry["alone"] == true) {
            let key = entry["key"].as_str().unwrap();
            let [min, max] = ["min", "max"].map(|bound| entry[bound].as_f64().unwrap());
            let accepts = |value: f64| {
                EffectiveConfig::from_toml_str(&format!("{key} = {value:?}\n")).is_ok()
            };
            assert!(accepts(min) && accepts(max), "{key}");
            assert!(!accepts(min - 0.01) && !accepts(max + 0.01), "{key}");
        }
    }

    #[test]
    fn settings_page_order_checks_match_config_validation() {
        let page = include_str!("../tools/reglages-lso.html");
        let block = |id| {
            let start = format!(r#"<script type="application/json" id="{id}">"#);
            let (_, rest) = page.split_once(&start).unwrap();
            serde_json::from_str::<serde_json::Value>(rest.split_once("</script>").unwrap().0)
                .unwrap()
        };
        let schema = block("schema");
        let rules = block("bench-rules");
        let mut constrained = Vec::new();
        for group in rules["orders"].as_array().unwrap() {
            let keys = group["keys"].as_array().unwrap();
            let ascending = match group["rule"].as_str().unwrap() {
                "ascending" => true,
                "nonincreasing" => false,
                rule => panic!("unknown order {rule}"),
            };
            for key in keys {
                constrained.push(key.as_str().unwrap().to_owned());
            }
            // Exercise both adjacent keys together, including equality, with valid neighbours.
            for pair in 1..keys.len() {
                for step in [-1, 0, 1] {
                    let mut config = String::new();
                    for (i, key) in keys.iter().enumerate() {
                        let direction = if ascending { 1 } else { -1 };
                        let value = if i == pair {
                            10 + (i as i32 - 1) * direction + step
                        } else {
                            10 + i as i32 * direction
                        };
                        config.push_str(&format!("{} = {value}\n", key.as_str().unwrap()));
                    }
                    assert_eq!(
                        EffectiveConfig::from_toml_str(&config).is_ok(),
                        if ascending { step > 0 } else { step <= 0 },
                        "{config}"
                    );
                }
            }
        }
        let mut expected = schema
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["def"].is_number() && s["alone"] != true)
            .map(|s| s["key"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        expected.sort();
        constrained.sort();
        assert_eq!(constrained, expected);
    }

    #[test]
    fn the_hash_follows_the_effective_values_only() {
        let off = "[grading.catobar.corrections]\nbenefit_of_doubt_at_touchdown = false\n";
        let reference = EffectiveConfig::from_toml_str(off).unwrap().sha256;
        assert_eq!(reference.len(), 64);
        assert!(reference.chars().all(|c| c.is_ascii_hexdigit()));
        // Comments, spacing, key order, the profile name and the table style do not count.
        for same in [
            "# a note\n[grading.catobar.corrections]\n\n  benefit_of_doubt_at_touchdown   =   false  # off\n",
            "profile = \"another name\"\nschema_version = 1\n[grading.catobar.corrections]\nbenefit_of_doubt_at_touchdown = false\n",
            "grading.catobar.corrections.benefit_of_doubt_at_touchdown = false\nschema_version = 1\n",
            "\u{feff}[grading.catobar.corrections]\nbenefit_of_doubt_at_touchdown = false\n",
        ] {
            assert_eq!(EffectiveConfig::from_toml_str(same).unwrap().sha256, reference, "{same}");
        }
        // Spelling out a compiled value is the same configuration as leaving it out.
        let spelled_out = "[grading.catobar.corrections]\nbenefit_of_doubt_at_touchdown = true\n";
        assert_eq!(
            EffectiveConfig::from_toml_str(spelled_out).unwrap().sha256,
            EffectiveConfig::compiled().sha256
        );
        assert_ne!(reference, EffectiveConfig::compiled().sha256);
    }

    #[test]
    fn unknown_keys_wrong_types_and_bad_headers_are_refused() {
        for (text, expected) in [
            ("benefit_of_doubt_at_touchdown = false\n", "unknown field"),
            ("[grading.catobar]\nok_gs_high_deg = 0.5\n", "unknown field"),
            (
                "[grading.catobar.corrections]\nbenefit_of_doubt = false\n",
                "unknown field",
            ),
            ("[grading.vstol]\nok_gs_high_deg = 0.5\n", "unknown field"),
            (
                "[grading.catobar.corrections]\nbenefit_of_doubt_at_touchdown = \"no\"\n",
                "boolean",
            ),
            (
                "[grading.catobar.corrections]\nbenefit_of_doubt_at_touchdown = 0\n",
                "boolean",
            ),
            ("schema_version = 2\n", "schema_version 2 is not supported"),
            ("schema_version = \"1\"\n", "invalid type"),
            ("profile = \"\"\n", "profile must be"),
            ("profile = \" padded \"\n", "profile must be"),
            ("profile = \"a/b\"\n", "profile must be"),
            ("[grading.catobar.corrections\n", "TOML parse error"),
        ] {
            let error = EffectiveConfig::from_toml_str(text).expect_err(text);
            assert!(error.contains(expected), "{text:?} gave {error:?}");
        }
        let long = format!("profile = \"{}\"\n", "x".repeat(MAX_PROFILE_CHARS + 1));
        assert!(EffectiveConfig::from_toml_str(&long).is_err());
        let longest = format!("profile = \"{}\"\n", "x".repeat(MAX_PROFILE_CHARS));
        assert!(EffectiveConfig::from_toml_str(&longest).is_ok());
    }

    #[test]
    fn an_explicit_path_wins_and_a_missing_one_is_an_error_not_a_fallback() {
        let dir = std::env::temp_dir().join(format!("lso-config-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let beside_exe = dir.join(CONFIG_FILE_NAME);
        let explicit = dir.join("trial.toml");

        // Nothing given, nothing beside the executable: compiled values.
        assert_eq!(resolve_path(None, Some(&dir)), None);
        assert_eq!(resolve_path(None, None), None);

        std::fs::write(&beside_exe, "profile = \"beside\"\n").unwrap();
        assert_eq!(resolve_path(None, Some(&dir)), Some(beside_exe.clone()));
        // `--config` wins over the file beside the executable, even when it does not exist.
        assert_eq!(
            resolve_path(Some(&explicit), Some(&dir)),
            Some(explicit.clone())
        );
        let missing = EffectiveConfig::load(&explicit).expect_err("missing file");
        assert!(missing.to_string().contains("trial.toml"), "{missing}");

        std::fs::write(&explicit, "[grading]\nunknown = 1\n").unwrap();
        let invalid = EffectiveConfig::load(&explicit).expect_err("unknown key");
        let message = invalid.to_string();
        assert!(message.starts_with("invalid configuration: "), "{message}");
        assert!(
            message.contains("trial.toml") && message.contains("unknown field"),
            "{message}"
        );

        assert_eq!(
            EffectiveConfig::load(&beside_exe).unwrap().profile,
            "beside"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_report_block_names_profile_source_hash_and_every_setting() {
        let json = serde_json::to_value(EffectiveConfig::compiled()).unwrap();
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["profile"], "default");
        assert_eq!(json["source"], "compiled_defaults");
        assert_eq!(json["sha256"].as_str().unwrap().len(), 64);
        assert_eq!(
            json["settings"]["grading"]["catobar"]["corrections"]["benefit_of_doubt_at_touchdown"],
            true
        );
        let from_file = serde_json::to_value(EffectiveConfig::from_toml_str("").unwrap()).unwrap();
        assert_eq!(from_file["source"], "file");
    }
}
