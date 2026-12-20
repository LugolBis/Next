//! The local SQLite database and its migrations.
//!
//! ⚠️ ABSOLUTE RULE (persistence): any schema change means bumping [`DATABASE_VERSION`] **and**
//! adding an explicit step to [`MIGRATIONS`]. Dropping and recreating the tables is forbidden —
//! the user's runs are data they can never get back. [`NextDatabase::open`] refuses to touch a file
//! it cannot migrate instead of destroying it, and the test `rejects_a_future_schema` keeps that
//! guarantee honest.

use std::path::Path;
use std::sync::Arc;

use next_core::service::{NextError, NextResult};
use rusqlite::Connection;
use tokio::sync::Mutex;

/// Current schema version. Increment it in the same commit as the migration that reaches it.
pub const DATABASE_VERSION: u32 = 1;

/// A migration from `from` to `from + 1`.
type Step = (u32, fn(&Connection) -> rusqlite::Result<()>);

/// The ordered migration registry. Version 1 is the initial schema.
///
/// Example to copy when the schema changes (adding a `note` column, 1 → 2):
/// ```ignore
/// fn add_note_column(connection: &Connection) -> rusqlite::Result<()> {
///     connection.execute_batch("ALTER TABLE runs ADD COLUMN note TEXT NOT NULL DEFAULT ''")
/// }
/// const MIGRATIONS: &[Step] = &[(0, create_initial_schema), (1, add_note_column)];
/// ```
const MIGRATIONS: &[Step] = &[(0, create_initial_schema)];

/// Table `runs`: one row per activity execution recorded by the `bi` service, with the composite
/// primary key `(id_activity, timestamp)`.
fn create_initial_schema(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS runs (
             id_activity   TEXT    NOT NULL,
             timestamp     INTEGER NOT NULL,
             variables_json TEXT   NOT NULL,
             PRIMARY KEY (id_activity, timestamp)
         );
         CREATE INDEX IF NOT EXISTS runs_by_time ON runs (id_activity, timestamp DESC);",
    )
}

/// The application database. Cloneable: every clone shares the one connection, serialised by a mutex,
/// which is what SQLite wants from a mobile app anyway.
#[derive(Clone)]
pub struct NextDatabase {
    connection: Arc<Mutex<Connection>>,
}

impl NextDatabase {
    /// Opens (creating it if needed) the database at `path` and migrates it to [`DATABASE_VERSION`].
    pub fn open(path: impl AsRef<Path>) -> NextResult<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| storage_error(format!("Impossible de créer {} : {error}", parent.display())))?;
        }
        let connection = Connection::open(path).map_err(|error| storage_error(error.to_string()))?;
        Self::prepare(connection)
    }

    /// An in-memory database, for the tests.
    pub fn in_memory() -> NextResult<Self> {
        let connection = Connection::open_in_memory().map_err(|error| storage_error(error.to_string()))?;
        Self::prepare(connection)
    }

    fn prepare(connection: Connection) -> NextResult<Self> {
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .and_then(|()| connection.pragma_update(None, "foreign_keys", true))
            .map_err(|error| storage_error(error.to_string()))?;
        migrate(&connection)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// Runs `work` against the connection while holding the lock. The closure is synchronous because
    /// rusqlite is; SQLite statements on a local file are short enough for that to be the right trade.
    pub(crate) async fn with<T>(&self, work: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> NextResult<T> {
        let mut guard = self.connection.lock().await;
        work(&mut guard).map_err(|error| storage_error(error.to_string()))
    }
}

/// Brings the schema up to [`DATABASE_VERSION`], one explicit step at a time.
fn migrate(connection: &Connection) -> NextResult<()> {
    let mut version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map(|value: i64| value.max(0) as u32)
        .map_err(|error| storage_error(error.to_string()))?;

    if version > DATABASE_VERSION {
        // A file written by a newer build. Refuse rather than lose the runs.
        return Err(storage_error(format!(
            "Base de données créée par une version plus récente de Next (schéma {version}, \
             cette version gère {DATABASE_VERSION}). Mettez l'application à jour."
        )));
    }

    while version < DATABASE_VERSION {
        let step = MIGRATIONS
            .iter()
            .find(|(from, _)| *from == version)
            .ok_or_else(|| storage_error(format!("Migration manquante pour le schéma {version}")))?;
        step.1(connection).map_err(|error| {
            storage_error(format!(
                "Échec de la migration du schéma {version} vers {} : {error}",
                version + 1
            ))
        })?;
        version += 1;
        connection
            .pragma_update(None, "user_version", version as i64)
            .map_err(|error| storage_error(error.to_string()))?;
    }
    Ok(())
}

fn storage_error(detail: impl Into<String>) -> NextError {
    NextError::ServiceUnavailable(detail.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_a_new_database_to_the_current_version() {
        let database = NextDatabase::in_memory().expect("open");
        let connection = database.connection.blocking_lock();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("version");
        assert_eq!(version as u32, DATABASE_VERSION);
    }

    #[test]
    fn every_version_below_the_current_one_has_a_migration() {
        for version in 0..DATABASE_VERSION {
            assert!(
                MIGRATIONS.iter().any(|(from, _)| *from == version),
                "migration {version} → {} manquante",
                version + 1
            );
        }
    }

    #[test]
    fn rejects_a_future_schema_instead_of_dropping_it() {
        let connection = Connection::open_in_memory().expect("open");
        connection
            .pragma_update(None, "user_version", (DATABASE_VERSION + 1) as i64)
            .expect("bump");
        let error = migrate(&connection).expect_err("should refuse");
        assert!(error.to_string().contains("plus récente"), "{error}");
    }
}
