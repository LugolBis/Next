//! The languages a browser will listen in, where a phone has packs to install.

use std::path::PathBuf;

use async_trait::async_trait;
use next_core::service::{NextError, NextResult, ProgressReporter};
use next_listener::models::{LanguagePack, PackLibrary, PackStatus};
use next_listener::ModelCatalog;

/// The browser's recognizer, seen as a library of language packs: every language is "installed",
/// because there is nothing to download and nothing to store. Which languages actually work is the
/// browser's business — Safari follows the voices iOS has — so a tag Next does not list is accepted
/// too, and a language the browser cannot handle shows up as a recognition error during the run
/// instead of as a missing pack before it.
pub struct BrowserPacks {
    catalog: ModelCatalog,
}

impl Default for BrowserPacks {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserPacks {
    pub fn new() -> Self {
        Self {
            catalog: ModelCatalog::bundled(),
        }
    }
}

/// A tag the browser could make sense of: letters, digits and hyphens, like `fr-FR`.
fn is_well_formed(language: &str) -> bool {
    let tag = language.trim();
    !tag.is_empty()
        && tag.len() <= 35
        && tag
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

#[async_trait]
impl PackLibrary for BrowserPacks {
    fn status(&self, language: &str) -> PackStatus {
        if is_well_formed(language) {
            // The path is never opened: it only names where the recognition happens.
            PackStatus::Installed(PathBuf::from("navigateur"))
        } else {
            PackStatus::InvalidTag
        }
    }

    fn languages(&self) -> Vec<String> {
        self.catalog.languages().into_iter().map(str::to_owned).collect()
    }

    async fn install(&self, _pack: &LanguagePack, on_progress: ProgressReporter) -> NextResult<PathBuf> {
        on_progress(100);
        Err(NextError::ServiceUnavailable(
            "Rien à installer dans un navigateur : la reconnaissance est celle du navigateur lui-même.".into(),
        ))
    }
}
