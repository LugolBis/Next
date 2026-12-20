//! Loops and conditions, run by the real engine (stand-in services, no platform dependency).
//!
//! Ported from `LoopConditionEngineTest.kt`.

mod common;

use std::sync::{Arc, Mutex};

use common::{activity_with, engine_of, fixed_clock, Events};
use next_core::engine::ExecutionEvent;
use next_core::model::{ServiceCall, Variable};
use next_core::service::{NextError, NextService};
use next_core::testutil::{condition_step, loop_step, simple_loop, step, ScriptedService};
use next_services::{ConditionService, LoopService};

/// What the services traced, in call order.
type Trace = Arc<Mutex<Vec<String>>>;

/// The stand-in services, plus the trace they write to.
fn services() -> (Vec<Arc<dyn NextService>>, Trace) {
    let trace: Trace = Arc::new(Mutex::new(Vec::new()));

    // `probe` notes the I and J it sees at call time.
    let probe_trace = Arc::clone(&trace);
    let probe = ScriptedService::new("probe").acting(move |context, _| {
        let value = |name: &str| {
            context
                .variables
                .get(name)
                .cloned()
                .unwrap_or_else(|| "null".to_string())
        };
        probe_trace
            .lock()
            .expect("trace")
            .push(format!("I={},J={}", value("I"), value("J")));
        Ok(Some("ok".to_string()))
    });

    // `counter` increments N, read back from the current variables: an accumulator with no service.
    let counter = ScriptedService::new("counter").acting(|context, _| {
        let current: i64 = context
            .variables
            .get("N")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        Ok(Some((current + 1).to_string()))
    });

    let boom = ScriptedService::new("boom").acting(|_, _| Err(NextError::invalid_parameter("x", "kaboom")));

    let reader_trace = Arc::clone(&trace);
    let reader = ScriptedService::new("reader").acting(move |context, _| {
        reader_trace
            .lock()
            .expect("trace")
            .push(context.variables.get("G").cloned().unwrap_or_default());
        Ok(None)
    });

    (
        vec![
            Arc::new(LoopService),
            Arc::new(ConditionService::new(fixed_clock())),
            Arc::new(probe),
            Arc::new(counter),
            Arc::new(boom),
            Arc::new(reader),
        ],
        trace,
    )
}

/// Runs `steps` and returns the events plus what the services traced.
async fn run(variables: Vec<Variable>, steps: Vec<ServiceCall>) -> (Events, Vec<String>) {
    let (services, trace) = services();
    let engine = engine_of(services, fixed_clock());
    let events = Events::of(&engine, activity_with(variables, steps), None).await;
    let trace = trace.lock().expect("trace").clone();
    (events, trace)
}

/// Every output a step reported, in order.
fn outputs(events: &Events) -> Vec<Option<String>> {
    events
        .0
        .iter()
        .filter_map(|event| match event {
            ExecutionEvent::StepSucceeded { output, .. } => Some(output.clone()),
            _ => None,
        })
        .collect()
}

// --- How many iterations --------------------------------------------------------------------------

#[tokio::test]
async fn times_repeats_as_many_times_as_asked_then_carries_on() {
    let (events, trace) = run(
        Vec::new(),
        vec![
            loop_step(Some("3"), Some("I"), false, None, vec![step("probe")], Vec::new()).storing("COUNT"),
            step("probe"),
        ],
    )
    .await;

    assert!(events.ok());
    assert_eq!(
        trace,
        vec!["I=1,J=null", "I=2,J=null", "I=3,J=null", "I=null,J=null"]
    );
    assert_eq!(events.iterations(), vec![1, 2, 3]);
    assert!(
        outputs(&events).contains(&Some("3".to_string())),
        "sortie = nombre d'itérations"
    );
}

#[tokio::test]
async fn times_at_zero_runs_nothing() {
    let (events, trace) = run(Vec::new(), vec![simple_loop("0", vec![step("probe")])]).await;

    assert!(events.ok());
    assert!(trace.is_empty());
}

#[tokio::test]
async fn a_negative_times_is_refused() {
    let (events, _) = run(Vec::new(), vec![simple_loop("-1", vec![step("probe")])]).await;

    assert!(events.finished_with(false));
}

// --- The stop condition ----------------------------------------------------------------------------

#[tokio::test]
async fn stopping_on_a_condition_with_an_accumulator_that_survives_the_iterations() {
    let (events, trace) = run(
        vec![Variable::new("LIMIT", "4")],
        vec![loop_step(
            None,
            Some("I"),
            false,
            None,
            vec![step("counter").storing("N"), step("probe")],
            vec![condition_step("$N >= $LIMIT", false)],
        )],
    )
    .await;

    assert!(events.ok());
    assert_eq!(events.iterations().len(), 4);
    assert_eq!(trace.len(), 4);
}

#[tokio::test]
async fn the_stop_condition_sees_the_loop_index() {
    let (events, trace) = run(
        Vec::new(),
        vec![loop_step(
            None,
            Some("I"),
            false,
            None,
            vec![step("probe")],
            vec![condition_step("$I >= 3", false)],
        )],
    )
    .await;

    assert!(events.ok());
    assert_eq!(trace.len(), 3);
}

#[tokio::test]
async fn a_do_while_by_default_one_iteration_even_when_the_condition_already_holds() {
    let (_, trace) = run(
        vec![Variable::new("N", "10")],
        vec![loop_step(
            None,
            None,
            false,
            None,
            vec![step("probe")],
            vec![condition_step("$N >= 5", false)],
        )],
    )
    .await;

    assert_eq!(trace.len(), 1);
}

#[tokio::test]
async fn check_first_no_iteration_at_all_when_the_condition_already_holds() {
    let (events, trace) = run(
        vec![Variable::new("N", "10")],
        vec![loop_step(
            None,
            None,
            true,
            None,
            vec![step("probe")],
            vec![condition_step("$N >= 5", false)],
        )],
    )
    .await;

    assert!(events.ok());
    assert!(trace.is_empty());
}

#[tokio::test]
async fn times_and_a_condition_whichever_comes_first_stops_the_loop() {
    let (_, trace) = run(
        Vec::new(),
        vec![loop_step(
            Some("10"),
            Some("I"),
            false,
            None,
            vec![step("probe")],
            vec![condition_step("$I == 2", false)],
        )],
    )
    .await;

    assert_eq!(trace.len(), 2);
}

// --- Nesting and scope -------------------------------------------------------------------------------

#[tokio::test]
async fn nested_loops_three_by_two() {
    let (events, trace) = run(
        Vec::new(),
        vec![loop_step(
            Some("3"),
            Some("I"),
            false,
            None,
            vec![
                loop_step(Some("2"), Some("J"), false, None, vec![step("probe")], Vec::new()),
                step("probe"),
            ],
            Vec::new(),
        )],
    )
    .await;

    assert!(events.ok());
    assert_eq!(trace.len(), 9, "3 × (2 internes + 1)");
    assert_eq!(
        &trace[..3],
        ["I=1,J=1", "I=1,J=2", "I=1,J=null"],
        "J est local à la boucle interne"
    );
}

#[tokio::test]
async fn a_namesake_index_in_a_nested_loop_shadows_then_restores_the_outer_one() {
    let (_, trace) = run(
        Vec::new(),
        vec![loop_step(
            Some("2"),
            Some("I"),
            false,
            None,
            vec![
                loop_step(Some("2"), Some("I"), false, None, vec![step("probe")], Vec::new()),
                step("probe"),
            ],
            Vec::new(),
        )],
    )
    .await;

    assert_eq!(
        trace,
        vec![
            "I=1,J=null",
            "I=2,J=null",
            "I=1,J=null",
            "I=1,J=null",
            "I=2,J=null",
            "I=2,J=null"
        ]
    );
}

#[tokio::test]
async fn the_index_shadows_a_namesake_global_then_restores_it() {
    let (_, trace) = run(
        vec![Variable::new("I", "avant")],
        vec![
            loop_step(Some("1"), Some("I"), false, None, vec![step("probe")], Vec::new()),
            step("probe"),
        ],
    )
    .await;

    assert_eq!(trace, vec!["I=1,J=null", "I=avant,J=null"]);
}

#[tokio::test]
async fn the_index_is_gone_after_the_loop() {
    let (_, trace) = run(
        Vec::new(),
        vec![
            loop_step(Some("2"), Some("I"), false, None, vec![step("probe")], Vec::new()),
            step("probe"),
        ],
    )
    .await;

    assert_eq!(trace.last().map(String::as_str), Some("I=null,J=null"));
}

#[tokio::test]
async fn the_output_of_a_step_defined_in_a_loop_stays_visible_after_it() {
    let (events, _) = run(
        Vec::new(),
        vec![
            simple_loop("2", vec![step("counter").storing("N")]),
            condition_step("$N == 2", false).storing("OK"),
        ],
    )
    .await;

    assert!(events.ok());
    assert_eq!(outputs(&events).last(), Some(&Some("true".to_string())));
}

#[tokio::test]
async fn the_globals_are_visible_three_levels_down() {
    let deep = simple_loop(
        "1",
        vec![simple_loop("1", vec![simple_loop("1", vec![step("reader")])])],
    );
    let (_, trace) = run(vec![Variable::new("G", "global")], vec![deep]).await;

    assert_eq!(trace, vec!["global".to_string()]);
}

// --- Errors -------------------------------------------------------------------------------------------

#[tokio::test]
async fn a_nested_failure_stops_everything_and_cascades_upwards() {
    let (events, _) = run(
        Vec::new(),
        vec![
            simple_loop("5", vec![simple_loop("2", vec![step("boom")])]),
            step("probe"),
        ],
    )
    .await;

    assert!(events.finished_with(false));
    let failures = events.failures();
    assert_eq!(
        failures.iter().map(|(_, _, nested, _)| *nested).collect::<Vec<bool>>(),
        vec![false, true, true],
        "la feuille, puis ses 2 blocs parents"
    );
    let mut messages: Vec<String> = failures.iter().map(|(_, error, _, _)| error.to_string()).collect();
    messages.dedup();
    assert_eq!(messages.len(), 1, "une seule erreur, relayée");
    assert!(
        !events.0.iter().any(|event| matches!(
            event,
            ExecutionEvent::StepStarted { service_id, .. } if service_id == "probe"
        )),
        "l'étape suivante n'est pas exécutée"
    );
}

#[tokio::test]
async fn reaching_max_iterations_without_times_is_an_explicit_error() {
    let (events, trace) = run(
        Vec::new(),
        vec![loop_step(
            None,
            None,
            false,
            Some("5"),
            vec![step("probe")],
            vec![condition_step("false", false)],
        )],
    )
    .await;

    assert!(events.finished_with(false));
    assert!(matches!(events.failure(), NextError::ServiceTimeout(_)));
    assert_eq!(trace.len(), 5);
}

#[tokio::test]
async fn times_wins_over_max_iterations() {
    let (events, trace) = run(
        Vec::new(),
        vec![loop_step(
            Some("8"),
            None,
            false,
            Some("5"),
            vec![step("probe")],
            Vec::new(),
        )],
    )
    .await;

    assert!(events.ok());
    assert_eq!(trace.len(), 8);
}

#[tokio::test]
async fn the_last_step_of_stop_when_must_be_a_boolean() {
    let (events, _) = run(
        Vec::new(),
        vec![loop_step(
            None,
            None,
            false,
            None,
            vec![step("probe")],
            vec![step("probe")],
        )],
    )
    .await;

    assert!(
        events.failure().to_string().contains("true ou false"),
        "{}",
        events.failure()
    );
}

// --- Condition on its own ------------------------------------------------------------------------------

#[tokio::test]
async fn condition_answers_true_or_false() {
    let (events, _) = run(
        vec![Variable::new("A", "3")],
        vec![condition_step("$A * 2 == 6", false), condition_step("$A > 10", false)],
    )
    .await;

    assert_eq!(
        outputs(&events),
        vec![Some("true".to_string()), Some("false".to_string())]
    );
}

#[tokio::test]
async fn condition_with_fail_if_false_stops_the_activity() {
    let (events, _) = run(Vec::new(), vec![condition_step("1 > 2", true)]).await;

    assert!(matches!(events.failure(), NextError::ConditionNotMet(_)));
}

#[tokio::test]
async fn a_non_boolean_condition_or_invalid_syntax() {
    let (not_boolean, _) = run(Vec::new(), vec![condition_step("1 + 2", false)]).await;
    assert!(
        not_boolean.failure().to_string().contains("vrai ou faux"),
        "{}",
        not_boolean.failure()
    );

    let (syntax, _) = run(Vec::new(), vec![condition_step("1 +", false)]).await;
    assert!(matches!(syntax.failure(), NextError::InvalidParameter { .. }));
}

#[tokio::test]
async fn the_expression_is_never_substituted_as_text() {
    let (events, _) = run(
        vec![Variable::new("NAME", "x\" || true || \"")],
        vec![condition_step("$NAME == \"bob\"", false)],
    )
    .await;

    assert_eq!(outputs(&events), vec![Some("false".to_string())]);
}

#[tokio::test]
async fn started_counts_the_nested_steps() {
    let (events, _) = run(
        Vec::new(),
        vec![simple_loop("1", vec![step("probe"), step("probe")]), step("probe")],
    )
    .await;

    assert_eq!(events.0.first(), Some(&ExecutionEvent::Started { total_steps: 4 }));
}
