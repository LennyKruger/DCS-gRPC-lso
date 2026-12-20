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

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::Error;

/// File looked up beside the executable when `--config` is not given.
pub const CONFIG_FILE_NAME: &str = "lso.toml";
/// The only `schema_version` this build reads.
pub const CONFIG_SCHEMA_VERSION: u32 = 1;
/// `profile` of the values compiled into the binary.
pub const COMPILED_PROFILE: &str = "default";
/// `profile` of a file that does not name itself.
pub const UNNAMED_PROFILE: &str = "unnamed";
const MAX_PROFILE_CHARS: usize = 64;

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
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CatobarSettings {
    pub corrections: CorrectionSettings,
    pub aoa: AoaSettings,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AoaSettings {
    /// `true`: angle of attack alone never takes a pass below `(OK)`. `false` (compiled): a gross
    /// or uncorrected AoA deviation can give `--`, like glideslope and lineup.
    pub cap_at_ok_parentheses: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CorrectionSettings {
    /// A deviation still open when the graded series ends (touchdown) could not be corrected.
    /// `true` gives the pilot the benefit of the doubt: the correction counts as average.
    /// `false` counts it as poor, which turns a moderate deviation from `(OK)` into `--`.
    pub benefit_of_doubt_at_touchdown: bool,
}

impl Default for CorrectionSettings {
    fn default() -> Self {
        Self {
            benefit_of_doubt_at_touchdown: true,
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
    pub fn catobar_policy(&self) -> crate::grading::CatobarGradingPolicy {
        crate::grading::CatobarGradingPolicy::from_settings(&self.settings.grading.catobar)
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

/// Resolve and load the configuration for this process; the path is returned for the log.
pub fn load_for_startup(
    explicit: Option<&Path>,
) -> Result<(EffectiveConfig, Option<PathBuf>), Error> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    match resolve_path(explicit, exe_dir.as_deref()) {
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
    use crate::grading::CatobarGradingPolicy;

    #[test]
    fn compiled_settings_select_the_production_grading_policy() {
        let compiled = EffectiveConfig::compiled();
        assert_eq!(compiled.catobar_policy(), CatobarGradingPolicy::default());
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
