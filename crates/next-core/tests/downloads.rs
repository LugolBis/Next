//! The contract behind the editor's download pop-up: what a check reports and how an error is told
//! apart from another.
//!
//! Ported from the contract part of `ActivityEditorDownloadsTest.kt`.

use std::collections::BTreeMap;

use next_core::model::ServiceCall;
use next_core::service::{
    DownloadCheck, DownloadCheckError, DownloadErrorKind, DownloadOutcome, DownloadableResource, NextError, NextService,
};
use next_core::testutil::ScriptedService;

#[tokio::test]
async fn a_service_that_does_not_implement_optional_downloads_reports_nothing() {
    let check = ScriptedService::bare("plain")
        .optional_downloads(&ServiceCall::new("plain"), &BTreeMap::new())
        .await;

    assert!(check.resources.is_empty());
    assert!(check.errors.is_empty());
}

#[test]
fn an_error_met_during_a_check_becomes_a_differentiated_problem() {
    let invalid = DownloadCheckError::from_error(&NextError::invalid_parameter("language", "vide"));
    assert_eq!(invalid.kind, DownloadErrorKind::InvalidParameter);
    assert_eq!(invalid.param.as_deref(), Some("language"));
    assert!(!invalid.retryable());

    assert_eq!(
        DownloadCheckError::from_error(&NextError::ServiceUnavailable("absent".into())).kind,
        DownloadErrorKind::Unavailable
    );
    assert_eq!(
        DownloadCheckError::from_error(&NextError::PermissionDenied("RECORD_AUDIO".into())).kind,
        DownloadErrorKind::Unavailable
    );
    assert!(!DownloadCheckError::from_error(&NextError::ServiceUnavailable("absent".into())).retryable());

    let timeout = DownloadCheckError::from_error(&NextError::ServiceTimeout("trop lent".into()));
    assert_eq!(timeout.kind, DownloadErrorKind::CheckFailed);
    assert!(timeout.retryable());

    let unexpected = DownloadCheckError::from_error(&NextError::service_failure("x", "boum"));
    assert_eq!(unexpected.kind, DownloadErrorKind::Unexpected);
    assert!(unexpected.retryable());
    assert!(unexpected.message.contains("boum"));
}

#[test]
fn a_check_carries_resources_problems_or_both() {
    let resource = DownloadableResource::new("pack:fr", "Pack fr", "", |_| {
        Box::pin(async { Ok(DownloadOutcome::Completed) })
    });
    let problem = DownloadCheckError::new(DownloadErrorKind::InvalidParameter, "Langue invalide")
        .with_code("listener.language_invalid")
        .with_param("language");

    assert!(DownloadCheck::none().is_empty());
    assert!(!DownloadCheck::of(vec![resource]).is_empty());
    let failed = DownloadCheck::failed(vec![problem.clone()]);
    assert!(!failed.is_empty());
    assert_eq!(failed.errors[0].code.as_deref(), Some("listener.language_invalid"));
    assert_eq!(failed.errors[0].param.as_deref(), Some("language"));
    assert_eq!(failed.errors[0].message, "Langue invalide");
}

#[tokio::test]
async fn a_resources_download_reports_its_progress_and_its_outcome() {
    let seen: std::sync::Arc<std::sync::Mutex<Vec<u8>>> = Default::default();
    let recorded = std::sync::Arc::clone(&seen);
    let resource = DownloadableResource::new("pack:fr", "Pack fr", "", move |on_progress| {
        let _ = &recorded;
        Box::pin(async move {
            on_progress(50);
            Ok(DownloadOutcome::Completed)
        })
    });
    let progress = std::sync::Arc::clone(&seen);

    let outcome = resource
        .download(std::sync::Arc::new(move |percent| {
            progress.lock().expect("progress").push(percent)
        }))
        .await
        .expect("téléchargement");

    assert_eq!(outcome, DownloadOutcome::Completed);
    assert_eq!(*seen.lock().expect("progress"), vec![50]);
}
