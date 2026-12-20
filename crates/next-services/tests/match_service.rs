//! `match` / `case`: the real engine, the real validator, stand-in services to watch what runs.
//!
//! Ported from `MatchServiceTest.kt`.

mod common;

use std::sync::{Arc, Mutex};

use common::{activity_with, engine_of, fixed_clock, Events};
use next_core::engine::{ActivityValidator, ExecutionEvent};
use next_core::model::{SampleActivities, ServiceCall, StepTree, Variable};
use next_core::registry::ServiceRegistry;
use next_core::service::{NextError, NextService, ParamSpec};
use next_core::testutil::{case_step, loop_step, match_step, set_step, step, ScriptedService};
use next_services::{CaseService, ConditionService, LoopService, MatchService, SetService};

/// Everything that ran, in order.
type Trace = Arc<Mutex<Vec<String>>>;

/// The stand-in services, the trace of what ran, and what `speaker` said.
fn services() -> (Vec<Arc<dyn NextService>>, Trace, Trace) {
    let trace: Trace = Arc::new(Mutex::new(Vec::new()));
    let spoken: Trace = Arc::new(Mutex::new(Vec::new()));

    let say_trace = Arc::clone(&trace);
    let say = ScriptedService::new("say").acting(move |_, params| {
        say_trace.lock().expect("trace").push(params.string("p")?.to_string());
        Ok(None)
    });

    let peek_trace = Arc::clone(&trace);
    let peek = ScriptedService::new("peek").acting(move |context, _| {
        let value = context
            .variables
            .get("MATCH")
            .cloned()
            .unwrap_or_else(|| "null".to_string());
        peek_trace.lock().expect("trace").push(format!("MATCH={value}"));
        Ok(None)
    });

    let boom = ScriptedService::new("boom").acting(|_, _| Err(NextError::invalid_parameter("x", "kaboom")));

    let said = Arc::clone(&spoken);
    let speaker = ScriptedService::new("speaker")
        .with_parameters(vec![ParamSpec::new("text", "")])
        .acting(move |_, params| {
            said.lock().expect("spoken").push(params.string("text")?.to_string());
            Ok(None)
        });

    (
        vec![
            Arc::new(MatchService::new(fixed_clock())),
            Arc::new(CaseService::new(fixed_clock())),
            Arc::new(SetService::new(fixed_clock())),
            Arc::new(LoopService),
            Arc::new(ConditionService::new(fixed_clock())),
            Arc::new(say),
            Arc::new(peek),
            Arc::new(boom),
            Arc::new(speaker),
        ],
        trace,
        spoken,
    )
}

fn registry() -> ServiceRegistry {
    ServiceRegistry::new(services().0)
}

fn say(text: &str) -> ServiceCall {
    ServiceCall::new("say").with_param("p", text)
}

fn peek() -> ServiceCall {
    ServiceCall::new("peek")
}

/// A case whose block says `text`.
fn branch(operator: Option<&str>, operands: Option<&str>, text: &str) -> ServiceCall {
    case_step(operator, operands, vec![say(text)], None, false)
}

/// The same, with an explicit `breakAfter`.
fn branch_break(operator: Option<&str>, operands: Option<&str>, text: &str, break_after: bool) -> ServiceCall {
    case_step(operator, operands, vec![say(text)], Some(break_after), false)
}

/// The same, negated.
fn branch_not(operator: Option<&str>, operands: Option<&str>, text: &str) -> ServiceCall {
    case_step(operator, operands, vec![say(text)], None, true)
}

/// Runs `steps` and returns the events, the trace and what was spoken.
async fn run(variables: Vec<Variable>, steps: Vec<ServiceCall>) -> (Events, Vec<String>, Vec<String>) {
    let (services, trace, spoken) = services();
    let engine = engine_of(services, fixed_clock());
    let events = Events::of(&engine, activity_with(variables, steps), None).await;
    let traced = trace.lock().expect("trace").clone();
    let said = spoken.lock().expect("spoken").clone();
    (events, traced, said)
}

/// Runs `match($V)` with V = `value` and answers what ran.
async fn trace_for(value: &str, cases: Vec<ServiceCall>, default: Vec<ServiceCall>) -> Vec<String> {
    let (_, trace, _) = run(
        vec![Variable::new("V", value)],
        vec![match_step(Some("$V"), cases, default)],
    )
    .await;
    trace
}

fn nothing() -> Vec<String> {
    Vec::new()
}

/// The validator's messages, warnings included.
fn issues(variables: Vec<Variable>, steps: Vec<ServiceCall>) -> Vec<next_core::engine::ValidationIssue> {
    ActivityValidator::validate(&activity_with(variables, steps), &registry())
}

/// Only the blocking messages.
fn errors(variables: Vec<Variable>, steps: Vec<ServiceCall>) -> Vec<String> {
    issues(variables, steps)
        .into_iter()
        .filter(|issue| !issue.warning)
        .map(|issue| issue.message)
        .collect()
}

// --- Comparisons --------------------------------------------------------------------------------

#[tokio::test]
async fn the_first_case_that_matches_runs_then_it_stops() {
    assert_eq!(
        trace_for(
            "2",
            vec![
                branch(Some("=="), Some("1"), "one"),
                branch(Some("=="), Some("2"), "two"),
                branch(Some("=="), Some("2"), "two-bis"),
            ],
            Vec::new()
        )
        .await,
        vec!["two".to_string()]
    );
}

#[tokio::test]
async fn the_default_operator_is_equals() {
    assert_eq!(
        trace_for("a", vec![branch(None, Some("\"a\""), "hit")], Vec::new()).await,
        vec!["hit".to_string()]
    );
}

#[tokio::test]
async fn forgiving_equality_5_as_a_number_or_as_text() {
    assert_eq!(
        trace_for("5", vec![branch(Some("=="), Some("5"), "n")], Vec::new()).await,
        vec!["n".to_string()]
    );
    assert_eq!(
        trace_for("5", vec![branch(Some("=="), Some("\"5\""), "t")], Vec::new()).await,
        vec!["t".to_string()]
    );
    assert_eq!(
        trace_for("5.0", vec![branch(Some("=="), Some("5"), "n")], Vec::new()).await,
        vec!["n".to_string()]
    );
    assert_eq!(
        trace_for(
            "abc",
            vec![branch(Some("=="), Some("\"ABC\""), "case-sensitive")],
            Vec::new()
        )
        .await,
        nothing()
    );
}

#[tokio::test]
async fn not_equal_to() {
    assert_eq!(
        trace_for("a", vec![branch(Some("!="), Some("\"b\""), "x")], Vec::new()).await,
        vec!["x".to_string()]
    );
    assert_eq!(
        trace_for("a", vec![branch(Some("!="), Some("\"a\""), "x")], Vec::new()).await,
        nothing()
    );
}

#[tokio::test]
async fn if_else_if_else_with_thresholds() {
    let chain = || vec![branch(Some(">="), Some("90"), "A"), branch(Some(">="), Some("50"), "B")];
    let otherwise = || vec![say("C")];

    assert_eq!(trace_for("95", chain(), otherwise()).await, vec!["A".to_string()]);
    assert_eq!(trace_for("90", chain(), otherwise()).await, vec!["A".to_string()]);
    assert_eq!(trace_for("60", chain(), otherwise()).await, vec!["B".to_string()]);
    assert_eq!(trace_for("10", chain(), otherwise()).await, vec!["C".to_string()]);
}

#[tokio::test]
async fn strictly_less_and_strictly_greater() {
    assert_eq!(
        trace_for("3", vec![branch(Some("<"), Some("5"), "lt")], Vec::new()).await,
        vec!["lt".to_string()]
    );
    assert_eq!(
        trace_for("5", vec![branch(Some("<"), Some("5"), "lt")], Vec::new()).await,
        nothing()
    );
    assert_eq!(
        trace_for("5", vec![branch(Some("<="), Some("5"), "le")], Vec::new()).await,
        vec!["le".to_string()]
    );
    assert_eq!(
        trace_for("5", vec![branch(Some(">"), Some("5"), "gt")], Vec::new()).await,
        nothing()
    );
}

#[tokio::test]
async fn between_includes_its_bounds() {
    let case = || vec![branch(Some("between"), Some("1, 3"), "in")];

    assert_eq!(trace_for("0", case(), Vec::new()).await, nothing());
    assert_eq!(trace_for("1", case(), Vec::new()).await, vec!["in".to_string()]);
    assert_eq!(trace_for("2", case(), Vec::new()).await, vec!["in".to_string()]);
    assert_eq!(trace_for("3", case(), Vec::new()).await, vec!["in".to_string()]);
    assert_eq!(trace_for("4", case(), Vec::new()).await, nothing());
    assert_eq!(
        trace_for(
            "b",
            vec![branch(Some("between"), Some("\"a\", \"c\""), "in")],
            Vec::new()
        )
        .await,
        vec!["in".to_string()],
        "ordre alphabétique"
    );
}

#[tokio::test]
async fn in_one_of_the_values_and_negate_for_none_of_them() {
    let one_of = || vec![branch(Some("in"), Some("\"a\", \"b\""), "hit")];
    let none = || vec![branch_not(Some("in"), Some("\"a\", \"b\""), "other")];

    assert_eq!(trace_for("b", one_of(), Vec::new()).await, vec!["hit".to_string()]);
    assert_eq!(trace_for("z", one_of(), Vec::new()).await, nothing());
    assert_eq!(trace_for("z", none(), Vec::new()).await, vec!["other".to_string()]);
    assert_eq!(trace_for("a", none(), Vec::new()).await, nothing());
}

#[tokio::test]
async fn operands_a_variable_a_computation_and_another_variables_value() {
    let (_, trace, _) = run(
        vec![Variable::new("V", "20"), Variable::new("LIMIT", "10")],
        vec![match_step(
            Some("$V"),
            vec![branch(Some("=="), Some("$LIMIT * 2"), "double")],
            Vec::new(),
        )],
    )
    .await;
    assert_eq!(trace, vec!["double".to_string()]);

    let (_, trace, _) = run(
        vec![Variable::new("V", "x"), Variable::new("OTHER", "x")],
        vec![match_step(
            Some("$V"),
            vec![branch(Some("=="), Some("$OTHER"), "same")],
            Vec::new(),
        )],
    )
    .await;
    assert_eq!(trace, vec!["same".to_string()]);
}

#[tokio::test]
async fn the_subject_may_be_an_expression() {
    let (_, trace, _) = run(
        vec![Variable::new("V", "STOP")],
        vec![match_step(
            Some("lower($V)"),
            vec![branch(Some("=="), Some("\"stop\""), "stopped")],
            Vec::new(),
        )],
    )
    .await;
    assert_eq!(trace, vec!["stopped".to_string()]);

    let (_, trace, _) = run(
        vec![Variable::new("A", "3"), Variable::new("B", "4")],
        vec![match_step(
            Some("$A + $B"),
            vec![branch(Some("=="), Some("7"), "seven")],
            Vec::new(),
        )],
    )
    .await;
    assert_eq!(trace, vec!["seven".to_string()]);
}

#[tokio::test]
async fn the_text_operators() {
    let v = "hello world";

    assert_eq!(
        trace_for(v, vec![branch(Some("contains"), Some("\"lo wo\""), "y")], Vec::new()).await,
        vec!["y".to_string()]
    );
    assert_eq!(
        trace_for(v, vec![branch(Some("contains"), Some("\"xyz\""), "y")], Vec::new()).await,
        nothing()
    );
    assert_eq!(
        trace_for(v, vec![branch(Some("startsWith"), Some("\"hello\""), "y")], Vec::new()).await,
        vec!["y".to_string()]
    );
    assert_eq!(
        trace_for(v, vec![branch(Some("startsWith"), Some("\"world\""), "y")], Vec::new()).await,
        nothing()
    );
    assert_eq!(
        trace_for(v, vec![branch(Some("endsWith"), Some("\"world\""), "y")], Vec::new()).await,
        vec!["y".to_string()]
    );
    assert_eq!(
        trace_for(v, vec![branch(Some("matches"), Some("\"h.*d\""), "y")], Vec::new()).await,
        vec!["y".to_string()]
    );
    assert_eq!(
        trace_for(v, vec![branch(Some("matches"), Some("\"hello\""), "y")], Vec::new()).await,
        nothing(),
        "tout le texte"
    );
    assert_eq!(
        trace_for(
            "ref-42",
            vec![branch(Some("matches"), Some("\"ref-[0-9]+\""), "y")],
            Vec::new()
        )
        .await,
        vec!["y".to_string()]
    );
}

#[tokio::test]
async fn is_empty_blank_or_spaces_and_its_opposite() {
    assert_eq!(
        trace_for("", vec![branch(Some("isEmpty"), None, "empty")], Vec::new()).await,
        vec!["empty".to_string()]
    );
    assert_eq!(
        trace_for("   ", vec![branch(Some("isEmpty"), None, "empty")], Vec::new()).await,
        vec!["empty".to_string()]
    );
    assert_eq!(
        trace_for("x", vec![branch(Some("isEmpty"), None, "empty")], Vec::new()).await,
        nothing()
    );
    assert_eq!(
        trace_for("x", vec![branch_not(Some("isEmpty"), None, "filled")], Vec::new()).await,
        vec!["filled".to_string()]
    );
}

#[tokio::test]
async fn a_free_expression_if_else_if_with_no_compared_value() {
    async fn go(a: &str, b: &str) -> Vec<String> {
        let (_, trace, _) = run(
            vec![Variable::new("A", a), Variable::new("B", b)],
            vec![match_step(
                None,
                vec![
                    branch(Some("expression"), Some("$A > 3 && $B < 2"), "both"),
                    branch(Some("expression"), Some("$A > 3"), "a-only"),
                ],
                vec![say("neither")],
            )],
        )
        .await;
        trace
    }

    assert_eq!(go("5", "1").await, vec!["both".to_string()]);
    assert_eq!(go("5", "9").await, vec!["a-only".to_string()]);
    assert_eq!(go("1", "9").await, vec!["neither".to_string()]);
}

// --- break / carry on ------------------------------------------------------------------------------

#[tokio::test]
async fn break_false_the_later_cases_are_evaluated_too() {
    let cases = vec![
        branch_break(Some("=="), Some("5"), "a", false),
        // break by default: it cuts here.
        branch(Some(">="), Some("1"), "b"),
        branch(Some(">"), Some("0"), "c"),
    ];

    assert_eq!(
        trace_for("5", cases, Vec::new()).await,
        vec!["a".to_string(), "b".to_string()]
    );
}

#[tokio::test]
async fn an_explicit_break_and_the_default_one_are_the_same() {
    assert_eq!(
        trace_for(
            "1",
            vec![
                branch_break(Some("=="), Some("1"), "a", true),
                branch(Some("=="), Some("1"), "b"),
            ],
            Vec::new()
        )
        .await,
        vec!["a".to_string()]
    );
    assert_eq!(
        trace_for(
            "1",
            vec![branch(Some("=="), Some("1"), "a"), branch(Some("=="), Some("1"), "b"),],
            Vec::new()
        )
        .await,
        vec!["a".to_string()]
    );
}

#[tokio::test]
async fn a_case_that_does_not_match_never_cuts_the_rest() {
    assert_eq!(
        trace_for(
            "2",
            vec![
                branch_break(Some("=="), Some("1"), "a", true),
                branch(Some("=="), Some("2"), "b"),
            ],
            Vec::new()
        )
        .await,
        vec!["b".to_string()]
    );
}

#[tokio::test]
async fn with_every_case_carrying_on_each_one_that_matches_runs() {
    let cases = vec![
        branch_break(Some(">"), Some("0"), "positive", false),
        branch_break(Some("expression"), Some("$MATCH % 2 == 0"), "even", false),
        branch_break(Some(">"), Some("100"), "huge", false),
    ];

    assert_eq!(
        trace_for("4", cases, Vec::new()).await,
        vec!["positive".to_string(), "even".to_string()]
    );
}

#[tokio::test]
async fn the_later_cases_see_the_variables_the_earlier_blocks_changed() {
    let (_, trace, _) = run(
        vec![Variable::new("V", "1")],
        vec![match_step(
            Some("$V"),
            vec![
                case_step(Some("=="), Some("1"), vec![set_step("FLAG", "1")], Some(false), false),
                branch(Some("expression"), Some("$FLAG == 1"), "flag seen"),
            ],
            Vec::new(),
        )],
    )
    .await;

    assert_eq!(trace, vec!["flag seen".to_string()]);
}

#[tokio::test]
async fn the_compared_value_is_frozen() {
    let (_, trace, _) = run(
        vec![Variable::new("V", "1")],
        vec![match_step(
            Some("$V"),
            vec![
                case_step(
                    Some("=="),
                    Some("1"),
                    vec![set_step("V", "2"), say("first")],
                    Some(false),
                    false,
                ),
                branch(Some("=="), Some("1"), "second"),
            ],
            Vec::new(),
        )],
    )
    .await;

    assert_eq!(trace, vec!["first".to_string(), "second".to_string()]);
}

// --- "Sinon" ------------------------------------------------------------------------------------------

#[tokio::test]
async fn the_default_runs_when_no_case_matches() {
    assert_eq!(
        trace_for("9", vec![branch(Some("=="), Some("1"), "a")], vec![say("else")]).await,
        vec!["else".to_string()]
    );
}

#[tokio::test]
async fn the_default_does_not_run_when_a_case_matched_even_carrying_on() {
    assert_eq!(
        trace_for(
            "1",
            vec![branch_break(Some("=="), Some("1"), "a", false)],
            vec![say("else")]
        )
        .await,
        vec!["a".to_string()]
    );
    assert_eq!(
        trace_for("1", vec![branch(Some("=="), Some("1"), "a")], vec![say("else")]).await,
        vec!["a".to_string()]
    );
}

#[tokio::test]
async fn a_matching_case_with_an_empty_block_still_counts_as_matching() {
    assert_eq!(
        trace_for(
            "1",
            vec![case_step(Some("=="), Some("1"), Vec::new(), None, false)],
            vec![say("else")]
        )
        .await,
        nothing()
    );
}

#[tokio::test]
async fn a_match_with_no_case_runs_the_default() {
    assert_eq!(
        trace_for("1", Vec::new(), vec![say("else")]).await,
        vec!["else".to_string()]
    );
}

// --- Output and events -------------------------------------------------------------------------------

#[tokio::test]
async fn the_output_lists_the_cases_that_ran_default_or_none() {
    let one = match_step(
        Some("$V"),
        vec![branch(Some("=="), Some("1"), "a"), branch(Some("=="), Some("2"), "b")],
        Vec::new(),
    );
    let (events, _, _) = run(vec![Variable::new("V", "2")], vec![one.clone()]).await;
    assert_eq!(events.output_of(&one.id), Some("2".to_string()));

    let several = match_step(
        Some("$V"),
        vec![
            branch_break(Some(">"), Some("0"), "a", false),
            branch(Some("=="), Some("9"), "b"),
            branch(Some(">"), Some("5"), "c"),
        ],
        Vec::new(),
    );
    let (events, _, _) = run(vec![Variable::new("V", "7")], vec![several.clone()]).await;
    assert_eq!(events.output_of(&several.id), Some("1,3".to_string()));

    let with_default = match_step(Some("$V"), vec![branch(Some("=="), Some("1"), "a")], vec![say("d")]);
    let (events, _, _) = run(vec![Variable::new("V", "7")], vec![with_default.clone()]).await;
    assert_eq!(events.output_of(&with_default.id), Some("default".to_string()));

    let nothing_ran = match_step(Some("$V"), vec![branch(Some("=="), Some("1"), "a")], Vec::new());
    let (events, _, _) = run(vec![Variable::new("V", "7")], vec![nothing_ran.clone()]).await;
    assert_eq!(events.output_of(&nothing_ran.id), Some("none".to_string()));
}

#[tokio::test]
async fn after_a_break_the_remaining_cases_are_not_even_evaluated() {
    let matching = match_step(
        Some("$V"),
        vec![
            branch(Some("=="), Some("1"), "a"),
            branch(Some("=="), Some("1"), "b"),
            branch(Some("=="), Some("1"), "c"),
        ],
        Vec::new(),
    );
    let case_ids: Vec<String> = matching.slots["cases"].iter().map(|case| case.id.clone()).collect();

    let (events, _, _) = run(vec![Variable::new("V", "1")], vec![matching]).await;

    assert_eq!(
        events
            .0
            .iter()
            .filter(|event| matches!(event, ExecutionEvent::StepStarted { service_id, .. } if service_id == "case"))
            .count(),
        1
    );
    let outputs: Vec<Option<String>> = events
        .0
        .iter()
        .filter_map(|event| match event {
            ExecutionEvent::StepSucceeded { step_id, output } if case_ids.contains(step_id) => Some(output.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(outputs, vec![Some("break".to_string())]);
}

#[tokio::test]
async fn each_evaluated_case_reports_skipped_matched_or_break() {
    let cases = vec![
        branch(Some("=="), Some("9"), "a"),
        branch_break(Some(">"), Some("0"), "b", false),
        branch(Some(">"), Some("1"), "c"),
    ];
    let case_ids: Vec<String> = cases.iter().map(|case| case.id.clone()).collect();

    let (events, _, _) = run(
        vec![Variable::new("V", "5")],
        vec![match_step(Some("$V"), cases, Vec::new())],
    )
    .await;

    let outputs: Vec<Option<String>> = events
        .0
        .iter()
        .filter_map(|event| match event {
            ExecutionEvent::StepSucceeded { step_id, output } if case_ids.contains(step_id) => Some(output.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        outputs,
        vec![
            Some("skipped".to_string()),
            Some("matched".to_string()),
            Some("break".to_string())
        ]
    );
}

#[tokio::test]
async fn started_counts_the_cases_and_their_blocks() {
    let (events, _, _) = run(
        vec![Variable::new("V", "1")],
        vec![match_step(
            Some("$V"),
            vec![branch(Some("=="), Some("1"), "a"), branch(Some("=="), Some("2"), "b")],
            vec![say("d")],
        )],
    )
    .await;

    // match + 2 cases + 2 say + 1 say (Sinon)
    assert_eq!(
        events.0.first(),
        Some(&ExecutionEvent::Started {
            total_steps: 1 + 2 + 2 + 1
        })
    );
}

// --- $MATCH ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn match_holds_the_compared_value_in_the_blocks_and_in_the_default_then_goes_away() {
    let (_, trace, _) = run(
        vec![Variable::new("V", "1")],
        vec![
            match_step(
                Some("$V"),
                vec![
                    case_step(Some("=="), Some("1"), vec![peek()], Some(false), false),
                    case_step(Some("=="), Some("2"), vec![peek()], None, false),
                ],
                vec![peek()],
            ),
            peek(),
        ],
    )
    .await;
    assert_eq!(trace, vec!["MATCH=1".to_string(), "MATCH=null".to_string()]);

    let (_, trace, _) = run(
        vec![Variable::new("V", "7")],
        vec![match_step(
            Some("$V"),
            vec![case_step(Some("=="), Some("1"), vec![peek()], None, false)],
            vec![peek()],
        )],
    )
    .await;
    assert_eq!(
        trace,
        vec!["MATCH=7".to_string()],
        "Sinon voit aussi la valeur comparée"
    );
}

#[tokio::test]
async fn match_shadows_then_restores_a_namesake_global() {
    let (_, trace, _) = run(
        vec![Variable::new("V", "1"), Variable::new("MATCH", "orig")],
        vec![
            match_step(
                Some("$V"),
                vec![case_step(Some("=="), Some("1"), vec![peek()], None, false)],
                Vec::new(),
            ),
            peek(),
        ],
    )
    .await;

    assert_eq!(trace, vec!["MATCH=1".to_string(), "MATCH=orig".to_string()]);
}

#[tokio::test]
async fn two_nested_matches_each_see_their_own_value() {
    let inner = match_step(
        Some("\"inner\""),
        vec![case_step(Some("=="), Some("\"inner\""), vec![peek()], None, false)],
        Vec::new(),
    );
    let (_, trace, _) = run(
        Vec::new(),
        vec![match_step(
            Some("\"outer\""),
            vec![
                case_step(
                    Some("=="),
                    Some("\"outer\""),
                    vec![peek(), inner, peek()],
                    Some(false),
                    false,
                ),
                case_step(Some("=="), Some("\"outer\""), vec![peek()], None, false),
            ],
            Vec::new(),
        )],
    )
    .await;

    assert_eq!(
        trace,
        vec![
            "MATCH=outer".to_string(),
            "MATCH=inner".to_string(),
            "MATCH=outer".to_string(),
            "MATCH=outer".to_string()
        ]
    );
}

#[tokio::test]
async fn a_match_inside_a_loop_is_evaluated_again_every_round() {
    let (_, trace, _) = run(
        Vec::new(),
        vec![loop_step(
            Some("4"),
            Some("I"),
            false,
            None,
            vec![match_step(
                Some("$I"),
                vec![
                    branch(Some("=="), Some("1"), "one"),
                    branch(Some("in"), Some("2, 3"), "mid"),
                ],
                vec![say("other")],
            )],
            Vec::new(),
        )],
    )
    .await;

    assert_eq!(
        trace,
        vec![
            "one".to_string(),
            "mid".to_string(),
            "mid".to_string(),
            "other".to_string()
        ]
    );
}

// --- Run-time errors ----------------------------------------------------------------------------------------

#[tokio::test]
async fn a_blocks_failure_cascades_up_the_case_then_the_match() {
    let (events, trace, _) = run(
        vec![Variable::new("V", "1")],
        vec![
            match_step(
                Some("$V"),
                vec![case_step(Some("=="), Some("1"), vec![step("boom")], None, false)],
                Vec::new(),
            ),
            say("after"),
        ],
    )
    .await;

    assert_eq!(
        events
            .failures()
            .iter()
            .map(|(_, _, nested, _)| *nested)
            .collect::<Vec<bool>>(),
        vec![false, true, true],
        "la feuille, le case, le match"
    );
    assert!(events.finished_with(false));
    assert!(trace.is_empty(), "« after » n'a pas tourné");
}

#[tokio::test]
async fn an_unknown_operator() {
    let (events, _, _) = run(
        vec![Variable::new("V", "1")],
        vec![match_step(
            Some("$V"),
            vec![branch(Some("~="), Some("1"), "x")],
            Vec::new(),
        )],
    )
    .await;

    let error = events.failure();
    assert!(matches!(error, NextError::InvalidParameter { .. }));
    assert!(error.to_string().contains("valeur autorisée"), "{error}");
}

#[tokio::test]
async fn the_wrong_number_of_operands() {
    let (events, _, _) = run(
        vec![Variable::new("V", "1")],
        vec![match_step(
            Some("$V"),
            vec![branch(Some("between"), Some("1"), "x")],
            Vec::new(),
        )],
    )
    .await;
    assert!(
        events.failure().to_string().contains("attend 2"),
        "{}",
        events.failure()
    );

    let (events, _, _) = run(
        vec![Variable::new("V", "1")],
        vec![match_step(
            Some("$V"),
            vec![branch(Some("isEmpty"), Some("1"), "x")],
            Vec::new(),
        )],
    )
    .await;
    assert!(
        events.failure().to_string().contains("aucune valeur"),
        "{}",
        events.failure()
    );
}

#[tokio::test]
async fn an_operand_with_expression_that_does_not_compare_anything() {
    let (events, _, _) = run(
        Vec::new(),
        vec![match_step(
            None,
            vec![branch(Some("expression"), Some("1 + 2"), "x")],
            Vec::new(),
        )],
    )
    .await;

    let error = events.failure();
    assert!(matches!(error, NextError::InvalidParameter { .. }));
    assert!(error.to_string().contains("vrai ou faux"), "{error}");
}

#[tokio::test]
async fn invalid_syntax_in_the_operands_or_in_the_subject() {
    let (events, _, _) = run(
        vec![Variable::new("V", "1")],
        vec![match_step(
            Some("$V"),
            vec![branch(Some("=="), Some("1 +"), "x")],
            Vec::new(),
        )],
    )
    .await;
    assert!(matches!(events.failure(), NextError::InvalidParameter { .. }));

    let (events, _, _) = run(
        Vec::new(),
        vec![match_step(
            Some("1 +"),
            vec![branch(Some("=="), Some("1"), "x")],
            Vec::new(),
        )],
    )
    .await;
    assert!(matches!(events.failure(), NextError::InvalidParameter { .. }));
}

#[tokio::test]
async fn an_undefined_variable_in_the_subject_or_in_an_operand() {
    let (events, _, _) = run(
        Vec::new(),
        vec![match_step(
            Some("$ABSENT"),
            vec![branch(Some("=="), Some("1"), "x")],
            Vec::new(),
        )],
    )
    .await;
    assert!(matches!(events.failure(), NextError::UnresolvedVariable(_)));

    let (events, _, _) = run(
        vec![Variable::new("V", "1")],
        vec![match_step(
            Some("$V"),
            vec![branch(Some("=="), Some("$ABSENT"), "x")],
            Vec::new(),
        )],
    )
    .await;
    assert!(matches!(events.failure(), NextError::UnresolvedVariable(_)));
}

#[tokio::test]
async fn a_case_outside_a_match_fails_clearly() {
    let (events, _, _) = run(Vec::new(), vec![branch(Some("=="), Some("1"), "x")]).await;

    let error = events.failure();
    assert!(matches!(error, NextError::ServiceUnavailable(_)));
    assert!(error.to_string().contains("doit être placé"), "{error}");
}

#[tokio::test]
async fn another_service_inside_cases_fails_it_bypasses_the_validation() {
    let (events, _, _) = run(
        vec![Variable::new("V", "1")],
        vec![match_step(Some("$V"), vec![say("intrus")], Vec::new())],
    )
    .await;

    let error = events.failure();
    assert!(matches!(error, NextError::InvalidParameter { .. }));
    assert!(error.to_string().contains("Case"), "{error}");
}

// --- Static validation ----------------------------------------------------------------------------------------

#[test]
fn a_valid_match_raises_nothing() {
    let matching = match_step(
        Some("$V"),
        vec![
            branch(Some("=="), Some("1"), "a"),
            branch(Some("between"), Some("2, 5"), "b"),
            branch(Some("in"), Some("\"x\", \"y\""), "c"),
        ],
        vec![say("d")],
    );

    let messages: Vec<String> = issues(vec![Variable::new("V", "1")], vec![matching])
        .into_iter()
        .map(|issue| issue.message)
        .collect();
    assert_eq!(messages, Vec::<String>::new());
}

#[test]
fn match_is_visible_in_the_cases_their_blocks_and_the_default_not_after() {
    let uses_match = ServiceCall::new("say").with_param("p", "$MATCH");
    let inside = match_step(
        Some("$V"),
        vec![
            case_step(
                Some("expression"),
                Some("$MATCH > 3"),
                vec![uses_match.clone()],
                None,
                false,
            ),
            case_step(Some("=="), Some("$MATCH + 1"), vec![uses_match.clone()], None, false),
        ],
        vec![uses_match.clone()],
    );

    assert_eq!(
        errors(vec![Variable::new("V", "1")], vec![inside.clone()]),
        Vec::<String>::new()
    );
    assert!(errors(vec![Variable::new("V", "1")], vec![inside, uses_match])
        .iter()
        .any(|message| message.contains("$MATCH")));
}

#[test]
fn a_match_with_no_case_is_a_warning_not_an_error() {
    let found = issues(
        vec![Variable::new("V", "1")],
        vec![match_step(Some("$V"), Vec::new(), vec![say("d")])],
    );

    assert!(found
        .iter()
        .any(|issue| issue.warning && issue.message.contains("aucun case")));
    assert!(found.iter().all(|issue| issue.warning));
}

#[test]
fn the_compared_value_is_required_except_with_the_expression_operator() {
    assert!(errors(
        Vec::new(),
        vec![match_step(None, vec![branch(Some("=="), Some("1"), "a")], Vec::new())]
    )
    .iter()
    .any(|message| message.contains("subject")));
    assert!(
        errors(
            Vec::new(),
            vec![match_step(None, vec![branch(None, Some("1"), "a")], Vec::new())]
        )
        .iter()
        .any(|message| message.contains("subject")),
        "opérateur par défaut =="
    );
    assert_eq!(
        errors(
            Vec::new(),
            vec![match_step(
                None,
                vec![branch(Some("expression"), Some("1 < 2"), "a")],
                Vec::new()
            )]
        ),
        Vec::<String>::new()
    );
}

#[test]
fn only_cases_are_allowed_inside_cases() {
    assert!(
        errors(Vec::new(), vec![match_step(Some("1"), vec![say("intrus")], Vec::new())])
            .iter()
            .any(|message| message.contains("ne peut contenir que des steps"))
    );
}

#[test]
fn the_operands_arity_syntax_variables_regex_and_operator() {
    let errs = |case: ServiceCall| {
        errors(
            vec![Variable::new("V", "1")],
            vec![match_step(Some("$V"), vec![case], Vec::new())],
        )
    };
    let has = |messages: Vec<String>, needle: &str| {
        assert!(
            messages.iter().any(|message| message.contains(needle)),
            "« {needle} » absent de {messages:?}"
        );
    };

    has(errs(branch(Some("between"), Some("1"), "x")), "attend 2");
    has(errs(branch(Some("=="), None, "x")), "attend 1");
    has(errs(branch(Some("=="), Some("1, 2"), "x")), "attend 1");
    has(errs(branch(Some("isEmpty"), Some("1"), "x")), "aucune valeur");
    has(errs(branch(Some("in"), Some("1, "), "x")), "Expression invalide");
    has(errs(branch(Some("=="), Some("$ABSENT"), "x")), "ABSENT");
    has(
        errs(branch(Some("matches"), Some("\"[\""), "x")),
        "Expression régulière invalide",
    );
    has(
        errs(branch(Some("~="), Some("1"), "x")),
        "Valeur invalide pour operator",
    );
    assert_eq!(errs(branch(Some("in"), Some("1, 2, $V"), "x")), Vec::<String>::new());
    assert_eq!(
        errs(branch(Some("matches"), Some("\"[0-9]+\""), "x")),
        Vec::<String>::new()
    );
}

// --- The editor: where a Case may go ---------------------------------------------------------------------------

#[test]
fn case_is_a_child_service_and_match_a_standalone_one() {
    assert!(!CaseService::new(fixed_clock()).standalone());
    assert!(MatchService::new(fixed_clock()).standalone());
    assert_eq!(
        MatchService::new(fixed_clock())
            .slots()
            .into_iter()
            .find(|slot| slot.name == "cases")
            .expect("l'emplacement « Cases »")
            .accepts,
        Some(vec!["case".to_string()])
    );
}

#[test]
fn moving_a_service_cases_only_takes_cases_and_a_case_may_go_nowhere_else() {
    let case_a = branch(Some("=="), Some("1"), "a");
    let case_b = branch(Some("=="), Some("2"), "b");
    let plain = say("plain");
    let m1 = match_step(Some("$V"), vec![case_a.clone()], vec![say("d1")]);
    let m2 = match_step(Some("$V"), vec![case_b], vec![say("d2")]);
    let tree = vec![plain.clone(), m1.clone(), m2.clone()];

    let registry = registry();
    let slots_of = |id: &str| registry.find(id).map(|service| service.slots()).unwrap_or_default();
    let standalone = |id: &str| registry.find(id).map(|service| service.standalone()).unwrap_or(true);
    let name_of = |id: &str| id.to_string();
    let targets = |moved: &ServiceCall| -> Vec<(Option<String>, Option<String>)> {
        StepTree::move_targets(&tree, &moved.id, &slots_of, &standalone, &name_of)
            .into_iter()
            .map(|target| (target.parent_id, target.slot))
            .collect()
    };

    let for_plain = targets(&plain);
    assert!(!for_plain.contains(&(None, None)), "déjà à la racine");
    assert!(for_plain.contains(&(Some(m1.id.clone()), Some("default".to_string()))));
    assert!(for_plain.contains(&(Some(m2.id.clone()), Some("default".to_string()))));
    assert!(
        !for_plain.iter().any(|(_, slot)| slot.as_deref() == Some("cases")),
        "jamais dans « Cases »"
    );

    let for_case = targets(&case_a);
    assert!(
        !for_case.iter().any(|(parent, _)| parent.is_none()),
        "jamais à la racine"
    );
    assert_eq!(
        for_case
            .iter()
            .filter(|(_, slot)| slot.as_deref() == Some("cases"))
            .cloned()
            .collect::<Vec<(Option<String>, Option<String>)>>(),
        vec![(Some(m2.id.clone()), Some("cases".to_string()))],
        "seulement un autre match"
    );
    assert!(!for_case.iter().any(|(_, slot)| slot.as_deref() == Some("default")));
}

// --- The demo the application ships ----------------------------------------------------------------------------

#[tokio::test]
async fn the_set_and_match_demo_is_valid_and_runs_as_announced() {
    let demo = SampleActivities::match_demo();
    let demo = demo.first().expect("une activité").clone();
    assert!(ActivityValidator::validate(&demo, &registry()).is_empty());

    let (services, _, spoken) = services();
    let engine = engine_of(services, fixed_clock());
    let events = Events::of(&engine, demo, None).await;

    assert!(events.ok());
    assert_eq!(
        spoken.lock().expect("spoken").clone(),
        vec![
            "First".to_string(),
            "Two or three".to_string(),
            "Two or three".to_string(),
            "Even number".to_string(),
            "Something else: 5".to_string(),
            "Total is 15".to_string(),
        ]
    );
}
