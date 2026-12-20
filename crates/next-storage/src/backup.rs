//! Backup export and import: the only safety net that survives an uninstall or a new phone.
//!
//! Importing **merges**: activities and dashboards are created or replaced by `id`, runs by
//! `(id_activity, timestamp)`. It never deletes anything.

use std::collections::BTreeMap;
use std::sync::Arc;

use next_core::bi::{BiRepository, Run};
use next_core::model::{Activity, Dashboard};
use next_core::service::{NextError, NextResult};
use next_core::time::{Clock, SystemClock, Timestamps};
use serde::{Deserialize, Serialize};

use crate::activities::ActivityRepository;
use crate::dashboards::DashboardRepository;

/// Everything the app persists, in one readable JSON file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFile {
    #[serde(default = "BackupFile::format")]
    pub format: String,
    #[serde(default = "BackupFile::current_version")]
    pub version: u32,
    #[serde(default, rename = "exportedAt")]
    pub exported_at: String,
    #[serde(default)]
    pub activities: Vec<Activity>,
    #[serde(default)]
    pub dashboards: Vec<Dashboard>,
    #[serde(default)]
    pub runs: Vec<BackupRun>,
}

impl BackupFile {
    pub const FORMAT: &'static str = "next-backup";
    pub const CURRENT_VERSION: u32 = 1;

    fn format() -> String {
        Self::FORMAT.to_string()
    }

    fn current_version() -> u32 {
        Self::CURRENT_VERSION
    }
}

/// One recorded run, as it appears in a backup.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRun {
    #[serde(rename = "activityId")]
    pub activity_id: String,
    pub timestamp: i64,
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
}

/// What an import changed, for the message the UI shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportReport {
    pub activities: usize,
    pub dashboards: usize,
    pub runs: usize,
}

/// Exports and imports a backup. The UI hands the text to the platform's file picker.
pub struct BackupManager {
    activities: Arc<dyn ActivityRepository>,
    dashboards: Arc<dyn DashboardRepository>,
    bi: Arc<dyn BiRepository>,
    clock: Arc<dyn Clock>,
}

impl BackupManager {
    pub fn new(
        activities: Arc<dyn ActivityRepository>,
        dashboards: Arc<dyn DashboardRepository>,
        bi: Arc<dyn BiRepository>,
    ) -> Self {
        Self::with_clock(activities, dashboards, bi, Arc::new(SystemClock))
    }

    pub fn with_clock(
        activities: Arc<dyn ActivityRepository>,
        dashboards: Arc<dyn DashboardRepository>,
        bi: Arc<dyn BiRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            activities,
            dashboards,
            bi,
            clock,
        }
    }

    /// The whole state, as the JSON text to write to the file the user picked.
    pub async fn export(&self) -> NextResult<String> {
        let file = BackupFile {
            format: BackupFile::FORMAT.to_string(),
            version: BackupFile::CURRENT_VERSION,
            exported_at: Timestamps::format_default(self.clock.now()),
            activities: self.activities.activities().await,
            dashboards: self.dashboards.dashboards().await,
            runs: self
                .bi
                .export_all()
                .await?
                .into_iter()
                .map(|run| BackupRun {
                    activity_id: run.activity_id,
                    timestamp: run.timestamp,
                    variables: run.variables,
                })
                .collect(),
        };
        serde_json::to_string_pretty(&file)
            .map_err(|error| NextError::ServiceUnavailable(format!("Export impossible : {error}")))
    }

    /// Merges `text` into the current state. Fails if it is not a supported Next backup.
    pub async fn import(&self, text: &str) -> NextResult<ImportReport> {
        let file: BackupFile = serde_json::from_str(text)
            .map_err(|_| NextError::ServiceUnavailable("Ce fichier n'est pas une sauvegarde Next valide.".into()))?;
        if file.format != BackupFile::FORMAT {
            return Err(NextError::ServiceUnavailable(
                "Ce fichier n'est pas une sauvegarde Next.".into(),
            ));
        }
        if file.version > BackupFile::CURRENT_VERSION {
            return Err(NextError::ServiceUnavailable(format!(
                "Sauvegarde créée par une version plus récente de Next (format v{}).",
                file.version
            )));
        }

        let activities = file.activities.len();
        for activity in file.activities {
            self.activities.save(activity).await?;
        }
        let dashboards = file.dashboards.len();
        for dashboard in file.dashboards {
            self.dashboards.save(dashboard).await?;
        }
        let runs = self
            .bi
            .import_all(
                file.runs
                    .into_iter()
                    .map(|run| Run::new(run.activity_id, run.timestamp, run.variables))
                    .collect(),
            )
            .await?;

        Ok(ImportReport {
            activities,
            dashboards,
            runs,
        })
    }
}
