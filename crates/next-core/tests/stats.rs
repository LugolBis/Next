//! Statistics over recorded runs.
//!
//! Ported from `StatsCalculatorTest.kt`.

use std::collections::BTreeMap;

use chrono::{DateTime, TimeDelta, Utc};
use next_core::bi::{DeltaSpec, Run, StatsCalculator, VariableKind};
use next_core::time::{TimestampFormat, Timestamps};

const PARIS: chrono_tz::Tz = chrono_tz::Europe::Paris;

fn base() -> DateTime<Utc> {
    "2026-11-28T10:00:00Z".parse().expect("base")
}

/// One run a minute; `T_DETECT` = `T0` + `reaction_ms`, written as epoch millis so the formats mix.
fn run(index: i64, reaction_ms: Option<i64>, extra: &[(&str, &str)]) -> Run {
    let t0 = base() + TimeDelta::seconds(index * 60);
    let mut variables = BTreeMap::new();
    variables.insert("T0".to_string(), Timestamps::format(t0, TimestampFormat::Iso, PARIS));
    if let Some(reaction) = reaction_ms {
        variables.insert(
            "T_DETECT".to_string(),
            Timestamps::format(
                t0 + TimeDelta::milliseconds(reaction),
                TimestampFormat::EpochMillis,
                PARIS,
            ),
        );
    }
    for (name, value) in extra {
        variables.insert(name.to_string(), value.to_string());
    }
    Run::new("act", t0.timestamp_millis(), variables)
}

fn runs() -> Vec<Run> {
    vec![
        run(0, Some(500), &[("SCORE", "10"), ("WHO", "a")]),
        run(1, Some(700), &[("SCORE", "20"), ("WHO", "b")]),
        run(2, Some(900), &[("SCORE", "30"), ("WHO", "a")]),
        run(3, None, &[]),
    ]
}

#[test]
fn the_count_and_the_timestamp_bounds_whatever_the_input_order() {
    let runs = runs();
    let mut shuffled = runs.clone();
    shuffled.reverse();
    shuffled.swap(0, 2);

    let stats = StatsCalculator::compute("act", shuffled, Vec::new());

    assert_eq!(stats.run_count, 4);
    assert_eq!(stats.first_run_at, Some(runs[0].timestamp));
    assert_eq!(stats.last_run_at, Some(runs[3].timestamp));
}

#[test]
fn a_delta_between_variables_and_the_incomplete_run_left_out() {
    let stats = StatsCalculator::compute("act", runs(), vec![DeltaSpec::new("T0", "T_DETECT")]);
    let delta = stats.deltas.first().expect("un delta");
    let summary = delta.series.summary.as_ref().expect("un résumé");

    assert_eq!(delta.series.points.len(), 3);
    assert_eq!(delta.skipped_runs, 1);
    assert_eq!(summary.min, 500.0);
    assert_eq!(summary.max, 900.0);
    assert_eq!(summary.avg, 700.0);
    assert_eq!(summary.median, 700.0);
    assert!((summary.std_dev - (80_000.0f64 / 3.0).sqrt()).abs() < 1e-9);
}

#[test]
fn the_gaps_between_runs() {
    let stats = StatsCalculator::compute("act", runs(), Vec::new());

    assert_eq!(stats.intervals.points.len(), 3);
    assert_eq!(stats.intervals.summary.expect("un résumé").avg, 60_000.0);
}

#[test]
fn each_variables_type_is_detected() {
    let stats = StatsCalculator::compute("act", runs(), Vec::new());
    let kinds: BTreeMap<&str, VariableKind> = stats
        .variables
        .iter()
        .map(|variable| (variable.name.as_str(), variable.kind))
        .collect();

    assert_eq!(
        kinds,
        BTreeMap::from([
            ("SCORE", VariableKind::Number),
            ("T0", VariableKind::Timestamp),
            ("T_DETECT", VariableKind::Timestamp),
            ("WHO", VariableKind::Text),
        ])
    );
    let score = stats
        .variables
        .iter()
        .find(|variable| variable.name == "SCORE")
        .expect("SCORE");
    assert_eq!(
        score.series.as_ref().expect("série").summary.expect("résumé").avg,
        20.0
    );
}

#[test]
fn the_median_of_an_even_number_of_values() {
    assert_eq!(
        StatsCalculator::numeric_stats(&[1.0, 2.0, 3.0, 10.0])
            .expect("des stats")
            .median,
        2.5
    );
}

#[test]
fn no_data_does_not_break_anything() {
    let stats = StatsCalculator::compute("x", Vec::new(), vec![DeltaSpec::new("A", "B")]);

    assert_eq!(stats.run_count, 0);
    assert_eq!(stats.first_run_at, None);
    assert!(stats.intervals.summary.is_none());
    assert_eq!(stats.deltas.len(), 1);
    assert!(stats.deltas[0].series.summary.is_none());
}
