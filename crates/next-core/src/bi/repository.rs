//! The BI API: run persistence *and* statistics.

use async_trait::async_trait;

use super::models::{DeltaSpec, Run, RunFilters, RunSummary, Stats};
use crate::service::NextResult;

/// The "business intelligence" API: run persistence *and* statistics. The UI (dashboards) and the
/// services consume only this trait; no statistic is computed anywhere else.
#[async_trait]
pub trait BiRepository: Send + Sync {
    /// Records, or *merges with*, the run `(activity_id, timestamp)`. If the run already exists (two
    /// `bi` steps in one execution), the new variables complete or overwrite the old ones.
    async fn record_run(
        &self,
        activity_id: &str,
        timestamp: i64,
        variables: std::collections::BTreeMap<String, String>,
    ) -> NextResult<()>;

    /// The filtered runs, oldest first.
    async fn list_runs(&self, activity_id: &str, filters: RunFilters) -> NextResult<Vec<Run>>;

    /// Count, min and max of the run timestamps, computed in SQL without loading the variables.
    async fn run_summary(&self, activity_id: &str, filters: RunFilters) -> NextResult<RunSummary>;

    /// Full statistics: run count, inter-run gaps, `deltas` between variables (e.g. `T_DETECT - T0`) and
    /// per-variable statistics.
    async fn run_stats(&self, activity_id: &str, filters: RunFilters, deltas: Vec<DeltaSpec>)
        -> NextResult<Stats>;

    async fn delete_run(&self, activity_id: &str, timestamp: i64) -> NextResult<()>;

    async fn delete_runs(&self, activity_id: &str) -> NextResult<()>;

    /// Identifiers of the activities that have at least one run.
    async fn activity_ids(&self) -> NextResult<Vec<String>>;

    /// Every run (for a backup).
    async fn export_all(&self) -> NextResult<Vec<Run>>;

    /// Inserts or replaces the given runs (a restore); returns how many.
    async fn import_all(&self, runs: Vec<Run>) -> NextResult<usize>;
}
