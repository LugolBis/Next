//! Resuming after a failure: the engine waits for the [`FailureHandler`]'s decision at the exact point
//! of the failure, then runs the step's service again — replaying nothing and losing none of the state
//! of the blocks (loop, retry…) around it.
//!
//! Ported from `ActivityEngineResumeTest.kt`.

mod common;

use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use common::{activity, engine_of, Decisions, Events};
use next_core::engine::{ActivityEngine, FailureDecision, FailureHandler, StepFailure};
use next_core::model::ServiceCall;
use next_core::service::{NextError, NextResult, NextService};
use next_core::testutil::{loop_step, simple_loop, step, ScriptedService};
use next_core::time::{Clock, FixedClock};
use next_services::{ConditionService, LoopService, RetryService};
use tokio::sync::{mpsc, oneshot};

/// 2026-12-05T10:00:00Z.
const NOW: i64 = 1_796_724_000_000;

/// What the stand-in services traced, and how many times `flaky` was called.
struct Probes {
    /// The scope `probe` saw, one entry per call.
    trace: Arc<Mutex<Vec<String>>>,
    /// The scope `flaky` saw, one entry per call, failed calls included.
    flaky_seen: Arc<Mutex<Vec<String>>>,
    flaky_calls: Arc<AtomicUsize>,
}

/// The scope a service sees: the two loop indexes.
fn scope(context: &next_core::service::ExecutionContext<'_>) -> String {
    let value = |name: &str| {
        context
            .variables
            .get(name)
            .cloned()
            .unwrap_or_else(|| "null".to_string())
    };
    format!("I={},J={}", value("I"), value("J"))
}

/// The services: `probe` traces the scope it sees, `flaky` fails on the calls (numbered from 1)
/// listed in `fail_on`.
fn services(fail_on: Vec<usize>) -> (Vec<Arc<dyn NextService>>, Probes) {
    let clock: Arc<dyn Clock> = Arc::new(FixedClock::at_millis(NOW));
    let trace = Arc::new(Mutex::new(Vec::new()));
    let flaky_seen = Arc::new(Mutex::new(Vec::new()));
    let flaky_calls = Arc::new(AtomicUsize::new(0));

    let probe_trace = Arc::clone(&trace);
    let probe = ScriptedService::new("probe").acting(move |context, _| {
        probe_trace.lock().expect("trace").push(scope(context));
        Ok(Some("ok".to_string()))
    });

    let seen = Arc::clone(&flaky_seen);
    let calls = Arc::clone(&flaky_calls);
    let flaky = ScriptedService::new("flaky").acting(move |context, _| {
        let call = calls.fetch_add(1, Ordering::SeqCst) + 1;
        seen.lock().expect("seen").push(scope(context));
        if fail_on.contains(&call) {
            return Err(NextError::ServiceUnavailable(format!("micro occupé (appel {call})")));
        }
        Ok(Some("done".to_string()))
    });

    (
        vec![
            Arc::new(LoopService),
            Arc::new(RetryService),
            Arc::new(ConditionService::new(clock)),
            Arc::new(probe),
            Arc::new(flaky),
        ],
        Probes {
            trace,
            flaky_seen,
            flaky_calls,
        },
    )
}

fn clock() -> Arc<dyn Clock> {
    Arc::new(FixedClock::at_millis(NOW))
}

/// Runs `steps` with the handler that answers `decisions`, then stops.
async fn run_with(
    fail_on: Vec<usize>,
    decisions: Vec<FailureDecision>,
    steps: Vec<ServiceCall>,
) -> (Events, Probes, Arc<Mutex<Vec<StepFailure>>>) {
    let (services, probes) = services(fail_on);
    let engine = engine_of(services, clock());
    let handler = Decisions::new(decisions);
    let asked = handler.asked();
    let events = Events::of(&engine, activity(steps), Some(handler as Arc<dyn FailureHandler>)).await;
    (events, probes, asked)
}

/// A `retry` block trying `body` up to `times` times.
fn retry(times: usize, body: Vec<ServiceCall>) -> ServiceCall {
    ServiceCall::new("retry")
        .with_param("times", times.to_string())
        .with_slot("body", body)
}

fn traced(probes: &Probes) -> Vec<String> {
    probes.trace.lock().expect("trace").clone()
}

fn flaky_seen(probes: &Probes) -> Vec<String> {
    probes.flaky_seen.lock().expect("seen").clone()
}

fn flaky_calls(probes: &Probes) -> usize {
    probes.flaky_calls.load(Ordering::SeqCst)
}

// --- With no handler: the behaviour is unchanged --------------------------------------------------

#[tokio::test]
async fn with_no_handler_a_failure_is_not_resumable_and_stops_the_activity() {
    let (services, probes) = services(vec![1]);
    let engine = engine_of(services, clock());

    let events = Events::of(&engine, activity(vec![step("flaky"), step("probe")]), None).await;

    let failures = events.failures();
    assert_eq!(failures.len(), 1);
    assert!(!failures[0].3, "pas reprenable");
    assert!(events.finished_with(false));
    assert!(traced(&probes).is_empty(), "l'étape suivante ne doit pas s'exécuter");
}

// --- At the root ------------------------------------------------------------------------------------

#[tokio::test]
async fn resuming_runs_the_failed_step_again_without_replaying_the_earlier_ones() {
    let before = step("probe").storing("A");
    let failing = step("flaky").storing("R");
    let after = step("probe");

    let (events, probes, asked) = run_with(
        vec![1],
        vec![FailureDecision::Resume],
        vec![before, failing.clone(), after],
    )
    .await;

    assert!(events.finished_with(true));
    assert_eq!(traced(&probes).len(), 2, "« avant » ne doit s'exécuter qu'une fois");
    assert_eq!(flaky_calls(&probes), 2);
    let asked = asked.lock().expect("asked");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].step.id, failing.id);
    // The step's cycle: starts, fails (a resume is offered), starts again, succeeds.
    assert_eq!(
        events.cycle_of(&failing.id),
        vec!["StepStarted", "StepFailed", "StepStarted", "StepSucceeded"]
    );
    assert!(events.failures()[0].3, "la reprise a été proposée");
}

#[tokio::test]
async fn the_earlier_variables_and_the_resumed_steps_output_stay_consistent() {
    let (services, _) = services(vec![1]);
    let reader = ScriptedService::new("reader");
    let calls = reader.calls();
    let mut services = services;
    services.push(Arc::new(reader));
    let engine = engine_of(services, clock());
    let handler = Decisions::new(vec![FailureDecision::Resume]);

    let events = Events::of(
        &engine,
        activity(vec![
            step("probe").storing("A"),
            step("flaky").storing("R"),
            step("reader"),
        ]),
        Some(handler as Arc<dyn FailureHandler>),
    )
    .await;

    assert!(events.finished_with(true));
    // The resumed call's output does feed $R.
    assert_eq!(
        calls.lock().expect("calls")[0].variables.get("R"),
        Some(&"done".to_string())
    );
}

#[tokio::test]
async fn stopping_after_the_failure_lets_it_through_as_before() {
    let (events, probes, asked) =
        run_with(vec![1], vec![FailureDecision::Stop], vec![step("flaky"), step("probe")]).await;

    assert!(events.finished_with(false));
    assert!(events.failures()[0].3, "la reprise a bien été proposée");
    assert_eq!(asked.lock().expect("asked").len(), 1);
    assert!(traced(&probes).is_empty());
}

#[tokio::test]
async fn a_step_that_fails_again_is_offered_again() {
    let (events, probes, asked) = run_with(
        vec![1, 2],
        vec![FailureDecision::Resume, FailureDecision::Resume],
        vec![step("flaky"), step("probe")],
    )
    .await;

    assert!(events.finished_with(true));
    assert_eq!(flaky_calls(&probes), 3);
    assert_eq!(asked.lock().expect("asked").len(), 2);
    assert_eq!(
        events
            .failures()
            .iter()
            .map(|(_, _, _, resumable)| *resumable)
            .collect::<Vec<bool>>(),
        vec![true, true]
    );
}

#[tokio::test]
async fn a_resume_stays_inside_the_same_run() {
    /// A clock that moves on every read: two reads would give two different values.
    struct Ticking(AtomicI64);

    impl Clock for Ticking {
        fn now(&self) -> chrono::DateTime<chrono::Utc> {
            use chrono::TimeZone;
            chrono::Utc
                .timestamp_millis_opt(self.0.fetch_add(1, Ordering::SeqCst))
                .single()
                .expect("un instant valide")
        }
    }

    let starts = Arc::new(Mutex::new(Vec::new()));
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&starts);
    let counted = Arc::clone(&calls);
    let recorder = ScriptedService::new("rec").acting(move |context, _| -> NextResult<Option<String>> {
        seen.lock().expect("starts").push(context.run_started_at_millis);
        if counted.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(NextError::ServiceUnavailable("boum".to_string()));
        }
        Ok(None)
    });
    let engine = engine_of(vec![Arc::new(recorder)], Arc::new(Ticking(AtomicI64::new(1_000))));
    let handler = Decisions::new(vec![FailureDecision::Resume]);

    Events::of(
        &engine,
        activity(vec![step("rec")]),
        Some(handler as Arc<dyn FailureHandler>),
    )
    .await;

    let starts = starts.lock().expect("starts");
    assert_eq!(starts.len(), 2);
    assert_eq!(
        starts[0], starts[1],
        "même clé de run (le service BI y rattache ses données)"
    );
}

// --- Inside blocks: the block's state is kept -------------------------------------------------------

#[tokio::test]
async fn a_failure_inside_a_loop_keeps_the_iteration_and_the_index() {
    // The 2nd call is the 2nd iteration.
    let loop_block = loop_step(
        Some("3"),
        Some("I"),
        false,
        None,
        vec![step("probe"), step("flaky")],
        Vec::new(),
    )
    .storing("N");
    let loop_id = loop_block.id.clone();

    let (events, probes, _) = run_with(vec![2], vec![FailureDecision::Resume], vec![loop_block]).await;

    assert!(events.finished_with(true));
    assert_eq!(
        traced(&probes),
        vec!["I=1,J=null", "I=2,J=null", "I=3,J=null"],
        "probe jamais rejoué"
    );
    assert_eq!(
        flaky_seen(&probes),
        vec!["I=1,J=null", "I=2,J=null", "I=2,J=null", "I=3,J=null"]
    );
    assert_eq!(events.iterations(), vec![1, 2, 3], "la boucle ne repart pas de zéro");
    assert_eq!(events.output_of(&loop_id), Some("3".to_string()));
}

#[tokio::test]
async fn a_failure_in_nested_loops_keeps_both_indexes() {
    let inner = loop_step(Some("2"), Some("J"), false, None, vec![step("flaky")], Vec::new());
    let outer = loop_step(Some("2"), Some("I"), false, None, vec![inner], Vec::new());

    let (events, probes, _) = run_with(vec![3], vec![FailureDecision::Resume], vec![outer]).await;

    assert!(events.finished_with(true));
    assert_eq!(
        flaky_seen(&probes),
        vec!["I=1,J=1", "I=1,J=2", "I=2,J=1", "I=2,J=1", "I=2,J=2"]
    );
}

#[tokio::test]
async fn a_cascading_failure_is_offered_once_only_on_the_step_it_came_from() {
    let failing = step("flaky");
    let loop_block = loop_step(
        Some("2"),
        Some("I"),
        false,
        None,
        vec![step("probe"), failing.clone()],
        Vec::new(),
    );
    let loop_id = loop_block.id.clone();

    let (events, _, asked) = run_with(vec![1], vec![FailureDecision::Stop], vec![loop_block]).await;

    assert_eq!(asked.lock().expect("asked").len(), 1);
    let failures = events.failures();
    assert_eq!(
        failures
            .iter()
            .map(|(id, _, _, _)| (*id).clone())
            .collect::<Vec<String>>(),
        vec![failing.id.clone(), loop_id]
    );
    assert_eq!(
        failures.iter().map(|(_, _, nested, _)| *nested).collect::<Vec<bool>>(),
        vec![false, true],
        "origine : nested=false ; boucle : true"
    );
    assert_eq!(
        failures
            .iter()
            .map(|(_, _, _, resumable)| *resumable)
            .collect::<Vec<bool>>(),
        vec![true, false],
        "seule l'origine est reprenable"
    );
    assert!(events.finished_with(false));
}

#[tokio::test]
async fn a_block_that_fails_by_itself_is_run_again_whole() {
    // With no `times` and no stop condition, the loop fails on its own after maxIterations.
    let loop_block = loop_step(None, None, false, Some("2"), vec![step("probe")], Vec::new());
    let loop_id = loop_block.id.clone();

    let (events, probes, asked) = run_with(
        Vec::new(),
        vec![FailureDecision::Resume, FailureDecision::Stop],
        vec![loop_block],
    )
    .await;

    let asked = asked.lock().expect("asked");
    assert_eq!(asked.len(), 2);
    assert!(asked
        .iter()
        .all(|failure| failure.step.id == loop_id && matches!(failure.error, NextError::ServiceTimeout(_))));
    assert_eq!(traced(&probes).len(), 4, "2 itérations avant chaque échec");
    assert!(events.finished_with(false));
}

// --- Retry: only the final failure is offered ---------------------------------------------------------

#[tokio::test]
async fn retry_absorbs_its_failures_without_offering_them() {
    let (events, _, asked) = run_with(vec![1], Vec::new(), vec![retry(3, vec![step("flaky")])]).await;

    assert!(events.finished_with(true));
    assert!(asked.lock().expect("asked").is_empty(), "aucune décision demandée");
    assert_eq!(
        events
            .failures()
            .iter()
            .map(|(_, _, _, resumable)| *resumable)
            .collect::<Vec<bool>>(),
        vec![false]
    );
}

#[tokio::test]
async fn retry_only_the_last_attempt_is_offered_then_the_resume_finishes_the_block() {
    let failing = step("flaky");
    let block = retry(3, vec![failing.clone()]);
    let block_id = block.id.clone();

    let (events, probes, asked) = run_with(vec![1, 2, 3], vec![FailureDecision::Resume], vec![block]).await;

    assert!(events.finished_with(true));
    assert_eq!(flaky_calls(&probes), 4, "3 tentatives + 1 reprise");
    assert_eq!(asked.lock().expect("asked").len(), 1);
    assert_eq!(
        events
            .failures()
            .iter()
            .filter(|(id, _, _, _)| *id == &failing.id)
            .map(|(_, _, _, resumable)| *resumable)
            .collect::<Vec<bool>>(),
        vec![false, false, true]
    );
    assert_eq!(events.output_of(&block_id), Some("3".to_string()));
}

#[tokio::test]
async fn an_enclosing_retry_absorbs_a_nested_blocks_failure_instead_of_offering_it() {
    let inner = simple_loop("1", vec![step("flaky")]);

    let (events, _, asked) = run_with(vec![1], Vec::new(), vec![retry(2, vec![inner])]).await;

    assert!(events.finished_with(true));
    assert!(asked.lock().expect("asked").is_empty());
}

#[tokio::test]
async fn retry_stopping_on_the_final_failure_fails_the_activity() {
    let (events, probes, asked) = run_with(
        vec![1, 2],
        Vec::new(),
        vec![retry(2, vec![step("flaky")]), step("probe")],
    )
    .await;

    // The default decision is Stop.
    assert_eq!(asked.lock().expect("asked").len(), 1);
    assert!(events.finished_with(false));
    assert!(traced(&probes).is_empty());
}

// --- Cancelling while paused ----------------------------------------------------------------------------

#[tokio::test]
async fn cancelling_while_paused_stops_the_run_cleanly() {
    /// A handler that never answers: the user has not decided yet.
    struct Waiting {
        reached: Mutex<Option<oneshot::Sender<()>>>,
    }

    #[async_trait::async_trait]
    impl FailureHandler for Waiting {
        async fn on_failure(&self, _: StepFailure) -> FailureDecision {
            if let Some(sender) = self.reached.lock().expect("reached").take() {
                let _ = sender.send(());
            }
            std::future::pending::<FailureDecision>().await
        }
    }

    let (services, probes) = services(vec![1]);
    let engine: Arc<ActivityEngine> = engine_of(services, clock());
    let (reached_sender, reached) = oneshot::channel();
    let handler = Arc::new(Waiting {
        reached: Mutex::new(Some(reached_sender)),
    });
    let (sender, mut receiver) = mpsc::unbounded_channel();

    let run = {
        let engine = Arc::clone(&engine);
        tokio::spawn(async move {
            engine
                .run(
                    activity(vec![step("flaky"), step("probe")]),
                    Some(handler as Arc<dyn FailureHandler>),
                    sender,
                )
                .await
        })
    };

    reached.await.expect("l'échec est atteint");
    let mut events = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        events.push(event);
    }
    let paused = Events(events);
    assert!(paused.failures()[0].3, "en pause : l'échec est signalé reprenable");
    assert!(
        !paused
            .0
            .iter()
            .any(|event| matches!(event, next_core::engine::ExecutionEvent::Finished { .. })),
        "…et l'activity n'est pas terminée"
    );

    // Cancelling is dropping the future: the task is aborted.
    run.abort();
    assert!(run.await.unwrap_err().is_cancelled());
    assert!(traced(&probes).is_empty(), "l'étape suivante ne s'exécute jamais");
}
