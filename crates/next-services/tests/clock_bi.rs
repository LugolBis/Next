//! The whole scenario from the specification: Clock → T0, Listener → T_DETECT, BI records both.
//!
//! Ported from `ClockBiServicesTest.kt`.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use common::{activity, engine_of, fixed_clock, Events};
use next_core::bi::{BiRepository, DashboardEvaluator, BI_PARAM_VARIABLES};
use next_core::model::{Activity, Dashboard, ServiceCall};
use next_core::service::{ExecutionContext, NextError, NextResult, NextService, ParamSpec, ServiceParams};
use next_core::testutil::{InMemoryBiRepository, ScriptedService};
use next_core::time::{Clock, FixedClock};
use next_services::{BiService, ClockService, DashBoardService, DashboardSource};

/// 2026-11-28T13:03:12.345Z.
const T: i64 = 1_795_870_992_345;

fn clock() -> Arc<dyn Clock> {
    Arc::new(FixedClock::at_millis(T))
}

/// A stand-in `listener`: it answers a detection timestamp 842 ms after T0, with no microphone.
fn fake_listener() -> ScriptedService {
    ScriptedService::bare("listener").returning("2026-11-28T14:03:13.187+01:00")
}

/// The dashboards of a test, in memory.
struct Dashboards(Vec<Dashboard>);

#[async_trait]
impl DashboardSource for Dashboards {
    async fn find_by_id_or_name(&self, query: &str) -> NextResult<Option<Dashboard>> {
        Ok(self
            .0
            .iter()
            .find(|dashboard| {
                dashboard.id == query || dashboard.name.eq_ignore_ascii_case(query.trim())
            })
            .cloned())
    }
}

fn context() -> ExecutionContext<'static> {
    ExecutionContext::simple("a", BTreeMap::new())
}

fn params(pairs: &[(&str, &str)]) -> ServiceParams {
    ServiceParams::from_pairs(pairs.iter().map(|(name, value)| (*name, *value)))
}

fn call(service: &str, output: Option<&str>, pairs: &[(&str, &str)]) -> ServiceCall {
    let mut step = ServiceCall::new(service);
    for (name, value) in pairs {
        step = step.with_param(*name, *value);
    }
    match output {
        Some(variable) => step.storing(variable),
        None => step,
    }
}

#[tokio::test]
async fn clock_answers_the_europe_paris_time_in_iso_by_default() {
    let output = ClockService::new(clock())
        .execute(&context(), &params(&[("format", "ISO"), ("zone", "Europe/Paris")]))
        .await
        .expect("succès");

    assert_eq!(output.output.as_deref(), Some("2026-11-28T14:03:12.345+01:00"));
}

#[tokio::test]
async fn clock_takes_epoch_millis_and_utc_and_refuses_an_unknown_zone() {
    let service = ClockService::new(clock());

    let epoch = service
        .execute(&context(), &params(&[("format", "EPOCH_MILLIS"), ("zone", "UTC")]))
        .await
        .expect("succès");
    assert_eq!(epoch.output.as_deref(), Some("1795870992345"));

    let refused = service
        .execute(&context(), &params(&[("format", "ISO"), ("zone", "Mars/Olympus")]))
        .await;
    assert!(matches!(refused, Err(NextError::InvalidParameter { .. })));
}

#[tokio::test]
async fn clocks_output_variable_is_reusable_by_the_next_step() {
    let speaker = ScriptedService::new("speaker").with_parameters(vec![ParamSpec::new("text", "")]);
    let calls = speaker.calls();
    let engine = engine_of(
        vec![Arc::new(ClockService::new(clock())), Arc::new(speaker)],
        clock(),
    );

    Events::of(
        &engine,
        activity(vec![
            call("clock", Some("T0"), &[]),
            call("speaker", None, &[("text", "start at $T0")]),
        ]),
        None,
    )
    .await;

    assert_eq!(
        calls.lock().expect("calls")[0].params.get("text"),
        Some(&"start at 2026-11-28T14:03:12.345+01:00".to_string())
    );
}

#[tokio::test]
async fn bi_records_the_named_variables_dollar_or_not_for_the_run() {
    let bi = Arc::new(InMemoryBiRepository::new());
    let engine = engine_of(
        vec![
            Arc::new(ClockService::new(clock())),
            Arc::new(fake_listener()),
            Arc::new(BiService::new(Arc::clone(&bi) as Arc<dyn BiRepository>)),
        ],
        clock(),
    );
    let activity = Activity {
        id: "act-1".to_string(),
        steps: vec![
            call("clock", Some("T0"), &[]),
            call("listener", Some("T_DETECT"), &[]),
            call("bi", None, &[(BI_PARAM_VARIABLES, "[\"$T0\", \"$T_DETECT\"]")]),
        ],
        ..Activity::named("Réaction")
    };

    let events = Events::of(&engine, activity, None).await;

    assert!(events.ok());
    let runs = bi.all();
    let run = runs.first().expect("un run");
    assert_eq!(runs.len(), 1);
    assert_eq!(run.activity_id, "act-1");
    assert_eq!(run.timestamp, T, "clé = instant de démarrage du run");
    // The VALUES are recorded: proof that « $T0 » was not substituted before reaching the service.
    assert_eq!(
        run.variables,
        BTreeMap::from([
            ("T0".to_string(), "2026-11-28T14:03:12.345+01:00".to_string()),
            ("T_DETECT".to_string(), "2026-11-28T14:03:13.187+01:00".to_string()),
        ])
    );
}

#[tokio::test]
async fn two_bi_calls_in_one_run_merge_into_the_same_row() {
    let bi = Arc::new(InMemoryBiRepository::new());
    let engine = engine_of(
        vec![
            Arc::new(ClockService::new(clock())),
            Arc::new(BiService::new(Arc::clone(&bi) as Arc<dyn BiRepository>)),
        ],
        clock(),
    );
    let activity = Activity {
        id: "act-2".to_string(),
        steps: vec![
            call("clock", Some("T0"), &[]),
            call("bi", None, &[(BI_PARAM_VARIABLES, "T0")]),
            call("clock", Some("T1"), &[]),
            call("bi", None, &[(BI_PARAM_VARIABLES, "T1")]),
        ],
        ..Activity::named("t")
    };

    Events::of(&engine, activity, None).await;

    let runs = bi.all();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].variables.keys().cloned().collect::<Vec<String>>(),
        vec!["T0".to_string(), "T1".to_string()]
    );
}

#[tokio::test]
async fn bi_fails_cleanly_when_a_requested_variable_does_not_exist() {
    let bi = Arc::new(InMemoryBiRepository::new());
    let engine = engine_of(
        vec![Arc::new(BiService::new(Arc::clone(&bi) as Arc<dyn BiRepository>))],
        clock(),
    );

    let events = Events::of(
        &engine,
        activity(vec![call("bi", None, &[(BI_PARAM_VARIABLES, "NOPE")])]),
        None,
    )
    .await;

    assert!(matches!(events.failure(), NextError::UnresolvedVariable(_)));
    assert!(bi.all().is_empty());
}

#[tokio::test]
async fn dashboard_answers_a_text_summary_and_refuses_an_unknown_name() {
    let bi = Arc::new(InMemoryBiRepository::new());
    bi.record_run("act-1", T, BTreeMap::from([("T0".to_string(), "x".to_string())]))
        .await
        .expect("record");
    let dashboards = Arc::new(Dashboards(vec![Dashboard::new("Mon tableau", "act-1")]));
    let service = DashBoardService::new(
        dashboards,
        Arc::new(DashboardEvaluator::with_clock(bi, fixed_clock())),
    );

    let output = service
        .execute(&context(), &params(&[("dashboard", "mon TABLEAU")]))
        .await
        .expect("succès")
        .output
        .expect("un résumé");
    assert!(output.contains("Runs 1"), "{output}");

    let refused = service.execute(&context(), &params(&[("dashboard", "inconnu")])).await;
    assert!(matches!(refused, Err(NextError::InvalidParameter { .. })));
}
