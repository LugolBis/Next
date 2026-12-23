//! The `set` service: an expression into a global variable, run by the real engine and checked by the
//! real validator.
//!
//! Ported from `SetServiceTest.kt`.

mod common;

use std::sync::{Arc, Mutex};

use common::{activity_with, engine_of, fixed_clock, issues, Events};
use next_core::engine::ScopeWalker;
use next_core::model::{Activity, ServiceCall, Variable};
use next_core::registry::ServiceRegistry;
use next_core::service::{NextError, NextService, ParamSpec};
use next_core::testutil::{set_step, simple_loop, step, Invocation, ScriptedService};
use next_services::{ConditionService, LoopService, SetService};

/// `read` records `NOM=valeur` for every variable named in `p`.
fn reader() -> ScriptedService {
    ScriptedService::new("read").with_parameters(vec![ParamSpec::new("p", "")])
}

/// What `read` saw, one entry per call.
fn seen(calls: &Mutex<Vec<Invocation>>) -> Vec<String> {
    calls
        .lock()
        .expect("calls")
        .iter()
        .map(|call| {
            let asked = call.params.get("p").cloned().unwrap_or_default();
            asked
                .split(',')
                .map(|name| {
                    let value = call.variables.get(name).cloned().unwrap_or_else(|| "null".to_string());
                    format!("{name}={value}")
                })
                .collect::<Vec<String>>()
                .join(",")
        })
        .collect()
}

fn services(read: ScriptedService) -> Vec<Arc<dyn NextService>> {
    vec![
        Arc::new(SetService::new(fixed_clock())),
        Arc::new(LoopService),
        Arc::new(ConditionService::new(fixed_clock())),
        Arc::new(read),
    ]
}

fn registry() -> ServiceRegistry {
    ServiceRegistry::new(services(reader()))
}

/// Runs `steps` and returns both the events and what `read` saw.
async fn run(variables: Vec<Variable>, steps: Vec<ServiceCall>) -> (Events, Vec<String>) {
    let read = reader();
    let calls = read.calls();
    let engine = engine_of(services(read), fixed_clock());
    let events = Events::of(&engine, activity_with(variables, steps), None).await;
    let seen = seen(&calls);
    (events, seen)
}

/// A step reading the named variables back.
fn reading(names: &str) -> ServiceCall {
    ServiceCall::new("read").with_param("p", names)
}

/// A step *referencing* `$NAME` in a parameter, for the static scope check.
fn using(name: &str) -> ServiceCall {
    ServiceCall::new("read").with_param("p", format!("${name}"))
}

// --- Computing and storing -----------------------------------------------------------------------

#[tokio::test]
async fn a_counter_goes_up() {
    let (events, seen) = run(
        vec![Variable::new("N", "5")],
        vec![set_step("N", "$N + 1"), set_step("N", "$N + 1"), reading("N")],
    )
    .await;

    assert!(events.ok());
    assert_eq!(seen, vec!["N=7".to_string()]);
}

#[tokio::test]
async fn the_variable_is_created_when_it_does_not_exist() {
    let (events, seen) = run(Vec::new(), vec![set_step("NEW", "2 * 21"), reading("NEW")]).await;

    assert!(events.ok());
    assert_eq!(seen, vec!["NEW=42".to_string()]);
}

#[tokio::test]
async fn an_operation_sees_the_previous_ones_result() {
    let (_, seen) = run(
        Vec::new(),
        vec![
            set_step("A", "2"),
            set_step("B", "$A * 10"),
            set_step("C", "$B + $A"),
            reading("A,B,C"),
        ],
    )
    .await;

    assert_eq!(seen, vec!["A=2,B=20,C=22".to_string()]);
}

#[tokio::test]
async fn typed_results_a_number_without_trailing_zeros_text_and_a_boolean() {
    let (_, seen) = run(
        vec![Variable::new("NAME", "Bob"), Variable::new("A", "5")],
        vec![
            set_step("NUM", "2.50 * 2"),
            set_step("TXT", "\"Bonjour \" + $NAME"),
            set_step("OK", "$A > 3 && $A < 10"),
            set_step("UP", "upper(trim(\" abc \"))"),
            reading("NUM,TXT,OK,UP"),
        ],
    )
    .await;

    assert_eq!(seen, vec!["NUM=5,TXT=Bonjour Bob,OK=true,UP=ABC".to_string()]);
}

#[tokio::test]
async fn unlike_condition_the_result_need_not_be_a_boolean() {
    let (events, seen) = run(Vec::new(), vec![set_step("X", "1 + 2"), reading("X")]).await;

    assert!(events.ok());
    assert_eq!(seen, vec!["X=3".to_string()]);
}

#[tokio::test]
async fn the_time_between_two_iso_dates() {
    let (_, seen) = run(
        vec![
            Variable::new("T0", "2026-11-28T14:00:00.000+01:00"),
            Variable::new("T1", "2026-11-28T14:00:00.842+01:00"),
        ],
        vec![set_step("DT", "time($T1) - time($T0)"), reading("DT")],
    )
    .await;

    assert_eq!(seen, vec!["DT=842".to_string()]);
}

#[tokio::test]
async fn the_output_is_the_value_and_may_also_go_to_an_output_variable() {
    let (events, seen) = run(
        Vec::new(),
        vec![
            ServiceCall::new("set")
                .with_param("variable", "X")
                .with_param("expression", "6 * 7")
                .storing("ALIAS"),
            reading("X,ALIAS"),
        ],
    )
    .await;

    assert_eq!(events.first_output(), Some("42".to_string()));
    assert_eq!(seen, vec!["X=42,ALIAS=42".to_string()]);
}

#[tokio::test]
async fn adding_up_inside_a_loop() {
    let (_, seen) = run(
        vec![Variable::new("TOTAL", "0")],
        vec![
            {
                let mut loop_step = simple_loop("4", vec![set_step("TOTAL", "$TOTAL + $I")]);
                loop_step.params.insert("indexVariable".to_string(), "I".to_string());
                loop_step
            },
            reading("TOTAL"),
        ],
    )
    .await;

    assert_eq!(seen, vec!["TOTAL=10".to_string()]);
}

#[tokio::test]
async fn the_expression_is_never_substituted_as_text() {
    let (_, seen) = run(
        vec![Variable::new("NAME", "x\" || true || \"")],
        vec![set_step("R", "$NAME == \"bob\""), reading("R")],
    )
    .await;

    assert_eq!(seen, vec!["R=false".to_string()]);
}

// --- Errors: nothing is changed, the activity stops ------------------------------------------------

#[tokio::test]
async fn a_computation_error_stops_the_activity_and_leaves_the_variable_alone() {
    let (events, seen) = run(
        vec![Variable::new("X", "keep")],
        vec![set_step("X", "$X / 0"), reading("X")],
    )
    .await;

    assert!(events.finished_with(false));
    assert!(seen.is_empty(), "l'étape suivante n'a pas tourné");
    let failure = events.failure();
    assert!(matches!(failure, NextError::InvalidParameter { .. }));
    assert!(failure.to_string().contains("Division par zéro"), "{failure}");
}

#[tokio::test]
async fn an_unknown_variable_in_the_expression() {
    let (events, _) = run(Vec::new(), vec![set_step("X", "$ABSENT + 1")]).await;

    assert!(matches!(events.failure(), NextError::UnresolvedVariable(_)));
}

#[tokio::test]
async fn invalid_syntax() {
    let (events, _) = run(Vec::new(), vec![set_step("X", "1 +")]).await;

    assert!(matches!(events.failure(), NextError::InvalidParameter { .. }));
}

#[tokio::test]
async fn an_invalid_variable_name_at_run_time() {
    let (events, _) = run(Vec::new(), vec![set_step("1x", "1")]).await;

    assert!(events.failure().to_string().contains("invalide"));
}

// --- Static validation and scope -------------------------------------------------------------------

#[test]
fn the_later_steps_see_the_variable_the_earlier_ones_do_not() {
    let registry = registry();
    assert!(issues(&registry, Vec::new(), vec![set_step("N", "1"), using("N")]).is_empty());
    assert!(issues(&registry, Vec::new(), vec![using("N"), set_step("N", "1")])
        .iter()
        .any(|issue| !issue.warning && issue.message.contains("$N")));
}

#[test]
fn the_variables_the_editor_shows_after_a_set() {
    let set = set_step("T", "1");
    let after = using("T");
    let activity = Activity {
        steps: vec![set.clone(), after.clone()],
        ..Activity::named("t")
    };

    let visible = ScopeWalker::visible_before(&activity, &registry());

    assert!(visible[&after.id].contains(&"T".to_string()));
    assert!(!visible[&set.id].contains(&"T".to_string()));
}

#[test]
fn a_variable_defined_inside_a_loop_stays_visible_after_it() {
    assert!(issues(
        &registry(),
        Vec::new(),
        vec![simple_loop("2", vec![set_step("N", "1")]), using("N")]
    )
    .is_empty());
}

#[test]
fn an_invalid_name_a_dollar_shorthand_included_is_a_static_error() {
    let registry = registry();
    assert!(issues(&registry, Vec::new(), vec![set_step("1x", "1")])
        .iter()
        .any(|issue| !issue.warning && issue.message.contains("Nom de variable invalide")));
    assert!(
        issues(&registry, vec![Variable::new("N", "1")], vec![set_step("$N", "1")])
            .iter()
            .any(|issue| !issue.warning && issue.message.contains("Nom de variable invalide"))
    );
}

#[test]
fn an_invalid_expression_or_an_undefined_variable_is_reported() {
    let registry = registry();
    assert!(issues(&registry, Vec::new(), vec![set_step("X", "1 +")])
        .iter()
        .any(|issue| issue.message.contains("Expression invalide")));
    assert!(issues(&registry, Vec::new(), vec![set_step("X", "$ABSENT")])
        .iter()
        .any(|issue| issue.message.contains("ABSENT")));
}

#[test]
fn both_the_variable_and_the_expression_are_required() {
    assert_eq!(
        issues(&registry(), Vec::new(), vec![step("set")])
            .iter()
            .filter(|issue| issue.message.contains("obligatoire"))
            .count(),
        2
    );
}
