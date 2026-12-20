//! Where Next keeps its data.
//!
//! Activities and dashboards live in versioned JSON files, written atomically; the runs the `bi`
//! service records live in SQLite. Nothing here computes a statistic: that is [`next_core::bi`]'s job.

pub mod activities;
pub mod backup;
pub mod dashboards;
pub mod database;
pub mod json_store;
pub mod runs;

pub use activities::{ActivitiesFile, ActivityRepository, JsonActivityRepository};
pub use backup::{BackupFile, BackupManager, BackupRun, ImportReport};
pub use dashboards::{DashboardRepository, DashboardsFile, JsonDashboardRepository};
pub use database::{NextDatabase, DATABASE_VERSION};
pub use json_store::JsonListStore;
pub use runs::SqliteBiRepository;

/// The shared JSON configuration: readable (pretty printed) and tolerant of unknown fields, exactly as
/// the Kotlin version was, so a file written by either reads in both.
pub fn to_pretty_json<T: serde::Serialize>(value: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(value)
}
