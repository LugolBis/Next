//! Where Next keeps its data.
//!
//! Activities and dashboards live in versioned JSON files, written atomically; the runs the `bi`
//! service records live in SQLite. Nothing here computes a statistic: that is [`next_core::bi`]'s job.
//!
//! The two SQLite modules are compiled for devices only. The web build keeps the same data in the
//! browser's storage, behind the same traits, in `next-web`.

pub mod activities;
pub mod backup;
pub mod dashboards;
pub mod json_store;

#[cfg(not(target_arch = "wasm32"))]
pub mod database;
#[cfg(not(target_arch = "wasm32"))]
pub mod runs;

pub use activities::{ActivitiesFile, ActivityRepository, JsonActivityRepository};
pub use backup::{BackupFile, BackupManager, BackupRun, ImportReport};
pub use dashboards::{DashboardRepository, DashboardsFile, JsonDashboardRepository};
pub use json_store::{Blob, FileBlob, JsonListStore};

#[cfg(not(target_arch = "wasm32"))]
pub use database::{NextDatabase, DATABASE_VERSION};
#[cfg(not(target_arch = "wasm32"))]
pub use runs::SqliteBiRepository;

/// The shared JSON configuration: readable (pretty printed) and tolerant of unknown fields, exactly as
/// the Kotlin version was, so a file written by either reads in both.
pub fn to_pretty_json<T: serde::Serialize>(value: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(value)
}
