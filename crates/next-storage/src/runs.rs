//! The runs the `bi` service records, in SQLite.
//!
//! Filtering and the cheap aggregates are SQLite's job; the statistics are
//! [`next_core::bi::StatsCalculator`]'s. Nothing is computed here.

use std::collections::BTreeMap;

use async_trait::async_trait;
use next_core::bi::{BiRepository, DeltaSpec, Run, RunFilters, RunSummary, Stats, StatsCalculator};
use next_core::service::NextResult;
use rusqlite::{params, Connection};

use crate::database::NextDatabase;

/// [`BiRepository`] over the `runs` table.
pub struct SqliteBiRepository {
    database: NextDatabase,
}

impl SqliteBiRepository {
    pub fn new(database: NextDatabase) -> Self {
        Self { database }
    }
}

/// `{"T0":"…","T_DETECT":"…"}`, the compact JSON stored in `variables_json`.
fn encode(variables: &BTreeMap<String, String>) -> String {
    serde_json::to_string(variables).unwrap_or_else(|_| "{}".to_string())
}

/// A row written by an older build, or by hand, must never take the whole dashboard down: an
/// unreadable mapping reads as an empty one.
fn decode(text: &str) -> BTreeMap<String, String> {
    serde_json::from_str(text).unwrap_or_default()
}

fn read_run(row: &rusqlite::Row<'_>) -> rusqlite::Result<Run> {
    let variables: String = row.get(2)?;
    Ok(Run::new(row.get::<_, String>(0)?, row.get::<_, i64>(1)?, decode(&variables)))
}

/// The filtered runs, oldest first: the window is taken from the *most recent* ones, then reversed.
fn select_runs(connection: &Connection, activity_id: &str, filters: &RunFilters) -> rusqlite::Result<Vec<Run>> {
    let mut statement = connection.prepare_cached(
        "SELECT id_activity, timestamp, variables_json FROM (
             SELECT id_activity, timestamp, variables_json FROM runs
             WHERE id_activity = ?1 AND timestamp BETWEEN ?2 AND ?3
             ORDER BY timestamp DESC
             LIMIT ?4
         ) ORDER BY timestamp ASC",
    )?;
    let rows = statement.query_map(
        params![activity_id, filters.from(), filters.to(), filters.limit()],
        read_run,
    )?;
    rows.collect()
}

#[async_trait]
impl BiRepository for SqliteBiRepository {
    async fn record_run(
        &self,
        activity_id: &str,
        timestamp: i64,
        variables: BTreeMap<String, String>,
    ) -> NextResult<()> {
        let activity_id = activity_id.to_string();
        self.database
            .with(move |connection| {
                let transaction = connection.transaction()?;
                // Two `bi` steps in one execution share a run: the new variables complete the old ones.
                let existing: Option<String> = transaction
                    .query_row(
                        "SELECT variables_json FROM runs WHERE id_activity = ?1 AND timestamp = ?2",
                        params![activity_id, timestamp],
                        |row| row.get(0),
                    )
                    .ok();
                let mut merged = existing.as_deref().map(decode).unwrap_or_default();
                merged.extend(variables);
                transaction.execute(
                    "INSERT INTO runs (id_activity, timestamp, variables_json) VALUES (?1, ?2, ?3)
                     ON CONFLICT (id_activity, timestamp) DO UPDATE SET variables_json = excluded.variables_json",
                    params![activity_id, timestamp, encode(&merged)],
                )?;
                transaction.commit()
            })
            .await
    }

    async fn list_runs(&self, activity_id: &str, filters: RunFilters) -> NextResult<Vec<Run>> {
        let activity_id = activity_id.to_string();
        self.database
            .with(move |connection| select_runs(connection, &activity_id, &filters))
            .await
    }

    async fn run_summary(&self, activity_id: &str, filters: RunFilters) -> NextResult<RunSummary> {
        let activity_id = activity_id.to_string();
        self.database
            .with(move |connection| {
                connection.query_row(
                    "SELECT COUNT(*), MIN(timestamp), MAX(timestamp) FROM (
                         SELECT timestamp FROM runs
                         WHERE id_activity = ?1 AND timestamp BETWEEN ?2 AND ?3
                         ORDER BY timestamp DESC
                         LIMIT ?4
                     )",
                    params![activity_id, filters.from(), filters.to(), filters.limit()],
                    |row| {
                        Ok(RunSummary {
                            count: row.get::<_, i64>(0)? as usize,
                            first_run_at: row.get(1)?,
                            last_run_at: row.get(2)?,
                        })
                    },
                )
            })
            .await
    }

    async fn run_stats(
        &self,
        activity_id: &str,
        filters: RunFilters,
        deltas: Vec<DeltaSpec>,
    ) -> NextResult<Stats> {
        let runs = self.list_runs(activity_id, filters).await?;
        Ok(StatsCalculator::compute(activity_id, runs, deltas))
    }

    async fn delete_run(&self, activity_id: &str, timestamp: i64) -> NextResult<()> {
        let activity_id = activity_id.to_string();
        self.database
            .with(move |connection| {
                connection
                    .execute(
                        "DELETE FROM runs WHERE id_activity = ?1 AND timestamp = ?2",
                        params![activity_id, timestamp],
                    )
                    .map(|_| ())
            })
            .await
    }

    async fn delete_runs(&self, activity_id: &str) -> NextResult<()> {
        let activity_id = activity_id.to_string();
        self.database
            .with(move |connection| {
                connection
                    .execute("DELETE FROM runs WHERE id_activity = ?1", params![activity_id])
                    .map(|_| ())
            })
            .await
    }

    async fn activity_ids(&self) -> NextResult<Vec<String>> {
        self.database
            .with(|connection| {
                let mut statement =
                    connection.prepare_cached("SELECT DISTINCT id_activity FROM runs ORDER BY id_activity")?;
                let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
                rows.collect()
            })
            .await
    }

    async fn export_all(&self) -> NextResult<Vec<Run>> {
        self.database
            .with(|connection| {
                let mut statement = connection.prepare_cached(
                    "SELECT id_activity, timestamp, variables_json FROM runs ORDER BY id_activity, timestamp",
                )?;
                let rows = statement.query_map([], read_run)?;
                rows.collect()
            })
            .await
    }

    async fn import_all(&self, runs: Vec<Run>) -> NextResult<usize> {
        if runs.is_empty() {
            return Ok(0);
        }
        self.database
            .with(move |connection| {
                let transaction = connection.transaction()?;
                {
                    let mut statement = transaction.prepare(
                        "INSERT INTO runs (id_activity, timestamp, variables_json) VALUES (?1, ?2, ?3)
                         ON CONFLICT (id_activity, timestamp) DO UPDATE SET variables_json = excluded.variables_json",
                    )?;
                    for run in &runs {
                        statement.execute(params![run.activity_id, run.timestamp, encode(&run.variables)])?;
                    }
                }
                transaction.commit()?;
                Ok(runs.len())
            })
            .await
    }
}
