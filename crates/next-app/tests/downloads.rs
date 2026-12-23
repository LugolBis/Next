//! The editor's download pop-up: what the check collects, and how the pop-up answers the buttons.
//!
//! Ported from `ActivityEditorDownloadsTest.kt`. The Kotlin test drove a ViewModel; the editor is a
//! Dioxus component now, so what is tested here is the logic it is built on — collecting the checks and
//! the pop-up's own state. What a button does to the draft (saving, or not saving) is the component's,
//! and is not covered.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use next_app::screens::downloads::{collect_checks, DownloadPrompt, DownloadStatus};
use next_core::model::{Activity, ServiceCall, Variable};
use next_core::registry::ServiceRegistry;
use next_core::service::{
    DownloadCheck, DownloadCheckError, DownloadErrorKind, DownloadOutcome, DownloadableResource, ExecutionContext,
    NextResult, NextService, ServiceOutput, ServiceParams,
};

/// What drives an [`OfferingService`]'s check.
type Check = dyn Fn(&ServiceCall, &BTreeMap<String, String>) -> DownloadCheck + Send + Sync;

/// A service whose check is entirely driven by `check`, called for every step.
struct OfferingService {
    check: Box<Check>,
}

impl OfferingService {
    /// The service, ready to register.
    fn offering(
        check: impl Fn(&ServiceCall, &BTreeMap<String, String>) -> DownloadCheck + Send + Sync + 'static,
    ) -> Arc<dyn NextService> {
        Arc::new(Self { check: Box::new(check) })
    }
}

#[async_trait]
impl NextService for OfferingService {
    fn id(&self) -> &'static str {
        "offering"
    }

    fn display_name(&self) -> &'static str {
        "Offering"
    }

    fn description(&self) -> &'static str {
        ""
    }

    async fn execute(&self, _: &ExecutionContext<'_>, _: &ServiceParams) -> NextResult<ServiceOutput> {
        Ok(ServiceOutput::empty())
    }

    async fn optional_downloads(&self, call: &ServiceCall, globals: &BTreeMap<String, String>) -> DownloadCheck {
        (self.check)(call, globals)
    }
}

/// A service that does NOT implement `optional_downloads`: the optional stays without effect.
struct PlainService;

#[async_trait]
impl NextService for PlainService {
    fn id(&self) -> &'static str {
        "plain"
    }

    fn display_name(&self) -> &'static str {
        "Plain"
    }

    fn description(&self) -> &'static str {
        ""
    }

    async fn execute(&self, _: &ExecutionContext<'_>, _: &ServiceParams) -> NextResult<ServiceOutput> {
        Ok(ServiceOutput::empty())
    }
}

/// A resource that counts its downloads and answers `outcome`.
fn pack(key: &str, downloads: Arc<Mutex<usize>>, outcome: DownloadOutcome) -> DownloadableResource {
    let key = key.to_string();
    DownloadableResource::new(key.clone(), format!("Pack {key}"), "", move |on_progress| {
        let downloads = Arc::clone(&downloads);
        Box::pin(async move {
            *downloads.lock().expect("downloads") += 1;
            on_progress(50);
            Ok(outcome)
        })
    })
}

fn problem(kind: DownloadErrorKind, message: &str, code: Option<&str>, param: Option<&str>) -> DownloadCheckError {
    let mut error = DownloadCheckError::new(kind, message);
    if let Some(code) = code {
        error = error.with_code(code);
    }
    if let Some(param) = param {
        error = error.with_param(param);
    }
    error
}

fn invalid_language() -> DownloadCheckError {
    problem(
        DownloadErrorKind::InvalidParameter,
        "Langue invalide",
        Some("listener.language_invalid"),
        Some("language"),
    )
}

/// An activity with one step per identifier.
fn activity(step_ids: &[&str], variables: Vec<Variable>) -> Activity {
    Activity {
        variables,
        steps: step_ids.iter().map(|id| ServiceCall::new(*id)).collect(),
        ..Activity::named("Test")
    }
}

/// The pop-up as the editor builds it from a check.
fn prompt_of(
    resources: Vec<DownloadableResource>,
    issues: Vec<next_app::screens::downloads::DownloadIssue>,
) -> DownloadPrompt {
    DownloadPrompt {
        items: resources
            .into_iter()
            .map(|resource| next_app::screens::downloads::DownloadItem {
                key: resource.key.clone(),
                title: resource.title.clone(),
                description: resource.description.clone(),
                status: DownloadStatus::Pending,
            })
            .collect(),
        issues,
        running: false,
        checking: false,
    }
}

// --- What the check collects ------------------------------------------------------------------

#[tokio::test]
async fn with_no_missing_resource_the_check_reports_nothing() {
    let registry = ServiceRegistry::new(vec![Arc::new(PlainService) as Arc<dyn NextService>]);

    let (resources, issues) = collect_checks(&activity(&["plain"], Vec::new()), &registry).await;

    assert!(resources.is_empty());
    assert!(issues.is_empty());
}

#[tokio::test]
async fn the_same_resource_asked_for_by_two_steps_is_offered_once() {
    let downloads = Arc::new(Mutex::new(0));
    let registry = ServiceRegistry::new(vec![OfferingService::offering(move |_, _| {
        DownloadCheck::of(vec![pack(
            "pack:fr",
            Arc::new(Mutex::new(0)),
            DownloadOutcome::Completed,
        )])
    })]);
    let _ = &downloads;

    let (resources, _) = collect_checks(&activity(&["offering", "offering"], Vec::new()), &registry).await;

    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0].key, "pack:fr");
}

#[tokio::test]
async fn the_service_receives_the_activitys_global_variables() {
    let received: Arc<Mutex<Option<BTreeMap<String, String>>>> = Default::default();
    let seen = Arc::clone(&received);
    let registry = ServiceRegistry::new(vec![OfferingService::offering(move |_, globals| {
        *seen.lock().expect("received") = Some(globals.clone());
        DownloadCheck::none()
    })]);

    collect_checks(
        &activity(&["offering"], vec![Variable::new("LANG", "fr-FR")]),
        &registry,
    )
    .await;

    assert_eq!(
        received.lock().expect("received").clone(),
        Some(BTreeMap::from([("LANG".to_string(), "fr-FR".to_string())]))
    );
}

#[tokio::test]
async fn a_problem_carries_its_detail_and_the_services_name() {
    let registry = ServiceRegistry::new(vec![OfferingService::offering(|_, _| {
        DownloadCheck::failed(vec![invalid_language()])
    })]);

    let (resources, issues) = collect_checks(&activity(&["offering"], Vec::new()), &registry).await;

    assert!(resources.is_empty());
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].source, "Offering", "le nom du service");
    assert_eq!(issues[0].error.kind, DownloadErrorKind::InvalidParameter);
    assert_eq!(issues[0].error.code.as_deref(), Some("listener.language_invalid"));
    assert_eq!(issues[0].error.param.as_deref(), Some("language"));
    assert_eq!(issues[0].error.message, "Langue invalide");
}

#[tokio::test]
async fn resources_and_problems_live_in_the_same_pop_up() {
    let registry = ServiceRegistry::new(vec![OfferingService::offering(|_, _| DownloadCheck {
        resources: vec![pack("pack:fr", Arc::new(Mutex::new(0)), DownloadOutcome::Completed)],
        errors: vec![problem(DownloadErrorKind::CheckFailed, "Autre souci", Some("x"), None)],
    })]);

    let (resources, issues) = collect_checks(&activity(&["offering"], Vec::new()), &registry).await;

    assert_eq!(resources.len(), 1);
    assert_eq!(issues.len(), 1);
}

#[tokio::test]
async fn identical_problems_on_several_steps_are_shown_once() {
    let registry = ServiceRegistry::new(vec![OfferingService::offering(|_, _| {
        DownloadCheck::failed(vec![invalid_language()])
    })]);

    let (_, issues) = collect_checks(&activity(&["offering", "offering"], Vec::new()), &registry).await;

    assert_eq!(issues.len(), 1);
}

#[tokio::test]
async fn a_check_is_run_for_the_nested_steps_too() {
    let registry = ServiceRegistry::new(vec![OfferingService::offering(|_, _| {
        DownloadCheck::failed(vec![invalid_language()])
    })]);
    let nested = Activity {
        steps: vec![ServiceCall::new("loop").with_slot("body", vec![ServiceCall::new("offering")])],
        ..Activity::named("Test")
    };

    let (_, issues) = collect_checks(&nested, &registry).await;

    assert_eq!(issues.len(), 1, "l'étape dans le bloc est contrôlée");
}

// --- What the pop-up answers to the buttons ---------------------------------------------------------

#[test]
fn a_fresh_pop_up_offers_to_download_and_is_neither_busy_nor_settled() {
    let prompt = prompt_of(
        vec![pack("pack:fr", Arc::new(Mutex::new(0)), DownloadOutcome::Completed)],
        Vec::new(),
    );

    assert!(prompt.untouched());
    assert!(!prompt.busy());
    assert!(!prompt.settled());
    assert!(!prompt.retryable());
}

#[test]
fn a_failed_download_may_be_tried_again_and_a_success_settles_the_pop_up() {
    let mut prompt = prompt_of(
        vec![pack("pack:fr", Arc::new(Mutex::new(0)), DownloadOutcome::Completed)],
        Vec::new(),
    );

    prompt.set_status("pack:fr", DownloadStatus::Failed("Réseau indisponible".to_string()));
    assert!(prompt.retryable());
    assert!(!prompt.settled());
    assert!(!prompt.untouched());

    prompt.set_status("pack:fr", DownloadStatus::Done);
    assert!(prompt.settled());
    assert!(!prompt.retryable());
}

#[test]
fn a_scheduled_download_keeps_the_pop_up_open() {
    let mut prompt = prompt_of(
        vec![pack("pack:fr", Arc::new(Mutex::new(0)), DownloadOutcome::Scheduled)],
        Vec::new(),
    );

    prompt.set_status("pack:fr", DownloadStatus::Scheduled);

    assert!(!prompt.settled(), "« Plus tard » reste nécessaire");
    assert!(!prompt.retryable());
}

#[test]
fn downloads_done_but_a_problem_reported_do_not_settle_the_pop_up() {
    let mut prompt = prompt_of(
        vec![pack("pack:fr", Arc::new(Mutex::new(0)), DownloadOutcome::Completed)],
        vec![next_app::screens::downloads::DownloadIssue {
            source: "Offering".to_string(),
            error: problem(DownloadErrorKind::CheckFailed, "Autre souci", Some("x"), None),
        }],
    );

    prompt.set_status("pack:fr", DownloadStatus::Done);

    assert!(!prompt.settled());
    assert!(prompt.retryable(), "le problème peut disparaître au second essai");
}

#[test]
fn a_problem_that_cannot_go_away_is_not_offered_a_retry() {
    let prompt = prompt_of(
        Vec::new(),
        vec![next_app::screens::downloads::DownloadIssue {
            source: "Offering".to_string(),
            error: invalid_language(),
        }],
    );

    assert!(
        !prompt.retryable(),
        "un paramètre invalide se corrige, il ne se réessaie pas"
    );
    assert!(!prompt.settled());
    assert!(!prompt.untouched(), "il n'y a rien à télécharger");
}

#[test]
fn the_pop_up_is_busy_while_downloading_or_checking_again() {
    let mut prompt = prompt_of(
        vec![pack("pack:fr", Arc::new(Mutex::new(0)), DownloadOutcome::Completed)],
        Vec::new(),
    );

    prompt.running = true;
    assert!(prompt.busy());
    prompt.running = false;
    prompt.checking = true;
    assert!(prompt.busy());
}

#[tokio::test]
async fn running_a_download_reports_its_progress_then_its_outcome() {
    let downloads = Arc::new(Mutex::new(0));
    let resource = pack("pack:fr", Arc::clone(&downloads), DownloadOutcome::Completed);
    let progress: Arc<Mutex<Vec<u8>>> = Default::default();
    let seen = Arc::clone(&progress);

    let outcome = resource
        .download(Arc::new(move |percent| seen.lock().expect("progress").push(percent)))
        .await
        .expect("téléchargement");

    assert_eq!(outcome, DownloadOutcome::Completed);
    assert_eq!(*downloads.lock().expect("downloads"), 1);
    assert_eq!(*progress.lock().expect("progress"), vec![50]);
}
