//! Static scope of the variables and validation of the blocks: what the editor shows before anything
//! runs at all.
//!
//! Ported from `ScopeValidationTest.kt`.

mod common;

use std::sync::Arc;

use common::{fixed_clock, issues};
use next_core::bi::recorded_variables;
use next_core::engine::ScopeWalker;
use next_core::model::{Activity, SampleActivities, ServiceCall, Variable};
use next_core::registry::ServiceRegistry;
use next_core::service::{NextService, ParamSpec};
use next_core::testutil::{condition_step, loop_step, simple_loop, step, ScriptedService};
use next_services::{
    CaseService, ConditionService, LoopService, MatchService, SetService, SpeakerService, WaitService,
};

fn registry() -> ServiceRegistry {
    ServiceRegistry::new(vec![
        Arc::new(LoopService) as Arc<dyn NextService>,
        Arc::new(ConditionService::new(fixed_clock())),
        Arc::new(ScriptedService::new("probe")),
        Arc::new(ScriptedService::new("counter")),
        Arc::new(ScriptedService::new("speaker").with_parameters(vec![ParamSpec::new("text", "")])),
        Arc::new(ScriptedService::new("wait").with_parameters(vec![ParamSpec::new("seconds", "")])),
    ])
}

/// `probe → T0 ; loop(index I){ counter → N ; probe($I $T0 $N) } stop when $N >= $LIMIT && $I > 0`
fn valid() -> Activity {
    Activity {
        variables: vec![Variable::new("LIMIT", "3")],
        steps: vec![
            step("probe").storing("T0"),
            loop_step(
                None,
                Some("I"),
                false,
                None,
                vec![
                    step("counter").storing("N"),
                    step("probe").with_param("p", "$I $T0 $N"),
                ],
                vec![condition_step("$N >= $LIMIT && $I > 0", false)],
            ),
        ],
        ..Activity::named("a")
    }
}

fn found(steps: Vec<ServiceCall>) -> Vec<next_core::engine::ValidationIssue> {
    issues(&registry(), Vec::new(), steps)
}

#[test]
fn a_correct_scope_the_index_the_bodys_output_seen_by_the_stop_and_the_globals() {
    assert!(issues(&registry(), valid().variables, valid().steps).is_empty());
}

#[test]
fn the_loop_index_is_not_visible_after_the_loop() {
    let mut steps = valid().steps;
    steps.push(step("probe").with_param("p", "$I"));

    assert!(issues(&registry(), valid().variables, steps)
        .iter()
        .any(|issue| issue.message.contains("$I")));
}

#[test]
fn an_output_defined_in_the_loop_is_visible_after_it() {
    let mut steps = valid().steps;
    steps.push(step("probe").with_param("p", "$N"));

    assert!(issues(&registry(), valid().variables, steps).is_empty());
}

#[test]
fn invalid_expression_syntax_is_reported() {
    assert!(found(vec![condition_step("1 +", false)])
        .iter()
        .any(|issue| issue.message.contains("Expression invalide")));
}

#[test]
fn an_undefined_expression_variable_is_reported_on_the_right_step() {
    let step = condition_step("$ABSENT > 1", false);
    let issues = found(vec![step.clone()]);

    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].message.contains("ABSENT"));
    assert_eq!(issues[0].step_id.as_deref(), Some(step.id.as_str()));
}

#[test]
fn a_dollar_inside_a_text_literal_is_not_a_variable() {
    assert!(found(vec![condition_step("contains(\"cost $X\", \"a\")", false)]).is_empty());
}

#[test]
fn an_empty_loop_or_one_with_no_stop_is_a_warning_not_an_error() {
    let issues = found(vec![loop_step(None, None, false, None, Vec::new(), Vec::new())]);

    assert_eq!(issues.iter().filter(|issue| issue.warning).count(), 2, "{issues:?}");
    assert!(issues.iter().all(|issue| issue.warning));
}

#[test]
fn an_invalid_index_name_is_an_error() {
    let issues = found(vec![loop_step(
        Some("1"),
        Some("1x"),
        false,
        None,
        vec![step("probe")],
        Vec::new(),
    )]);

    assert!(issues
        .iter()
        .any(|issue| !issue.warning && issue.message.contains("index")));
}

/// Nesting is no longer capped: the editor scrolls sideways, and the validation refuses nothing.
#[test]
fn deep_nesting_is_not_limited() {
    let mut deep = simple_loop("1", vec![step("probe")]);
    for _ in 0..200 {
        deep = simple_loop("1", vec![deep]);
    }

    assert!(found(vec![deep]).is_empty());
}

#[test]
fn the_variables_visible_before_each_step() {
    let activity = valid();
    let visible = ScopeWalker::visible_before(&activity, &registry());
    let stop_condition = &activity.steps[1].slots["stopWhen"][0];

    let names = &visible[&stop_condition.id];
    for expected in ["LIMIT", "T0", "I", "N"] {
        assert!(names.contains(&expected.to_string()), "{expected} manquante dans {names:?}");
    }
    assert_eq!(visible[&activity.steps[0].id], vec!["LIMIT".to_string()]);
}

#[test]
fn the_bi_names_are_looked_for_inside_the_blocks_too() {
    let activity = Activity {
        steps: vec![
            step("probe").storing("T0"),
            simple_loop(
                "2",
                vec![ServiceCall::new("bi")
                    .with_param(next_core::bi::BI_PARAM_VARIABLES, "[\"$LIMIT\", \"$T0\", \"$N\"]")],
            ),
        ],
        ..valid()
    };

    let recorded = recorded_variables(&activity);

    for expected in ["LIMIT", "T0", "N"] {
        assert!(recorded.contains(&expected.to_string()), "{expected} manquante");
    }
}

#[test]
fn the_loops_and_conditions_demo_is_valid() {
    // The demo uses the real `loop`, `condition`, `set`, `match`, `case`, `wait` and `speaker`.
    let registry = ServiceRegistry::new(vec![
        Arc::new(LoopService) as Arc<dyn NextService>,
        Arc::new(ConditionService::new(fixed_clock())),
        Arc::new(SetService::new(fixed_clock())),
        Arc::new(MatchService::new(fixed_clock())),
        Arc::new(CaseService::new(fixed_clock())),
        Arc::new(WaitService),
        Arc::new(SpeakerService::new(Arc::new(next_platform::speech::NoSpeech))),
    ]);

    for activity in SampleActivities::loop_demo() {
        let issues = next_core::engine::ActivityValidator::validate(&activity, &registry);
        assert!(issues.is_empty(), "{issues:?}");
    }
}
