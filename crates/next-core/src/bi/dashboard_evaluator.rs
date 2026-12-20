//! Turns a dashboard definition into a result ready to display, asking only the BI repository.

use std::sync::Arc;

use super::dashboard_result::{ChartData, ChartPoint, DashboardResult, Metric, WidgetResult};
use super::models::{DeltaSpec, NumericStats, RunFilters, SeriesStats, Stats, VariableKind};
use super::repository::BiRepository;
use super::stats_formatter::StatsFormatter;
use crate::model::{ChartKind, Dashboard, Widget, WidgetType};
use crate::service::NextResult;
use crate::time::{Clock, SystemClock};

const DAY_MILLIS: i64 = 86_400_000;

/// Evaluates dashboards. Every business computation lives here, never in the UI.
pub struct DashboardEvaluator {
    bi: Arc<dyn BiRepository>,
    clock: Arc<dyn Clock>,
}

impl DashboardEvaluator {
    pub fn new(bi: Arc<dyn BiRepository>) -> Self {
        Self {
            bi,
            clock: Arc::new(SystemClock),
        }
    }

    /// An evaluator on a custom clock (tests pin the "last N days" window).
    pub fn with_clock(bi: Arc<dyn BiRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { bi, clock }
    }

    pub async fn evaluate(&self, dashboard: &Dashboard) -> NextResult<DashboardResult> {
        let filters = RunFilters {
            from_millis: dashboard
                .filters
                .since_days
                .map(|days| self.clock.millis() - days * DAY_MILLIS),
            to_millis: None,
            last_n: dashboard.filters.last_runs,
        };

        let mut delta_specs: Vec<DeltaSpec> = Vec::new();
        for widget in dashboard.widgets.iter().filter(|w| w.widget_type == WidgetType::Delta) {
            if let (Some(from), Some(to)) = (widget.from_variable.as_deref(), widget.to_variable.as_deref()) {
                let spec = DeltaSpec::new(from, to);
                if !delta_specs.contains(&spec) {
                    delta_specs.push(spec);
                }
            }
        }

        let stats = self
            .bi
            .run_stats(&dashboard.activity_id, filters, delta_specs)
            .await?;

        Ok(DashboardResult {
            dashboard_id: dashboard.id.clone(),
            title: dashboard.name.clone(),
            run_count: stats.run_count,
            widgets: dashboard
                .widgets
                .iter()
                .map(|widget| widget_result(widget, &stats))
                .collect(),
        })
    }
}

fn widget_result(widget: &Widget, stats: &Stats) -> WidgetResult {
    match widget.widget_type {
        WidgetType::Summary => WidgetResult {
            widget_id: widget.id.clone(),
            title: title_or(widget, "Vue d'ensemble"),
            metrics: vec![
                Metric::new("Runs", stats.run_count.to_string()),
                Metric::new("Premier run", StatsFormatter::instant(stats.first_run_at)),
                Metric::new("Dernier run", StatsFormatter::instant(stats.last_run_at)),
            ],
            chart: None,
            note: None,
        },

        WidgetType::Intervals => series(
            widget,
            title_or(widget, "Écart entre runs"),
            &stats.intervals,
            if stats.run_count < 2 {
                Some("Au moins 2 runs sont nécessaires.".into())
            } else {
                None
            },
            StatsFormatter::duration,
            Vec::new(),
        ),

        WidgetType::Delta => {
            let spec = match (widget.from_variable.as_deref(), widget.to_variable.as_deref()) {
                (Some(from), Some(to)) => Some(DeltaSpec::new(from, to)),
                _ => None,
            };
            let delta = spec
                .as_ref()
                .and_then(|spec| stats.deltas.iter().find(|delta| &delta.spec == spec));
            match (spec.as_ref(), delta) {
                (Some(spec), Some(delta)) => series(
                    widget,
                    title_or(widget, &spec.label()),
                    &delta.series,
                    (delta.skipped_runs > 0).then(|| {
                        format!(
                            "{} run(s) ignoré(s) : variable absente ou non horodatée.",
                            delta.skipped_runs
                        )
                    }),
                    StatsFormatter::duration,
                    Vec::new(),
                ),
                _ => WidgetResult {
                    widget_id: widget.id.clone(),
                    title: title_or(widget, "Delta"),
                    metrics: Vec::new(),
                    chart: None,
                    note: Some("Widget incomplet : choisissez les deux variables.".into()),
                },
            }
        }

        WidgetType::Variable => {
            let wanted = widget.variable.as_deref().unwrap_or("");
            let found = stats.variables.iter().find(|variable| variable.name == wanted);
            let title = title_or(widget, if wanted.is_empty() { "Variable" } else { wanted });
            match found {
                None => WidgetResult {
                    widget_id: widget.id.clone(),
                    title,
                    metrics: Vec::new(),
                    chart: None,
                    note: Some(format!("Aucune valeur enregistrée pour « {wanted} ».")),
                },
                Some(variable) => match (&variable.kind, &variable.series) {
                    (VariableKind::Number, Some(series_stats)) => series(
                        widget,
                        title,
                        series_stats,
                        None,
                        StatsFormatter::number,
                        vec![Metric::new(
                            "Valeurs distinctes",
                            variable.distinct_values.to_string(),
                        )],
                    ),
                    (VariableKind::Timestamp, _) => WidgetResult {
                        widget_id: widget.id.clone(),
                        title,
                        metrics: vec![
                            Metric::new("Occurrences", variable.occurrences.to_string()),
                            Metric::new("Plus ancienne", StatsFormatter::instant(variable.earliest)),
                            Metric::new("Plus récente", StatsFormatter::instant(variable.latest)),
                        ],
                        chart: None,
                        note: None,
                    },
                    _ => WidgetResult {
                        widget_id: widget.id.clone(),
                        title,
                        metrics: vec![
                            Metric::new("Occurrences", variable.occurrences.to_string()),
                            Metric::new("Valeurs distinctes", variable.distinct_values.to_string()),
                        ],
                        chart: None,
                        note: None,
                    },
                },
            }
        }
    }
}

fn title_or(widget: &Widget, fallback: &str) -> String {
    if widget.title.trim().is_empty() {
        fallback.to_string()
    } else {
        widget.title.clone()
    }
}

fn series(
    widget: &Widget,
    title: String,
    series: &SeriesStats,
    note: Option<String>,
    format: fn(f64) -> String,
    extra_metrics: Vec<Metric>,
) -> WidgetResult {
    let Some(summary) = series.summary else {
        let mut metrics = vec![Metric::new("Mesures", "0")];
        metrics.extend(extra_metrics);
        return WidgetResult {
            widget_id: widget.id.clone(),
            title,
            metrics,
            chart: None,
            note: Some(note.unwrap_or_else(|| "Aucune donnée.".into())),
        };
    };

    // A single point draws no line; bars still show it.
    let chart = if widget.chart == ChartKind::None || (series.points.len() < 2 && widget.chart == ChartKind::Line) {
        None
    } else {
        Some(ChartData {
            kind: widget.chart,
            points: series
                .points
                .iter()
                .map(|point| ChartPoint {
                    label: StatsFormatter::instant(Some(point.run_timestamp)),
                    value: point.value,
                })
                .collect(),
            min: summary.min,
            max: summary.max,
            min_label: format(summary.min),
            max_label: format(summary.max),
            first_label: StatsFormatter::instant(series.points.first().map(|p| p.run_timestamp)),
            last_label: StatsFormatter::instant(series.points.last().map(|p| p.run_timestamp)),
        })
    };

    let mut metrics = numeric_metrics(&summary, format);
    metrics.extend(extra_metrics);
    WidgetResult {
        widget_id: widget.id.clone(),
        title,
        metrics,
        chart,
        note,
    }
}

fn numeric_metrics(stats: &NumericStats, format: fn(f64) -> String) -> Vec<Metric> {
    vec![
        Metric::new("Mesures", stats.count.to_string()),
        Metric::new("Moyenne", format(stats.avg)),
        Metric::new("Médiane", format(stats.median)),
        Metric::new("Min", format(stats.min)),
        Metric::new("Max", format(stats.max)),
        Metric::new("Écart-type", format(stats.std_dev)),
    ]
}
