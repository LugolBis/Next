//! Dashboards, persisted in a versioned JSON file next to the activities.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use next_core::model::Dashboard;
use next_core::service::{NextError, NextResult};
use next_services::DashboardSource;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::json_store::JsonListStore;

/// The versioned envelope of `dashboards.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardsFile {
    #[serde(default = "DashboardsFile::current_version")]
    pub version: u32,
    #[serde(default)]
    pub dashboards: Vec<Dashboard>,
}

impl DashboardsFile {
    pub const CURRENT_VERSION: u32 = 1;

    fn current_version() -> u32 {
        Self::CURRENT_VERSION
    }
}

/// CRUD over the dashboards, with the same guarantees as the activities.
#[async_trait]
pub trait DashboardRepository: Send + Sync {
    async fn dashboards(&self) -> Vec<Dashboard>;

    /// A receiver that ticks on every change.
    fn subscribe(&self) -> watch::Receiver<u64>;

    async fn get(&self, id: &str) -> Option<Dashboard>;

    /// Creates or replaces, by `id`.
    async fn save(&self, dashboard: Dashboard) -> NextResult<()>;

    async fn delete(&self, id: &str) -> NextResult<()>;
}

/// Dashboards in a versioned JSON file.
pub struct JsonDashboardRepository {
    store: Arc<JsonListStore<Dashboard>>,
}

impl JsonDashboardRepository {
    pub fn new(file: impl Into<PathBuf>) -> Self {
        Self {
            store: Arc::new(JsonListStore::new(file, Vec::new(), id_of, decode, encode)),
        }
    }

    /// The same, on anything else that holds text: the browser's own storage, in the web build.
    pub fn with_blob(blob: Box<dyn crate::json_store::Blob>) -> Self {
        Self {
            store: Arc::new(JsonListStore::with_blob(blob, Vec::new(), id_of, decode, encode)),
        }
    }
}

fn id_of(dashboard: &Dashboard) -> String {
    dashboard.id.clone()
}

fn decode(text: &str) -> Result<Vec<Dashboard>, String> {
    let parsed: DashboardsFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if parsed.version > DashboardsFile::CURRENT_VERSION {
        return Err(format!("Version de fichier non supportée : {}", parsed.version));
    }
    Ok(parsed.dashboards)
}

fn encode(dashboards: &[Dashboard]) -> Result<String, String> {
    serde_json::to_string_pretty(&DashboardsFile {
        version: DashboardsFile::CURRENT_VERSION,
        dashboards: dashboards.to_vec(),
    })
    .map_err(|e| e.to_string())
}

#[async_trait]
impl DashboardRepository for JsonDashboardRepository {
    async fn dashboards(&self) -> Vec<Dashboard> {
        self.store.items().await
    }

    fn subscribe(&self) -> watch::Receiver<u64> {
        self.store.subscribe()
    }

    async fn get(&self, id: &str) -> Option<Dashboard> {
        self.store.get(id).await
    }

    async fn save(&self, dashboard: Dashboard) -> NextResult<()> {
        self.store
            .upsert(dashboard)
            .await
            .map_err(NextError::ServiceUnavailable)
    }

    async fn delete(&self, id: &str) -> NextResult<()> {
        self.store.delete(id).await.map_err(NextError::ServiceUnavailable)
    }
}

/// Lets the `dashboard` service look a dashboard up without depending on this crate's trait.
#[async_trait]
impl DashboardSource for JsonDashboardRepository {
    async fn find_by_id_or_name(&self, query: &str) -> NextResult<Option<Dashboard>> {
        let wanted = query.trim();
        Ok(self
            .dashboards()
            .await
            .into_iter()
            .find(|dashboard| dashboard.id == wanted || dashboard.name.eq_ignore_ascii_case(wanted)))
    }
}
