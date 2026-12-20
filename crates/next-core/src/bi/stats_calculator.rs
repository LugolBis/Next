//! Pure statistical computations: no platform, no database, fully testable.

use std::collections::BTreeMap;

use super::models::{
    DeltaSpec, DeltaStats, NumericStats, Run, SeriesPoint, SeriesStats, Stats, VariableKind, VariableStats,
};
use crate::expr::parse_decimal;
use crate::time::Timestamps;

/// Computes the statistics the BI layer serves.
pub struct StatsCalculator;

impl StatsCalculator {
    /// Descriptive statistics of `values`, or `None` when there is nothing to describe.
    pub fn numeric_stats(values: &[f64]) -> Option<NumericStats> {
        if values.is_empty() {
            return None;
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let count = values.len();
        let avg = values.iter().sum::<f64>() / count as f64;
        let median = if count % 2 == 1 {
            sorted[count / 2]
        } else {
            (sorted[count / 2 - 1] + sorted[count / 2]) / 2.0
        };
        // Population standard deviation, as in the Kotlin version.
        let variance = values.iter().map(|value| (value - avg) * (value - avg)).sum::<f64>() / count as f64;
        Some(NumericStats {
            count,
            min: sorted[0],
            max: sorted[count - 1],
            avg,
            median,
            std_dev: variance.sqrt(),
        })
    }

    /// Everything a dashboard needs, computed from the runs the repository returned.
    pub fn compute(activity_id: &str, runs: Vec<Run>, deltas: Vec<DeltaSpec>) -> Stats {
        let mut sorted = runs;
        sorted.sort_by_key(|run| run.timestamp);

        let interval_points: Vec<SeriesPoint> = sorted
            .windows(2)
            .map(|pair| SeriesPoint {
                run_timestamp: pair[1].timestamp,
                value: (pair[1].timestamp - pair[0].timestamp) as f64,
            })
            .collect();
        let interval_values: Vec<f64> = interval_points.iter().map(|point| point.value).collect();
        let intervals = SeriesStats {
            summary: Self::numeric_stats(&interval_values),
            points: interval_points,
        };

        Stats {
            activity_id: activity_id.to_string(),
            run_count: sorted.len(),
            first_run_at: sorted.first().map(|run| run.timestamp),
            last_run_at: sorted.last().map(|run| run.timestamp),
            intervals,
            deltas: deltas.into_iter().map(|spec| Self::delta(&sorted, spec)).collect(),
            variables: Self::variable_stats(&sorted),
        }
    }

    fn delta(runs: &[Run], spec: DeltaSpec) -> DeltaStats {
        let mut points = Vec::new();
        let mut skipped = 0usize;
        for run in runs {
            let from = run
                .variables
                .get(&spec.from_variable)
                .and_then(|v| Timestamps::parse(v));
            let to = run.variables.get(&spec.to_variable).and_then(|v| Timestamps::parse(v));
            match (from, to) {
                (Some(from), Some(to)) => points.push(SeriesPoint {
                    run_timestamp: run.timestamp,
                    value: (to.timestamp_millis() - from.timestamp_millis()) as f64,
                }),
                _ => skipped += 1,
            }
        }
        let values: Vec<f64> = points.iter().map(|point| point.value).collect();
        DeltaStats {
            spec,
            series: SeriesStats {
                summary: Self::numeric_stats(&values),
                points,
            },
            skipped_runs: skipped,
        }
    }

    fn variable_stats(runs: &[Run]) -> Vec<VariableStats> {
        let mut names: Vec<&String> = runs.iter().flat_map(|run| run.variables.keys()).collect();
        names.sort();
        names.dedup();

        names
            .into_iter()
            .map(|name| {
                let values: Vec<&String> = runs.iter().filter_map(|run| run.variables.get(name)).collect();
                let distinct = {
                    let mut unique: Vec<&String> = values.clone();
                    unique.sort();
                    unique.dedup();
                    unique.len()
                };
                let instants: Vec<Option<i64>> = values
                    .iter()
                    .map(|value| Timestamps::parse(value).map(|parsed| parsed.timestamp_millis()))
                    .collect();
                let numbers: Vec<Option<f64>> = values
                    .iter()
                    .map(|value| parse_decimal(value).and_then(|d| d.to_string().parse::<f64>().ok()))
                    .collect();

                if !values.is_empty() && instants.iter().all(Option::is_some) {
                    let millis: Vec<i64> = instants.into_iter().flatten().collect();
                    return VariableStats {
                        name: name.clone(),
                        occurrences: values.len(),
                        kind: VariableKind::Timestamp,
                        distinct_values: distinct,
                        earliest: millis.iter().copied().min(),
                        latest: millis.iter().copied().max(),
                        series: None,
                    };
                }
                if !values.is_empty() && numbers.iter().all(Option::is_some) {
                    let points: Vec<SeriesPoint> = runs
                        .iter()
                        .filter_map(|run| {
                            let raw = run.variables.get(name)?;
                            let value = parse_decimal(raw)?.to_string().parse::<f64>().ok()?;
                            Some(SeriesPoint {
                                run_timestamp: run.timestamp,
                                value,
                            })
                        })
                        .collect();
                    let series_values: Vec<f64> = points.iter().map(|point| point.value).collect();
                    return VariableStats {
                        name: name.clone(),
                        occurrences: values.len(),
                        kind: VariableKind::Number,
                        distinct_values: distinct,
                        earliest: None,
                        latest: None,
                        series: Some(SeriesStats {
                            summary: Self::numeric_stats(&series_values),
                            points,
                        }),
                    };
                }
                VariableStats {
                    name: name.clone(),
                    occurrences: values.len(),
                    kind: VariableKind::Text,
                    distinct_values: distinct,
                    earliest: None,
                    latest: None,
                    series: None,
                }
            })
            .collect()
    }

    /// Merges the variables of two recordings of the same run, the new ones winning.
    pub fn merge_variables(
        existing: BTreeMap<String, String>,
        fresh: BTreeMap<String, String>,
    ) -> BTreeMap<String, String> {
        let mut merged = existing;
        merged.extend(fresh);
        merged
    }
}
