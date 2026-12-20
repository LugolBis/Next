//! What a dashboard evaluation hands to the UI, already formatted.

use crate::model::ChartKind;

/// An already formatted label/value pair ("Moyenne" / "842 ms").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metric {
    pub label: String,
    pub value: String,
}

impl Metric {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartPoint {
    pub label: String,
    pub value: f64,
}

/// Plot data: bounds and axis labels come from the BI layer, the UI only draws.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartData {
    pub kind: ChartKind,
    pub points: Vec<ChartPoint>,
    pub min: f64,
    pub max: f64,
    pub min_label: String,
    pub max_label: String,
    pub first_label: String,
    pub last_label: String,
}

/// A widget, ready to render.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetResult {
    pub widget_id: String,
    pub title: String,
    pub metrics: Vec<Metric>,
    pub chart: Option<ChartData>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DashboardResult {
    pub dashboard_id: String,
    pub title: String,
    pub run_count: usize,
    pub widgets: Vec<WidgetResult>,
}

impl DashboardResult {
    /// The text summary (the `dashboard` service's output).
    pub fn summary_text(&self) -> String {
        self.widgets
            .iter()
            .filter(|widget| !widget.metrics.is_empty())
            .map(|widget| {
                let metrics = widget
                    .metrics
                    .iter()
                    .take(3)
                    .map(|metric| format!("{} {}", metric.label, metric.value))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{}: {metrics}", widget.title)
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }
}
