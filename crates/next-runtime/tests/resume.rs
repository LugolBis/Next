//! Resuming after an error, controller side: the failed step offers "Reprendre ici" (the state the
//! screen and the notification observe), "Reprendre" picks the activity up where it stopped, and
//! "Arrêter" gives up as before.
//!
//! Ported from `RunControllerResumeTest.kt`. The Kotlin controller lived on the main dispatcher and the
//! test polled the state; here the run is a tokio task and the test waits on the state channel.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use next_core::engine::ActivityEngine;
use next_core::model::{Activity, ServiceCall};
use next_core::permission::AllowAll;
use next_core::registry::ServiceRegistry;
use next_core::service::{NextError, NextService};
use next_core::testutil::{loop_step, step, ScriptedService};
use next_platform::background::NoBackgroundSession;
use next_runtime::{RunController, RunState, StepStatus};
use next_services::LoopService;

/// How many times each stand-in service was called.
struct Calls {
    probe: Arc<AtomicUsize>,
    flaky: Arc<AtomicUsize>,
}

/// The controller under test, plus the call counters. `flaky` fails on the calls listed in `fail_on`.
fn controller(fail_on: Vec<usize>) -> (Arc<RunController>, Calls) {
    let probe_calls = Arc::new(AtomicUsize::new(0));
    let flaky_calls = Arc::new(AtomicUsize::new(0));

    let counted = Arc::clone(&probe_calls);
    let probe = ScriptedService::new("probe").acting(move |_, _| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(Some("ok".to_string()))
    });

    let counted = Arc::clone(&flaky_calls);
    let flaky = ScriptedService::new("flaky").acting(move |_, _| {
        let call = counted.fetch_add(1, Ordering::SeqCst) + 1;
        if fail_on.contains(&call) {
            return Err(NextError::ServiceUnavailable("micro occupé".to_string()));
        }
        Ok(Some("done".to_string()))
    });

    let registry = Arc::new(ServiceRegistry::new(vec![
        Arc::new(LoopService) as Arc<dyn NextService>,
        Arc::new(probe),
        Arc::new(flaky),
    ]));
    let engine = Arc::new(ActivityEngine::new(Arc::clone(&registry), Arc::new(AllowAll)));

    (
        RunController::new(engine, registry, Arc::new(NoBackgroundSession)),
        Calls {
            probe: probe_calls,
            flaky: flaky_calls,
        },
    )
}

/// Waits for a state matching `condition`, or gives up after five seconds.
async fn await_state(controller: &Arc<RunController>, what: &str, condition: impl Fn(&RunState) -> bool) -> RunState {
    let mut states = controller.subscribe();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        if condition(&states.borrow_and_update()) {
            return states.borrow().clone();
        }
        match tokio::time::timeout_at(deadline, states.changed()).await {
            Ok(Ok(())) => continue,
            _ => panic!("état attendu non atteint ({what}) : {:?}", controller.state()),
        }
    }
}

fn row(state: &RunState, id: &str) -> next_runtime::StepState {
    state
        .steps
        .iter()
        .find(|step| step.id == id)
        .expect("la ligne de l'étape")
        .clone()
}

fn resumable_ids(state: &RunState) -> Vec<String> {
    state
        .steps
        .iter()
        .filter(|step| step.resumable)
        .map(|step| step.id.clone())
        .collect()
}

fn activity(id: &str, name: &str, steps: Vec<ServiceCall>) -> Activity {
    Activity {
        id: id.to_string(),
        steps,
        ..Activity::named(name)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_step_offers_the_resume_then_the_activity_finishes() {
    // The 2nd iteration fails.
    let (controller, calls) = controller(vec![2]);
    let failing = step("flaky");
    let loop_block = loop_step(
        Some("3"),
        Some("I"),
        false,
        None,
        vec![step("probe"), failing.clone()],
        Vec::new(),
    );
    let loop_id = loop_block.id.clone();

    assert!(controller.start(activity("a1", "t", vec![loop_block])));
    let paused = await_state(&controller, "en pause", RunState::awaiting_resume).await;

    assert!(paused.running, "l'exécution reste en cours pendant la pause");
    assert_eq!(
        resumable_ids(&paused),
        vec![failing.id.clone()],
        "une seule étape propose la reprise : celle qui a échoué"
    );
    assert_eq!(row(&paused, &failing.id).status, StepStatus::Failed);
    assert_eq!(row(&paused, &failing.id).detail.as_deref(), Some("micro occupé"));
    assert_eq!(
        row(&paused, &loop_id).status,
        StepStatus::Running,
        "le bloc parent n'échoue pas : il attend"
    );
    assert!(paused.progress_text().starts_with("En pause"));
    assert!(
        !controller.start(activity("a2", "autre", vec![step("probe")])),
        "une autre activity ne peut pas démarrer pendant la pause"
    );

    assert!(controller.resume());
    assert!(!controller.resume(), "un second clic ne fait rien");

    let done = await_state(&controller, "terminée", |state| !state.running).await;
    assert_eq!(done.message.as_deref(), Some("Activity terminée."));
    assert!(done.steps.iter().all(|step| !step.resumable));
    assert_eq!(row(&done, &failing.id).status, StepStatus::Done);
    assert_eq!(row(&done, &loop_id).status, StepStatus::Done);
    assert_eq!(
        calls.probe.load(Ordering::SeqCst),
        3,
        "l'itération 2 n'est pas rejouée : 3 passages"
    );
    assert_eq!(calls.flaky.load(Ordering::SeqCst), 4, "3 itérations + 1 reprise");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopping_during_the_pause_unfolds_the_failure_as_before() {
    let (controller, _) = controller(vec![1]);
    let failing = step("flaky");
    let loop_block = loop_step(Some("2"), Some("I"), false, None, vec![failing.clone()], Vec::new());
    let loop_id = loop_block.id.clone();

    assert!(controller.start(activity("a1", "t", vec![loop_block])));
    await_state(&controller, "en pause", RunState::awaiting_resume).await;

    controller.stop();

    let stopped = await_state(&controller, "arrêtée", |state| !state.running).await;
    assert_eq!(stopped.message.as_deref(), Some("Activity arrêtée sur une erreur."));
    assert_eq!(row(&stopped, &failing.id).status, StepStatus::Failed);
    assert_eq!(row(&stopped, &loop_id).status, StepStatus::Failed);
    assert_eq!(
        row(&stopped, &loop_id).detail.as_deref(),
        Some("↳ une étape imbriquée a échoué")
    );
    assert!(
        stopped.steps.iter().all(|step| !step.resumable),
        "plus de bouton après l'arrêt"
    );
    assert!(!controller.resume());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closing_the_screen_during_the_pause_cancels_the_run() {
    let (controller, calls) = controller(vec![1]);

    assert!(controller.start(activity("a1", "t", vec![step("flaky"), step("probe")])));
    await_state(&controller, "en pause", RunState::awaiting_resume).await;

    controller.stop_if_screen_bound("a1");

    let state = await_state(&controller, "annulée", |state| !state.running).await;
    assert_eq!(state.message.as_deref(), Some("Exécution interrompue."));
    assert!(state.steps.iter().all(|step| !step.resumable));
    assert!(!controller.resume(), "rien à reprendre une fois annulée");
    assert_eq!(
        calls.probe.load(Ordering::SeqCst),
        0,
        "l'étape suivante n'a jamais tourné"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_activity_may_start_once_a_resume_has_finished() {
    let (controller, _) = controller(vec![1]);

    assert!(controller.start(activity("a1", "t", vec![step("flaky")])));
    await_state(&controller, "en pause", RunState::awaiting_resume).await;
    controller.resume();
    await_state(&controller, "terminée", |state| !state.running).await;

    assert!(controller.start(activity("a2", "suite", vec![step("probe")])));
    let done = await_state(&controller, "a2 terminée", |state| {
        !state.running && state.activity_id.as_deref() == Some("a2")
    })
    .await;
    assert_eq!(done.message.as_deref(), Some("Activity terminée."));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_pause_resuming_does_nothing() {
    let (controller, _) = controller(Vec::new());

    assert!(!controller.resume());
    assert_eq!(controller.state().message, None);

    // Idle: stopping has no effect and raises nothing.
    controller.stop();
    assert!(!controller.state().running);
}
