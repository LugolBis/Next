//! The runs in memory, with the same merge and filter rules as the SQLite repository.
//!
//! This is not only a test double: the web build keeps its runs here too, and writes them into the
//! browser's storage around it (see `next-web`), because a browser has no SQLite to open.

use std::collections::BTreeMap;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::bi::{BiRepository, DeltaSpec, Run, RunFilters, RunSummary, Stats, StatsCalculator};
use crate::service::NextResult;

/// The BI in memory, with the same merge and filter rules as the SQLite one: for the tests that want
/// no database.
#[derive(Default)]
pub struct InMemoryBiRepository {
    runs: Mutex<Vec<Run>>,
}

impl InMemoryBiRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts from runs that were already recorded, which is how the web build loads what the browser
    /// kept from the last visit.
    pub fn with_runs(runs: Vec<Run>) -> Self {
        Self { runs: Mutex::new(runs) }
    }

    /// Every run recorded so far, in insertion order.
    pub fn all(&self) -> Vec<Run> {
        self.runs.lock().expect("runs").clone()
    }
}

#[async_trait]
impl BiRepository for InMemoryBiRepository {
    async fn record_run(
        &self,
        activity_id: &str,
        timestamp: i64,
        variables: BTreeMap<String, String>,
    ) -> NextResult<()> {
        let mut runs = self.runs.lock().expect("runs");
        let existing = runs
            .iter()
            .position(|run| run.activity_id == activity_id && run.timestamp == timestamp);
        let mut merged = match existing {
            Some(index) => runs.remove(index).variables,
            None => BTreeMap::new(),
        };
        merged.extend(variables);
        runs.push(Run::new(activity_id, timestamp, merged));
        Ok(())
    }

    async fn list_runs(&self, activity_id: &str, filters: RunFilters) -> NextResult<Vec<Run>> {
        let runs = self.runs.lock().expect("runs");
        let mut found: Vec<Run> = runs
            .iter()
            .filter(|run| {
                run.activity_id == activity_id && run.timestamp >= filters.from() && run.timestamp <= filters.to()
            })
            .cloned()
            .collect();
        found.sort_by_key(|run| run.timestamp);
        if let Some(last) = filters.last_n.filter(|n| *n > 0) {
            let skip = found.len().saturating_sub(last as usize);
            found = found.split_off(skip);
        }
        Ok(found)
    }

    async fn run_summary(&self, activity_id: &str, filters: RunFilters) -> NextResult<RunSummary> {
        let found = self.list_runs(activity_id, filters).await?;
        Ok(RunSummary {
            count: found.len(),
            first_run_at: found.first().map(|run| run.timestamp),
            last_run_at: found.last().map(|run| run.timestamp),
        })
    }

    async fn run_stats(&self, activity_id: &str, filters: RunFilters, deltas: Vec<DeltaSpec>) -> NextResult<Stats> {
        let found = self.list_runs(activity_id, filters).await?;
        Ok(StatsCalculator::compute(activity_id, found, deltas))
    }

    async fn delete_run(&self, activity_id: &str, timestamp: i64) -> NextResult<()> {
        self.runs
            .lock()
            .expect("runs")
            .retain(|run| !(run.activity_id == activity_id && run.timestamp == timestamp));
        Ok(())
    }

    async fn delete_runs(&self, activity_id: &str) -> NextResult<()> {
        self.runs
            .lock()
            .expect("runs")
            .retain(|run| run.activity_id != activity_id);
        Ok(())
    }

    async fn activity_ids(&self) -> NextResult<Vec<String>> {
        let runs = self.runs.lock().expect("runs");
        let mut ids: Vec<String> = Vec::new();
        for run in runs.iter() {
            if !ids.contains(&run.activity_id) {
                ids.push(run.activity_id.clone());
            }
        }
        Ok(ids)
    }

    async fn export_all(&self) -> NextResult<Vec<Run>> {
        Ok(self.all())
    }

    async fn import_all(&self, incoming: Vec<Run>) -> NextResult<usize> {
        let count = incoming.len();
        let mut runs = self.runs.lock().expect("runs");
        for run in incoming {
            runs.retain(|kept| !(kept.activity_id == run.activity_id && kept.timestamp == run.timestamp));
            runs.push(run);
        }
        Ok(count)
    }
}
