//! A configurable dashboard: which activity, which filters, which metrics to show.

use serde::{Deserialize, Serialize};

use super::activity::new_id;

/// A configurable dashboard, persisted in `dashboards.json` next to the activities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dashboard {
    #[serde(default = "new_id")]
    pub id: String,
    pub name: String,
    /// The activity being analysed; its runs are read from the BI database.
    #[serde(rename = "activityId")]
    pub activity_id: String,
    #[serde(default)]
    pub filters: DashboardFilters,
    #[serde(default = "Dashboard::default_widgets")]
    pub widgets: Vec<Widget>,
}

impl Dashboard {
    /// A dashboard over `activity_id` with the two default widgets.
    pub fn new(name: impl Into<String>, activity_id: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            name: name.into(),
            activity_id: activity_id.into(),
            filters: DashboardFilters::default(),
            widgets: Self::default_widgets(),
        }
    }

    /// What a new dashboard starts with: an overview and the run cadence.
    pub fn default_widgets() -> Vec<Widget> {
        vec![
            Widget {
                title: "Vue d'ensemble".into(),
                ..Widget::of(WidgetType::Summary)
            },
            Widget {
                title: "Cadence des runs".into(),
                chart: ChartKind::Line,
                ..Widget::of(WidgetType::Intervals)
            },
        ]
    }
}

/// Period filters, evaluated at display time so "last 7 days" stays a sliding window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DashboardFilters {
    /// Keep only the N most recent runs.
    #[serde(default, rename = "lastRuns", skip_serializing_if = "Option::is_none")]
    pub last_runs: Option<i64>,
    /// Keep only the runs of the last N days.
    #[serde(default, rename = "sinceDays", skip_serializing_if = "Option::is_none")]
    pub since_days: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidgetType {
    /// Run count, first and last run.
    #[serde(rename = "SUMMARY")]
    Summary,
    /// Gaps between consecutive runs.
    #[serde(rename = "INTERVALS")]
    Intervals,
    /// `to_variable - from_variable` for each run (e.g. reaction time `T_DETECT - T0`).
    #[serde(rename = "DELTA")]
    Delta,
    /// Statistics of one variable recorded by the `bi` service.
    #[serde(rename = "VARIABLE")]
    Variable,
}

impl WidgetType {
    /// Label shown in the dashboard editor's metric picker.
    pub fn label(self) -> &'static str {
        match self {
            WidgetType::Summary => "Vue d'ensemble (nb de runs, premier/dernier)",
            WidgetType::Intervals => "Écart entre runs consécutifs",
            WidgetType::Delta => "Delta entre deux variables (ex. temps de réaction)",
            WidgetType::Variable => "Statistiques d'une variable",
        }
    }

    /// All types, in the order the editor lists them.
    pub const ALL: [WidgetType; 4] = [
        WidgetType::Summary,
        WidgetType::Intervals,
        WidgetType::Delta,
        WidgetType::Variable,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ChartKind {
    #[default]
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "LINE")]
    Line,
    #[serde(rename = "BARS")]
    Bars,
}

impl ChartKind {
    /// Label shown in the chart picker.
    pub fn label(self) -> &'static str {
        match self {
            ChartKind::None => "Aucun graphique",
            ChartKind::Line => "Courbe",
            ChartKind::Bars => "Barres",
        }
    }

    pub const ALL: [ChartKind; 3] = [ChartKind::None, ChartKind::Line, ChartKind::Bars];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Widget {
    #[serde(default = "new_id")]
    pub id: String,
    #[serde(rename = "type")]
    pub widget_type: WidgetType,
    #[serde(default)]
    pub title: String,
    /// [`WidgetType::Delta`]: the start and end variables (names without `$`).
    #[serde(default, rename = "fromVariable", skip_serializing_if = "Option::is_none")]
    pub from_variable: Option<String>,
    #[serde(default, rename = "toVariable", skip_serializing_if = "Option::is_none")]
    pub to_variable: Option<String>,
    /// [`WidgetType::Variable`]: the variable being analysed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variable: Option<String>,
    #[serde(default)]
    pub chart: ChartKind,
}

impl Widget {
    /// An untitled widget of `widget_type` with a fresh identifier and no chart.
    pub fn of(widget_type: WidgetType) -> Self {
        Self {
            id: new_id(),
            widget_type,
            title: String::new(),
            from_variable: None,
            to_variable: None,
            variable: None,
            chart: ChartKind::None,
        }
    }
}
