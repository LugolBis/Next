//! The data the BI layer stores and computes.

use std::collections::BTreeMap;

/// One persisted run: an activity execution and the variables `bi` recorded for it.
///
/// Serialisable because the web build keeps the runs as JSON in the browser's storage, where a device
/// would keep them in SQLite.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Run {
    pub activity_id: String,
    /// When the run started, epoch millis UTC (the primary key, with `activity_id`).
    pub timestamp: i64,
    /// Variable name (without `$`) to value.
    pub variables: BTreeMap<String, String>,
}

impl Run {
    pub fn new(activity_id: impl Into<String>, timestamp: i64, variables: BTreeMap<String, String>) -> Self {
        Self {
            activity_id: activity_id.into(),
            timestamp,
            variables,
        }
    }
}

/// Filters applied on the BI side (in SQL) before any computation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunFilters {
    pub from_millis: Option<i64>,
    pub to_millis: Option<i64>,
    /// Keep only the N most recent runs (after the time bounds apply).
    pub last_n: Option<i64>,
}

impl RunFilters {
    /// Lower bound, or the smallest representable instant.
    pub fn from(&self) -> i64 {
        self.from_millis.unwrap_or(i64::MIN)
    }

    /// Upper bound, or the largest representable instant.
    pub fn to(&self) -> i64 {
        self.to_millis.unwrap_or(i64::MAX)
    }

    /// SQL `LIMIT`, with `-1` meaning no limit.
    pub fn limit(&self) -> i64 {
        self.last_n.filter(|n| *n > 0).unwrap_or(-1)
    }
}

/// The delta asked for between two timestamp variables of one run: `to - from` (e.g. T_DETECT - T0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaSpec {
    pub from_variable: String,
    pub to_variable: String,
}

impl DeltaSpec {
    pub fn new(from_variable: impl Into<String>, to_variable: impl Into<String>) -> Self {
        Self {
            from_variable: from_variable.into(),
            to_variable: to_variable.into(),
        }
    }

    /// The label shown when the widget has no title of its own.
    pub fn label(&self) -> String {
        format!("{} − {}", self.to_variable, self.from_variable)
    }
}

/// Descriptive statistics (values in milliseconds for durations).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericStats {
    pub count: usize,
    pub min: f64,
    pub max: f64,
    pub avg: f64,
    pub median: f64,
    pub std_dev: f64,
}

/// One point of a series: `run_timestamp` names the run `value` belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeriesPoint {
    pub run_timestamp: i64,
    pub value: f64,
}

/// A series of values plus its statistical summary (`None` when the series is empty).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SeriesStats {
    pub points: Vec<SeriesPoint>,
    pub summary: Option<NumericStats>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeltaStats {
    pub spec: DeltaSpec,
    pub series: SeriesStats,
    /// Runs skipped because one of the two variables is missing or is not a timestamp.
    pub skipped_runs: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariableKind {
    Number,
    Timestamp,
    Text,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariableStats {
    pub name: String,
    /// How many runs hold this variable.
    pub occurrences: usize,
    pub kind: VariableKind,
    pub distinct_values: usize,
    /// Filled in for [`VariableKind::Timestamp`] (epoch millis UTC).
    pub earliest: Option<i64>,
    pub latest: Option<i64>,
    /// Filled in for [`VariableKind::Number`]: the series ordered in time (one point per run whose value
    /// is a valid number) plus its statistical summary.
    pub series: Option<SeriesStats>,
}

/// The result of [`super::BiRepository::run_stats`].
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    pub activity_id: String,
    pub run_count: usize,
    pub first_run_at: Option<i64>,
    pub last_run_at: Option<i64>,
    /// Gaps between consecutive runs (ms): "how often is this activity started?".
    pub intervals: SeriesStats,
    pub deltas: Vec<DeltaStats>,
    pub variables: Vec<VariableStats>,
}

/// A quick count computed straight in SQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunSummary {
    pub count: usize,
    pub first_run_at: Option<i64>,
    pub last_run_at: Option<i64>,
}
