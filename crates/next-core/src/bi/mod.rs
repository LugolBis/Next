//! The business-intelligence layer: run persistence, statistics and dashboard evaluation.

mod dashboard_evaluator;
mod dashboard_result;
mod dashboard_validator;
mod memory;
mod models;
mod names;
mod repository;
mod stats_calculator;
mod stats_formatter;

pub use dashboard_evaluator::DashboardEvaluator;
pub use dashboard_result::{ChartData, ChartPoint, DashboardResult, Metric, WidgetResult};
pub use dashboard_validator::DashboardValidator;
pub use memory::InMemoryBiRepository;
pub use models::{
    DeltaSpec, DeltaStats, NumericStats, NumericStats as Numbers, Run, RunFilters, RunSummary, SeriesPoint,
    SeriesStats, Stats, VariableKind, VariableStats,
};
pub use names::{recorded_variables, BI_PARAM_VARIABLES, BI_SERVICE_ID};
pub use repository::BiRepository;
pub use stats_calculator::StatsCalculator;
pub use stats_formatter::StatsFormatter;
