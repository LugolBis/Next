//! The pop-up the editor opens when saving finds resources to download, and the checks behind it.

use std::collections::BTreeMap;

use next_core::model::Activity;
use next_core::model::StepTree;
use next_core::registry::ServiceRegistry;
use next_core::service::{DownloadCheck, DownloadCheckError, DownloadableResource};

/// How far one resource's download has got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadStatus {
    /// Not asked for yet.
    Pending,
    /// Under way; `None` until the system says anything (an indeterminate bar).
    Downloading(Option<u8>),
    Done,
    /// Scheduled by the system (waiting for Wi-Fi, say): it carries on without the app.
    Scheduled,
    Failed(String),
}

/// A resource offered, and how its download is going.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadItem {
    pub key: String,
    pub title: String,
    pub description: String,
    pub status: DownloadStatus,
}

/// A problem reported by `source`'s check (the service's display name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadIssue {
    pub source: String,
    pub error: DownloadCheckError,
}

/// What the save pop-up shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DownloadPrompt {
    pub items: Vec<DownloadItem>,
    pub issues: Vec<DownloadIssue>,
    /// A download is running.
    pub running: bool,
    /// The check is running again ("Réessayer").
    pub checking: bool,
}

impl DownloadPrompt {
    /// Nothing has been asked for yet: the pop-up offers to download.
    pub fn untouched(&self) -> bool {
        !self.items.is_empty() && self.items.iter().all(|item| item.status == DownloadStatus::Pending)
    }

    /// A download failed, or a problem may go away on a second try.
    pub fn retryable(&self) -> bool {
        self.items
            .iter()
            .any(|item| matches!(item.status, DownloadStatus::Failed(_)))
            || self.issues.iter().any(|issue| issue.error.retryable())
    }

    pub fn busy(&self) -> bool {
        self.running || self.checking
    }

    /// True once every resource is installed and nothing was reported.
    pub fn settled(&self) -> bool {
        self.issues.is_empty() && self.items.iter().all(|item| item.status == DownloadStatus::Done)
    }

    pub fn set_status(&mut self, key: &str, status: DownloadStatus) {
        if let Some(item) = self.items.iter_mut().find(|item| item.key == key) {
            item.status = status;
        }
    }
}

/// The outcome of checking every step of `activity`, nested blocks included, without duplicates: the
/// same resource (by key) or the same problem (same service, kind, code, parameter and message) is
/// reported once. An error escaping a service becomes a [`DownloadCheckError`]: it is never swallowed.
pub async fn collect_checks(
    activity: &Activity,
    registry: &ServiceRegistry,
) -> (Vec<DownloadableResource>, Vec<DownloadIssue>) {
    let globals: BTreeMap<String, String> = activity
        .variables
        .iter()
        .map(|variable| (variable.name.clone(), variable.value.clone()))
        .collect();
    let mut resources: Vec<DownloadableResource> = Vec::new();
    let mut issues: Vec<DownloadIssue> = Vec::new();
    let mut issue_keys: Vec<String> = Vec::new();

    for step in StepTree::all_steps(&activity.steps) {
        let Some(service) = registry.find(&step.service_id) else {
            continue;
        };
        let check: DownloadCheck = service.optional_downloads(&step, &globals).await;
        for resource in check.resources {
            if !resources.iter().any(|seen| seen.key == resource.key) {
                resources.push(resource);
            }
        }
        for error in check.errors {
            let key = format!(
                "{}|{:?}|{}|{}|{}",
                service.id(),
                error.kind,
                error.code.clone().unwrap_or_default(),
                error.param.clone().unwrap_or_default(),
                error.message
            );
            if !issue_keys.contains(&key) {
                issue_keys.push(key);
                issues.push(DownloadIssue {
                    source: service.display_name().to_string(),
                    error,
                });
            }
        }
    }
    (resources, issues)
}
