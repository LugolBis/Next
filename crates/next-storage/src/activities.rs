//! Activities, persisted in a versioned JSON file.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use next_core::model::Activity;
use next_core::service::{NextError, NextResult};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::json_store::JsonListStore;

/// The envelope of `activities.json`. `version` is what lets the format change later.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivitiesFile {
    #[serde(default = "ActivitiesFile::current_version")]
    pub version: u32,
    #[serde(default)]
    pub activities: Vec<Activity>,
}

impl ActivitiesFile {
    /// The version this build writes.
    pub const CURRENT_VERSION: u32 = 1;

    fn current_version() -> u32 {
        Self::CURRENT_VERSION
    }

    /// The extension point: turn older versions of the file into the current one here.
    fn migrate(self) -> Self {
        self
    }
}

/// Access to the persisted activities. The UI knows only this trait, so it is easy to fake.
#[async_trait]
pub trait ActivityRepository: Send + Sync {
    /// The current list.
    async fn activities(&self) -> Vec<Activity>;

    /// A receiver that ticks on every change, so the UI can refresh without polling.
    fn subscribe(&self) -> watch::Receiver<u64>;

    async fn get(&self, id: &str) -> Option<Activity>;

    /// Creates or replaces, by `id`.
    async fn save(&self, activity: Activity) -> NextResult<()>;

    async fn delete(&self, id: &str) -> NextResult<()>;
}

/// Activities in a versioned JSON file, read and written atomically by [`JsonListStore`].
pub struct JsonActivityRepository {
    store: Arc<JsonListStore<Activity>>,
}

impl JsonActivityRepository {
    /// `seed` is what the app offers while no file exists (the first-launch demos).
    pub fn new(file: impl Into<PathBuf>, seed: Vec<Activity>) -> Self {
        Self {
            store: Arc::new(JsonListStore::new(file, seed, id_of, decode, encode)),
        }
    }

    /// The same, on anything else that holds text: the browser's own storage, in the web build.
    pub fn with_blob(blob: Box<dyn crate::json_store::Blob>, seed: Vec<Activity>) -> Self {
        Self {
            store: Arc::new(JsonListStore::with_blob(blob, seed, id_of, decode, encode)),
        }
    }
}

fn id_of(activity: &Activity) -> String {
    activity.id.clone()
}

fn decode(text: &str) -> Result<Vec<Activity>, String> {
    let parsed: ActivitiesFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if parsed.version > ActivitiesFile::CURRENT_VERSION {
        return Err(format!("Version de fichier non supportée : {}", parsed.version));
    }
    Ok(parsed.migrate().activities)
}

fn encode(activities: &[Activity]) -> Result<String, String> {
    serde_json::to_string_pretty(&ActivitiesFile {
        version: ActivitiesFile::CURRENT_VERSION,
        activities: activities.to_vec(),
    })
    .map_err(|e| e.to_string())
}

#[async_trait]
impl ActivityRepository for JsonActivityRepository {
    async fn activities(&self) -> Vec<Activity> {
        self.store.items().await
    }

    fn subscribe(&self) -> watch::Receiver<u64> {
        self.store.subscribe()
    }

    async fn get(&self, id: &str) -> Option<Activity> {
        self.store.get(id).await
    }

    async fn save(&self, activity: Activity) -> NextResult<()> {
        self.store.upsert(activity).await.map_err(NextError::ServiceUnavailable)
    }

    async fn delete(&self, id: &str) -> NextResult<()> {
        self.store.delete(id).await.map_err(NextError::ServiceUnavailable)
    }
}
