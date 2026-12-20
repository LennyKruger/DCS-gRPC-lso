//! Status file (`lso.status.json`): which settings this `lso run` process loaded, and whether
//! it is still alive.
//!
//! The settings page (`tools/reglages-lso.html`) cannot talk to LSO. It reads this file from
//! the folder of the configuration file to tell the operator whether the running LSO grades
//! with the values on screen or has to be restarted to pick them up. LSO never reads the file
//! back, and failing to write it never stops or delays a recording.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use serde::Serialize;

use crate::config::{EffectiveConfig, CONFIG_FILE_NAME};
use crate::utils::shutdown::ShutdownHandle;

/// Written in the folder of the configuration file, so that one folder holds both.
pub const STATUS_FILE_NAME: &str = "lso.status.json";
pub const STATUS_SCHEMA_VERSION: u32 = 1;
/// How often `alive_unix_ms` is refreshed. A process that was killed leaves no stop mark: a
/// reader calls it stopped once a few refreshes are missing.
pub const HEARTBEAT: Duration = Duration::from_secs(10);

#[derive(Serialize)]
struct Status<'a> {
    schema_version: u32,
    lso_version: &'static str,
    started_unix_ms: u64,
    alive_unix_ms: u64,
    heartbeat_interval_s: u64,
    /// Present only after a clean stop.
    #[serde(skip_serializing_if = "Option::is_none")]
    stopped_unix_ms: Option<u64>,
    /// Name, in this folder, of the file LSO reads at startup. No path: the file says nothing
    /// about where the operator installed LSO.
    config_file_name: &'a str,
    /// The same block as in every report: the configuration loaded at startup.
    grading_config: &'a EffectiveConfig,
}

/// The status file of one process.
#[derive(Clone)]
pub struct StatusFile {
    path: PathBuf,
    config_file_name: String,
    started_unix_ms: u64,
    config: Arc<EffectiveConfig>,
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

impl StatusFile {
    /// `config_path` is the file that was read, if any. Without one the status goes beside the
    /// executable, where LSO would look for `lso.toml` at its next start. `None` when neither
    /// folder is known.
    pub fn new(
        config_path: Option<&Path>,
        exe_dir: Option<&Path>,
        config: Arc<EffectiveConfig>,
    ) -> Option<Self> {
        let (dir, config_file_name) = match config_path {
            Some(path) => {
                let dir = match path.parent() {
                    Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
                    _ => PathBuf::from("."),
                };
                (dir, path.file_name()?.to_string_lossy().into_owned())
            }
            None => (exe_dir?.to_path_buf(), CONFIG_FILE_NAME.to_string()),
        };
        Some(Self {
            path: dir.join(STATUS_FILE_NAME),
            config_file_name,
            started_unix_ms: unix_ms(),
            config,
        })
    }

    fn render(&self, stopped: bool) -> serde_json::Result<Vec<u8>> {
        let now = unix_ms();
        serde_json::to_vec_pretty(&Status {
            schema_version: STATUS_SCHEMA_VERSION,
            lso_version: env!("CARGO_PKG_VERSION"),
            started_unix_ms: self.started_unix_ms,
            alive_unix_ms: now,
            heartbeat_interval_s: HEARTBEAT.as_secs(),
            stopped_unix_ms: stopped.then_some(now),
            config_file_name: &self.config_file_name,
            grading_config: &self.config,
        })
    }

    /// Replace the status file. It is a status, not a recorded artifact: unlike a report it is
    /// meant to be overwritten, through a temporary file so that a reader never sees half of it.
    pub async fn write(&self, stopped: bool) -> std::io::Result<()> {
        let body = self.render(stopped)?;
        let temporary = self.path.with_extension("json.tmp");
        tokio::fs::write(&temporary, body).await?;
        if let Err(error) = tokio::fs::rename(&temporary, &self.path).await {
            let _ = tokio::fs::remove_file(&temporary).await;
            return Err(error);
        }
        Ok(())
    }

    /// Write the status now, then refresh it every `HEARTBEAT` until shutdown. A failure is
    /// logged once and retried at the next refresh.
    pub async fn keep_alive(self, shutdown: ShutdownHandle) {
        let mut ticks = crate::utils::interval::interval(HEARTBEAT, shutdown);
        let mut written = None;
        while ticks.next().await.is_some() {
            let result = self.write(false).await;
            match (&result, written) {
                (Ok(()), Some(true)) | (Err(_), Some(false)) => {}
                (Ok(()), _) => tracing::info!(
                    path = %self.path.display(),
                    "status file written for the settings page"
                ),
                (Err(error), _) => tracing::warn!(
                    path = %self.path.display(),
                    %error,
                    "cannot write the status file: the settings page will not see this LSO"
                ),
            }
            written = Some(result.is_ok());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compiled() -> Arc<EffectiveConfig> {
        Arc::new(EffectiveConfig::compiled())
    }

    #[test]
    fn the_status_goes_beside_the_configuration_file() {
        let exe_dir = Path::new("lso-install");
        let explicit = Path::new("elsewhere").join("trial.toml");

        let status = StatusFile::new(Some(&explicit), Some(exe_dir), compiled()).unwrap();
        assert_eq!(
            status.path.as_path(),
            Path::new("elsewhere").join(STATUS_FILE_NAME)
        );
        assert_eq!(status.config_file_name, "trial.toml");

        // A bare file name is read from the working directory.
        let bare = StatusFile::new(Some(Path::new("trial.toml")), None, compiled()).unwrap();
        assert_eq!(bare.path.as_path(), Path::new(".").join(STATUS_FILE_NAME));

        // No file: LSO would look for `lso.toml` beside the executable at its next start.
        let none = StatusFile::new(None, Some(exe_dir), compiled()).unwrap();
        assert_eq!(none.path.as_path(), exe_dir.join(STATUS_FILE_NAME));
        assert_eq!(none.config_file_name, CONFIG_FILE_NAME);

        assert!(StatusFile::new(None, None, compiled()).is_none());
    }

    #[tokio::test]
    async fn the_status_is_replaced_in_place_and_marks_a_clean_stop() {
        let dir = std::env::temp_dir().join(format!("lso-status-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = compiled();
        let status = StatusFile::new(Some(&dir.join("lso.toml")), None, config.clone()).unwrap();
        let read = || -> serde_json::Value {
            serde_json::from_slice(&std::fs::read(&status.path).unwrap()).unwrap()
        };

        status.write(false).await.unwrap();
        let running = read();
        assert_eq!(running["schema_version"], STATUS_SCHEMA_VERSION);
        assert_eq!(running["lso_version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(running["heartbeat_interval_s"], HEARTBEAT.as_secs());
        assert_eq!(running["config_file_name"], "lso.toml");
        assert!(running["started_unix_ms"].as_u64().unwrap() > 0);
        assert!(running["alive_unix_ms"].as_u64() >= running["started_unix_ms"].as_u64());
        assert!(running.get("stopped_unix_ms").is_none());
        assert_eq!(
            running["grading_config"],
            serde_json::to_value(&*config).unwrap()
        );

        // The second write replaces the first; the start time does not move.
        status.write(true).await.unwrap();
        let stopped = read();
        assert_eq!(stopped["started_unix_ms"], running["started_unix_ms"]);
        assert_eq!(stopped["stopped_unix_ms"], stopped["alive_unix_ms"]);
        assert!(!status.path.with_extension("json.tmp").exists());

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn a_folder_that_cannot_be_written_is_an_error_not_a_panic() {
        let missing = std::env::temp_dir()
            .join(format!("lso-status-missing-{}", std::process::id()))
            .join("lso.toml");
        let status = StatusFile::new(Some(&missing), None, compiled()).unwrap();
        assert!(status.write(false).await.is_err());
    }

    #[test]
    fn the_settings_page_reads_the_fields_this_file_writes() {
        let page = include_str!("../tools/reglages-lso.html");
        let status = StatusFile::new(None, Some(Path::new("lso-install")), compiled()).unwrap();
        let json: serde_json::Value =
            serde_json::from_slice(&status.render(true).unwrap()).unwrap();
        assert!(page.contains(STATUS_FILE_NAME));
        for field in json.as_object().unwrap().keys() {
            // The page does not use the version of LSO.
            if field != "lso_version" {
                assert!(
                    page.contains(field.as_str()),
                    "the page never reads `{field}`"
                );
            }
        }
        // The page compares its values with `grading_config.settings`.
        assert!(json["grading_config"]["settings"]["grading"]["catobar"].is_object());
    }
}
