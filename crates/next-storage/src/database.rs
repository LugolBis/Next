//! The local SQLite database and its migrations.
//!
//! ⚠️ ABSOLUTE RULE (persistence): any schema change means bumping [`DATABASE_VERSION`] **and**
//! adding an explicit step to [`MIGRATIONS`]. Dropping and recreating the tables is forbidden —
//! the user's runs are data they can never get back. [`NextDatabase::open`] refuses to touch a file
//! it cannot migrate instead of destroying it, and the test `rejects_a_future_schema` keeps that
//! guarantee honest.
//!
//! One file is *not* a Next database it cannot migrate: one another program wrote. A phone that has
//! run the Kotlin version of Next keeps that version's data — Android preserves an app's own
//! directory across an update, and the app-specific external directory often survives an uninstall —
//! and Kotlin's Room used this very path. Refusing such a file left the app unable to start at all.
//! [`keep_foreign_file_aside`] moves it next to itself under `*.legacy` and starts a fresh database:
//! nothing is deleted, and the app opens. Only a file that really looks like Next's own, from a
//! build newer than this one, still stops the app — there, refusing is what protects the runs.

use std::path::{Path, PathBuf};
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
        if is_foreign(&connection).unwrap_or(false) {
            // Another program's file. Closing it first matters: the rename below must not leave an
            // open handle pointing at the quarantined copy.
            drop(connection);
            keep_foreign_file_aside(path)?;
            let fresh = Connection::open(path).map_err(|error| storage_error(error.to_string()))?;
            return Self::prepare(fresh);
        }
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

/// The columns every version of Next's own `runs` table has. A later version may add more; it never
/// drops these, so they are what tells Next's file from somebody else's.
const RUNS_COLUMNS: [&str; 3] = ["id_activity", "timestamp", "variables_json"];

/// True when this file was written by another program rather than by Next.
///
/// Conservative on purpose: a file with no table at all is a database Next has just created, or one
/// of its own left empty, so it is *not* foreign and the version check below still applies to it.
/// Only a file that holds tables, and whose tables are not Next's, is moved aside.
fn is_foreign(connection: &Connection) -> rusqlite::Result<bool> {
    let mut statement =
        connection.prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")?;
    let tables: Vec<String> = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<_>>()?;

    if tables.is_empty() {
        return Ok(false);
    }
    // Room, the Kotlin version's ORM, keeps its own bookkeeping table.
    if tables.iter().any(|name| name == "room_master_table") {
        return Ok(true);
    }
    if !tables.iter().any(|name| name == "runs") {
        return Ok(true);
    }
    let mut columns = connection.prepare("SELECT name FROM pragma_table_info('runs')")?;
    let present: Vec<String> = columns
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(!RUNS_COLUMNS
        .iter()
        .all(|wanted| present.iter().any(|name| name == wanted)))
}

/// Moves a database Next did not write next to itself, under `*.legacy`, so the user keeps it and the
/// app can open a fresh one. The write-ahead log travels with it: a stale `-wal` left beside a new
/// file would be read as part of it.
fn keep_foreign_file_aside(path: &Path) -> NextResult<()> {
    let mut aside = path.as_os_str().to_os_string();
    aside.push(".legacy");
    let mut aside = PathBuf::from(aside);
    // Never overwrite an earlier rescue: this should not happen twice, but losing it if it does
    // would defeat the point of keeping it.
    let mut attempt = 2;
    while aside.exists() {
        let mut next = path.as_os_str().to_os_string();
        next.push(format!(".legacy.{attempt}"));
        aside = PathBuf::from(next);
        attempt += 1;
    }
    log::warn!(
        "{} was not written by Next; keeping it as {} and starting a new database.",
        path.display(),
        aside.display()
    );
    std::fs::rename(path, &aside)
        .map_err(|error| storage_error(format!("Impossible de mettre l'ancienne base de côté : {error}")))?;
    for suffix in ["-wal", "-shm"] {
        let mut companion = path.as_os_str().to_os_string();
        companion.push(suffix);
        let companion = PathBuf::from(companion);
        if companion.exists() {
            let mut target = aside.as_os_str().to_os_string();
            target.push(suffix);
            let _ = std::fs::rename(&companion, PathBuf::from(target));
        }
    }
    Ok(())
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
