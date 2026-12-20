//! Optional downloadable resources a step needs, offered by the editor when the activity is saved.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use super::errors::NextError;

/// Progress callback handed to [`DownloadableResource::download`]: a percentage, 0 to 100.
pub type ProgressReporter = Arc<dyn Fn(u8) + Send + Sync>;

/// The future a download runs in. Boxed so a resource can be stored as data.
pub type DownloadFuture = Pin<Box<dyn Future<Output = Result<DownloadOutcome, NextError>> + Send>>;

/// How a resource download ended ([`DownloadableResource::download`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadOutcome {
    /// The resource is installed and usable.
    Completed,
    /// The system scheduled the download (e.g. waiting for Wi-Fi): it carries on without the app.
    Scheduled,
}

/// A downloadable resource a step needs and that is *missing* on the device (e.g. the offline speech
/// recognition language pack of the `listener`). Returned by [`super::NextService::optional_downloads`];
/// the editor offers it to the user in a pop-up, then calls `download`.
#[derive(Clone)]
pub struct DownloadableResource {
    /// Stable resource identifier: two steps asking for the same resource return the same key and are
    /// offered only once (e.g. `listener:language:fr-FR`).
    pub key: String,
    /// Label shown in the pop-up.
    pub title: String,
    /// Optional detail (what it is for, how big it is...).
    pub description: String,
    /// Starts the download and resolves on its outcome. It receives a progress callback to invoke as
    /// often as it can; it must be cancel-safe (dropping the future interrupts the download and frees
    /// the system resources) and return a [`NextError`] on failure, whose message is shown to the user.
    download: Arc<dyn Fn(ProgressReporter) -> DownloadFuture + Send + Sync>,
}

impl DownloadableResource {
    pub fn new<F>(
        key: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
        download: F,
    ) -> Self
    where
        F: Fn(ProgressReporter) -> DownloadFuture + Send + Sync + 'static,
    {
        Self {
            key: key.into(),
            title: title.into(),
            description: description.into(),
            download: Arc::new(download),
        }
    }

    /// Runs the download, reporting progress through `on_progress`.
    pub fn download(&self, on_progress: ProgressReporter) -> DownloadFuture {
        (self.download)(on_progress)
    }
}

impl std::fmt::Debug for DownloadableResource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadableResource")
            .field("key", &self.key)
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

/// What kind of problem a resource check ran into: decides what the user can do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadErrorKind {
    /// A step parameter is wrong: to be fixed in the editor ("Corriger").
    InvalidParameter,
    /// A system feature or service is missing, too old, or not allowed on this device: retrying will
    /// not change anything.
    Unavailable,
    /// The check failed or timed out, probably temporarily: "Réessayer" runs it again.
    CheckFailed,
    /// An unexpected error from the service: "Réessayer" runs the check again.
    Unexpected,
}

/// A problem a service ran into while checking a step's resources
/// ([`super::NextService::optional_downloads`]). The editor shows it *in red* in the save pop-up; it
/// never prevents saving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadCheckError {
    pub kind: DownloadErrorKind,
    /// Text shown to the user: what happened and, where possible, how to fix it.
    pub message: String,
    /// A *stable* technical identifier (e.g. `listener.check_timeout`), to tell two errors of the same
    /// kind apart without parsing the message; shown under the message.
    pub code: Option<String>,
    /// Name of the step parameter to fix, for [`DownloadErrorKind::InvalidParameter`].
    pub param: Option<String>,
}

impl DownloadCheckError {
    pub fn new(kind: DownloadErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            code: None,
            param: None,
        }
    }

    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    pub fn with_param(mut self, param: impl Into<String>) -> Self {
        self.param = Some(param.into());
        self
    }

    /// True if running the check again may make the error go away.
    pub fn retryable(&self) -> bool {
        matches!(self.kind, DownloadErrorKind::CheckFailed | DownloadErrorKind::Unexpected)
    }

    /// The error matching a [`NextError`] raised during a check. The editor applies this to anything
    /// escaping [`super::NextService::optional_downloads`]; services may reuse it.
    pub fn from_error(error: &NextError) -> Self {
        match error {
            NextError::InvalidParameter { param, .. } => {
                Self::new(DownloadErrorKind::InvalidParameter, error.to_string()).with_param(param.clone())
            }
            NextError::ServiceUnavailable(_) | NextError::PermissionDenied(_) => {
                Self::new(DownloadErrorKind::Unavailable, error.to_string())
            }
            NextError::ServiceTimeout(_) => Self::new(DownloadErrorKind::CheckFailed, error.to_string()),
            other => Self::new(
                DownloadErrorKind::Unexpected,
                format!("Erreur inattendue pendant le contrôle : {other}"),
            ),
        }
    }
}

/// The outcome of [`super::NextService::optional_downloads`] for one step: the resources to offer
/// *and/or* the problems met (both may coexist: a service checking several resources may succeed on one
/// and fail on another).
#[derive(Debug, Clone, Default)]
pub struct DownloadCheck {
    pub resources: Vec<DownloadableResource>,
    pub errors: Vec<DownloadCheckError>,
}

impl DownloadCheck {
    /// Nothing to download and no problem: the default of `optional_downloads`.
    pub fn none() -> Self {
        Self::default()
    }

    pub fn of(resources: Vec<DownloadableResource>) -> Self {
        Self {
            resources,
            errors: Vec::new(),
        }
    }

    pub fn failed(errors: Vec<DownloadCheckError>) -> Self {
        Self {
            resources: Vec::new(),
            errors,
        }
    }

    /// True when there is nothing to tell the user about.
    pub fn is_empty(&self) -> bool {
        self.resources.is_empty() && self.errors.is_empty()
    }
}
