//! The engine: variables, outputs, permissions, parameters and the errors a run reports.
//!
//! Ported from `ActivityEngineTest.kt` and `EngineVariableListTest.kt`.

use std::collections::BTreeMap;
use std::sync::Arc;

use next_core::engine::{ActivityEngine, ActivityValidator, ExecutionEvent};
use next_core::model::{Activity, ServiceCall, Variable};
use next_core::permission::{AllowAll, PermissionChecker};
use next_core::registry::ServiceRegistry;
use next_core::service::{NextError, NextService, ParamSpec, ParamType};
use next_core::testutil::{Invocation, ScriptedService};
use next_core::time::FixedClock;
use tokio::sync::mpsc;

/// A checker that grants exactly the permissions it was built with.
struct Granted(Vec<&'static str>);

impl PermissionChecker for Granted {
    fn is_granted(&self, permission: &str) -> bool {
        self.0.iter().any(|granted| *granted == permission)
    }
}

/// Runs `activity` and collects every event, like `flow.toList()` did.
async fn run_with(
    services: Vec<Arc<dyn NextService>>,
    permissions: Arc<dyn PermissionChecker>,
    activity: Activity,
) -> Vec<ExecutionEvent> {
    let engine = Arc::new(ActivityEngine::new(
        Arc::new(ServiceRegistry::new(services)),
        permissions,
    ));
    let (sender, mut receiver) = mpsc::unbounded_channel();
    engine.run(activity, None, sender).await;
    let mut events = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        events.push(event);
    }
    events
}

async fn run(services: Vec<Arc<dyn NextService>>, activity: Activity) -> Vec<ExecutionEvent> {
    run_with(services, Arc::new(AllowAll), activity).await
}

fn failures(events: &[ExecutionEvent]) -> Vec<&ExecutionEvent> {
    events
        .iter()
        .filter(|event| matches!(event, ExecutionEvent::StepFailed { .. }))
        .collect()
}

/// The single failure's error.
fn only_error(events: &[ExecutionEvent]) -> NextError {
    match failures(events).as_slice() {
        [ExecutionEvent::StepFailed { error, .. }] => error.clone(),
        other => panic!("un seul échec attendu, {} trouvé(s)", other.len()),
    }
}

fn speak(text: &str) -> ServiceCall {
    ServiceCall::new("speaker").with_param("text", text)
}

fn spoken(calls: &std::sync::Mutex<Vec<Invocation>>) -> Vec<String> {
    calls
        .lock()
        .expect("calls")
        .iter()
        .map(|call| call.params.get("text").cloned().unwrap_or_default())
        .collect()
}

fn speaker() -> ScriptedService {
    ScriptedService::new("speaker").with_parameters(vec![ParamSpec::new("text", "")])
}

#[tokio::test]
async fn one_variable_is_reused_by_several_calls() {
    let service = speaker();
    let calls = service.calls();
    let activity = Activity {
        variables: vec![Variable::new("WORD", "hello")],
        steps: vec![speak("$WORD"), speak("say ${WORD}!")],
        ..Activity::named("t")
    };

    let events = run(vec![Arc::new(service)], activity).await;

    assert_eq!(spoken(&calls), vec!["hello".to_string(), "say hello!".to_string()]);
    assert_eq!(events.last(), Some(&ExecutionEvent::Finished { success: true }));
}

#[tokio::test]
async fn a_services_output_feeds_a_variable_for_the_later_steps() {
    let service = speaker();
    let calls = service.calls();
    let listener = ScriptedService::bare("listener").returning("next");
    let activity = Activity {
        steps: vec![ServiceCall::new("listener").storing("HEARD"), speak("I heard $HEARD")],
        ..Activity::named("t")
    };

    run(vec![Arc::new(listener), Arc::new(service)], activity).await;

    assert_eq!(spoken(&calls), vec!["I heard next".to_string()]);
}

#[tokio::test]
async fn an_unknown_service_stops_the_sequence() {
    let service = speaker();
    let calls = service.calls();
    let activity = Activity {
        steps: vec![ServiceCall::new("ghost"), speak("never")],
        ..Activity::named("t")
    };

    let events = run(vec![Arc::new(service)], activity).await;

    assert!(matches!(only_error(&events), NextError::ServiceNotFound(_)));
    assert_eq!(events.last(), Some(&ExecutionEvent::Finished { success: false }));
    assert!(spoken(&calls).is_empty());
}

#[tokio::test]
async fn an_unresolved_variable_fails_the_step() {
    let activity = Activity {
        steps: vec![speak("$NOPE")],
        ..Activity::named("t")
    };

    let events = run(vec![Arc::new(speaker())], activity).await;

    assert!(matches!(only_error(&events), NextError::UnresolvedVariable(_)));
}

#[tokio::test]
async fn a_missing_permission_fails_before_the_service_is_called() {
    let microphone = ScriptedService::bare("listener")
        .requiring("RECORD_AUDIO")
        .acting(|_, _| panic!("ne doit pas être appelé"));
    let activity = Activity {
        steps: vec![ServiceCall::new("listener")],
        ..Activity::named("t")
    };

    let denied = run_with(
        vec![Arc::new(microphone)],
        Arc::new(Granted(vec![])),
        activity.clone(),
    )
    .await;
    assert!(matches!(only_error(&denied), NextError::PermissionDenied(_)));

    let registry = Arc::new(ServiceRegistry::new(vec![Arc::new(
        ScriptedService::bare("listener").requiring("RECORD_AUDIO"),
    ) as Arc<dyn NextService>]));
    let refusing = ActivityEngine::new(Arc::clone(&registry), Arc::new(Granted(vec![])));
    assert_eq!(refusing.missing_permissions(&activity), vec!["RECORD_AUDIO".to_string()]);
    let granting = ActivityEngine::new(registry, Arc::new(Granted(vec!["RECORD_AUDIO"])));
    assert!(granting.missing_permissions(&activity).is_empty());
}

#[tokio::test]
async fn default_values_are_applied() {
    let service = ScriptedService::bare("svc").with_parameters(vec![ParamSpec::new("n", "")
        .of_type(ParamType::Int)
        .required_default("3")
        .optional()]);
    let calls = service.calls();
    let activity = Activity {
        steps: vec![ServiceCall::new("svc")],
        ..Activity::named("t")
    };

    run(vec![Arc::new(service)], activity).await;

    assert_eq!(calls.lock().expect("calls")[0].params.get("n"), Some(&"3".to_string()));
}

#[tokio::test]
async fn a_parameter_of_the_wrong_type_is_refused() {
    let service = ScriptedService::bare("svc").with_parameters(vec![ParamSpec::new("n", "").of_type(ParamType::Int)]);
    let activity = Activity {
        steps: vec![ServiceCall::new("svc").with_param("n", "abc")],
        ..Activity::named("t")
    };

    let events = run(vec![Arc::new(service)], activity).await;

    assert!(matches!(only_error(&events), NextError::InvalidParameter { .. }));
}

#[tokio::test]
async fn an_unexpected_failure_is_wrapped() {
    let boom = ScriptedService::bare("boom").acting(|_, _| Err(NextError::service_failure("boom", "oups")));
    let activity = Activity {
        steps: vec![ServiceCall::new("boom")],
        ..Activity::named("t")
    };

    let events = run(vec![Arc::new(boom)], activity).await;

    assert!(matches!(only_error(&events), NextError::ServiceFailure { .. }));
}

// --- A `variable_list` parameter, and what the context carries ----------------------------------

/// 2026-11-28T13:00:00Z.
const STARTED_AT: i64 = 1_795_870_800_000;

fn variable_list_activity() -> Activity {
    Activity {
        id: "act-9".to_string(),
        variables: vec![Variable::new("T0", "valeur-de-T0")],
        steps: vec![ServiceCall::new("probe").with_param("names", "[\"$T0\"]")],
        ..Activity::named("Nom")
    }
}

fn probe_with_name_list() -> ScriptedService {
    ScriptedService::bare("probe").with_parameters(vec![ParamSpec::new("names", "").as_variable_list()])
}

#[tokio::test]
async fn a_variable_list_parameter_is_not_substituted() {
    let probe = probe_with_name_list();
    let calls = probe.calls();
    let engine = Arc::new(ActivityEngine::with_clock(
        Arc::new(ServiceRegistry::new(vec![Arc::new(probe) as Arc<dyn NextService>])),
        Arc::new(AllowAll),
        Arc::new(FixedClock::at_millis(STARTED_AT)),
    ));
    let (sender, _receiver) = mpsc::unbounded_channel();

    engine.run(variable_list_activity(), None, sender).await;

    assert_eq!(
        calls.lock().expect("calls")[0].params.get("names"),
        Some(&"[\"$T0\"]".to_string())
    );
}

#[tokio::test]
async fn the_context_carries_the_activity_and_the_runs_start() {
    let probe = probe_with_name_list();
    let calls = probe.calls();
    let engine = Arc::new(ActivityEngine::with_clock(
        Arc::new(ServiceRegistry::new(vec![Arc::new(probe) as Arc<dyn NextService>])),
        Arc::new(AllowAll),
        Arc::new(FixedClock::at_millis(STARTED_AT)),
    ));
    let (sender, _receiver) = mpsc::unbounded_channel();

    engine.run(variable_list_activity(), None, sender).await;

    let calls = calls.lock().expect("calls");
    let call = &calls[0];
    assert_eq!(call.activity_id, "act-9");
    assert_eq!(call.activity_name, "Nom");
    assert_eq!(call.run_started_at, STARTED_AT);
    assert_eq!(call.variables.get("T0"), Some(&"valeur-de-T0".to_string()));
}

#[test]
fn the_validator_checks_that_the_listed_names_are_defined() {
    let registry = ServiceRegistry::new(vec![Arc::new(probe_with_name_list()) as Arc<dyn NextService>]);
    let activity = variable_list_activity();
    assert!(ActivityValidator::validate(&activity, &registry).is_empty());

    let orphan = Activity {
        variables: Vec::new(),
        ..activity
    };
    assert!(ActivityValidator::validate(&orphan, &registry)
        .iter()
        .any(|issue| issue.message.contains("T0")));
}

/// The engine hands the services a snapshot of the variables, never the live map.
#[tokio::test]
async fn the_variables_handed_over_are_a_snapshot() {
    let probe = ScriptedService::bare("probe").returning("un");
    let reader = ScriptedService::bare("reader");
    let calls = reader.calls();
    let activity = Activity {
        steps: vec![ServiceCall::new("probe").storing("OUT"), ServiceCall::new("reader")],
        ..Activity::named("t")
    };

    run(vec![Arc::new(probe), Arc::new(reader)], activity).await;

    let seen: BTreeMap<String, String> = calls.lock().expect("calls")[0].variables.clone();
    assert_eq!(seen.get("OUT"), Some(&"un".to_string()));
}
