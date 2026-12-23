//! The browser's own storage, where a device would use files and SQLite.
//!
//! `localStorage` is what every iOS browser agrees on: it is synchronous, it survives a reload and an
//! "Add to Home Screen", and the whole origin shares about five megabytes of it. The activities and the
//! dashboards go in as the same JSON a phone writes to disk, so a backup exported on a phone imports
//! here and the other way round.
//!
//! What it does **not** survive: clearing the website data, Safari's eviction of unused sites, and
//! private browsing. The app says so on its own screen, and the backup export is the way out.

use std::sync::Mutex;

use async_trait::async_trait;
use next_core::bi::{BiRepository, DeltaSpec, InMemoryBiRepository, Run, RunFilters, RunSummary, Stats};
use next_core::service::{NextError, NextResult};
use next_storage::json_store::Blob;

/// The prefix every key of ours carries, so the app shares the origin politely.
const PREFIX: &str = "next.";

/// `window.localStorage`, or `None` in a context that has none (private browsing on old Safari, a
/// page opened from `file://`).
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// One entry of `localStorage`, holding the text a [`next_storage::JsonListStore`] would write to a
/// file.
pub struct LocalBlob {
    key: String,
}

impl LocalBlob {
    /// `name` is the file name a device would use, e.g. `activities.json`.
    pub fn new(name: &str) -> Self {
        Self {
            key: format!("{PREFIX}{name}"),
        }
    }
}

impl Blob for LocalBlob {
    fn read(&self) -> Option<String> {
        storage()?.get_item(&self.key).ok().flatten()
    }

    fn write(&self, text: &str) -> Result<(), String> {
        let storage = storage().ok_or_else(|| {
            "Le navigateur n'autorise pas le stockage local (navigation privée ?). Les modifications \
             ne seront pas conservées."
                .to_string()
        })?;
        storage.set_item(&self.key, text).map_err(|_| {
            "Stockage du navigateur plein : exportez une sauvegarde, puis supprimez des exécutions.".to_string()
        })
    }

    fn keep_corrupt(&self) {
        if let Some(storage) = storage() {
            if let Ok(Some(text)) = storage.get_item(&self.key) {
                let _ = storage.set_item(&format!("{}.corrupt", self.key), &text);
            }
        }
    }

    fn name(&self) -> String {
        self.key.clone()
    }
}

/// The runs, in memory with the same rules as the SQLite repository, written back to `localStorage`
/// after every change.
///
/// Everything is held in memory because a browser cannot query storage the way SQL queries a table:
/// the statistics are computed over the whole set, exactly as [`InMemoryBiRepository`] does on a
/// device's tests. It is the one part of the web build that does not scale to a very long history.
pub struct BrowserBiRepository {
    runs: InMemoryBiRepository,
    blob: LocalBlob,
    /// The message of the last failed write, shown once rather than on every step.
    last_error: Mutex<Option<String>>,
}

impl BrowserBiRepository {
    /// Reads whatever the browser already holds. Unreadable contents are kept aside, as a corrupt file
    /// would be, and the app starts with no history rather than refusing to open.
    pub fn open() -> Self {
        let blob = LocalBlob::new("runs.json");
        let runs = match blob.read() {
            None => Vec::new(),
            Some(text) if text.trim().is_empty() => Vec::new(),
            Some(text) => match serde_json::from_str::<Vec<Run>>(&text) {
                Ok(runs) => runs,
                Err(error) => {
                    log::warn!("{} is invalid: {error}", blob.name());
                    blob.keep_corrupt();
                    Vec::new()
                }
            },
        };
        Self {
            runs: InMemoryBiRepository::with_runs(runs),
            blob,
            last_error: Mutex::new(None),
        }
    }

    /// Writes the whole set back. Called after every change, which is what a transaction commit is on a
    /// device.
    fn persist(&self) -> NextResult<()> {
        let runs = self.runs.all();
        let text = serde_json::to_string(&runs)
            .map_err(|error| NextError::ServiceUnavailable(format!("Exécutions illisibles : {error}")))?;
        match self.blob.write(&text) {
            Ok(()) => {
                *self.last_error.lock().expect("last error") = None;
                Ok(())
            }
            Err(message) => {
                let mut last = self.last_error.lock().expect("last error");
                let repeated = last.as_deref() == Some(message.as_str());
                *last = Some(message.clone());
                if repeated {
                    // Already reported once: the run goes on with the data it has in memory.
                    Ok(())
                } else {
                    Err(NextError::ServiceUnavailable(message))
                }
            }
        }
    }
}

#[async_trait]
impl BiRepository for BrowserBiRepository {
    async fn record_run(
        &self,
        activity_id: &str,
        timestamp: i64,
        variables: std::collections::BTreeMap<String, String>,
    ) -> NextResult<()> {
        self.runs.record_run(activity_id, timestamp, variables).await?;
        self.persist()
    }

    async fn list_runs(&self, activity_id: &str, filters: RunFilters) -> NextResult<Vec<Run>> {
        self.runs.list_runs(activity_id, filters).await
    }

    async fn run_summary(&self, activity_id: &str, filters: RunFilters) -> NextResult<RunSummary> {
        self.runs.run_summary(activity_id, filters).await
    }

    async fn run_stats(&self, activity_id: &str, filters: RunFilters, deltas: Vec<DeltaSpec>) -> NextResult<Stats> {
        self.runs.run_stats(activity_id, filters, deltas).await
    }

    async fn delete_run(&self, activity_id: &str, timestamp: i64) -> NextResult<()> {
        self.runs.delete_run(activity_id, timestamp).await?;
        self.persist()
    }

    async fn delete_runs(&self, activity_id: &str) -> NextResult<()> {
        self.runs.delete_runs(activity_id).await?;
        self.persist()
    }

    async fn activity_ids(&self) -> NextResult<Vec<String>> {
        self.runs.activity_ids().await
    }

    async fn export_all(&self) -> NextResult<Vec<Run>> {
        self.runs.export_all().await
    }

    async fn import_all(&self, incoming: Vec<Run>) -> NextResult<usize> {
        let count = self.runs.import_all(incoming).await?;
        self.persist()?;
        Ok(count)
    }
}
