//! Opening a database left behind by the Kotlin version of Next.
//!
//! A phone that has run an older Next keeps its data: on Android the app's own directory survives an
//! update, and the app-specific external directory often survives an uninstall too. The Kotlin app
//! used *the very same path* for its database, so the Rust build opens a Room file — another schema,
//! and a `user_version` Room set itself. Until this was handled, such a file stopped the app from
//! starting at all: the user saw "Next n'a pas pu démarrer" and no way out but clearing the data.

use next_storage::NextDatabase;
use rusqlite::Connection;
use tempfile::TempDir;

/// A database as Room leaves it: its bookkeeping table, a `runs` table of another shape, and the
/// schema version Room wrote.
fn write_room_database(path: &std::path::Path, version: i64) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    let connection = Connection::open(path).expect("open");
    connection
        .execute_batch(
            "CREATE TABLE room_master_table (id INTEGER PRIMARY KEY, identity_hash TEXT);
             INSERT INTO room_master_table VALUES (42, 'c0ffee');
             CREATE TABLE runs (
                 uid          INTEGER PRIMARY KEY AUTOINCREMENT,
                 activityName TEXT NOT NULL,
                 startedAt    INTEGER NOT NULL
             );
             INSERT INTO runs (activityName, startedAt) VALUES ('Démo', 1700000000);",
        )
        .expect("schéma Room");
    connection
        .pragma_update(None, "user_version", version)
        .expect("user_version");
}

#[test]
fn a_room_database_does_not_stop_the_app_from_starting() {
    let dir = TempDir::new().expect("dossier");
    let file = dir.path().join("databases/next.db");
    write_room_database(&file, 3);

    let database = NextDatabase::open(&file);
    assert!(
        database.is_ok(),
        "une base Room doit être mise de côté, pas empêcher le démarrage : {:?}",
        database.err()
    );
}

#[test]
fn a_room_database_is_kept_aside_rather_than_destroyed() {
    let dir = TempDir::new().expect("dossier");
    let file = dir.path().join("databases/next.db");
    write_room_database(&file, 3);

    NextDatabase::open(&file).expect("ouverture");

    let kept = file.with_extension("db.legacy");
    assert!(kept.exists(), "l'ancienne base doit être conservée à côté");
    let connection = Connection::open(&kept).expect("ouvrir la copie");
    let rows: i64 = connection
        .query_row("SELECT count(*) FROM room_master_table", [], |row| row.get(0))
        .expect("la copie garde le contenu Room");
    assert_eq!(rows, 1);
}

/// The guarantee the quarantine must not weaken: a file that really is Next's own, written by a
/// newer build, is still refused. Moving it aside and starting fresh would hide the user's runs
/// behind a `.legacy` file the app never reads again; refusing tells them to update instead.
#[test]
fn a_future_next_database_is_still_refused() {
    let dir = TempDir::new().expect("dossier");
    let file = dir.path().join("databases/next.db");
    std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");

    let connection = Connection::open(&file).expect("open");
    connection
        .execute_batch(
            "CREATE TABLE runs (
                 id_activity    TEXT    NOT NULL,
                 timestamp      INTEGER NOT NULL,
                 variables_json TEXT    NOT NULL,
                 note           TEXT    NOT NULL DEFAULT '',
                 PRIMARY KEY (id_activity, timestamp)
             );",
        )
        .expect("schéma Next, version suivante");
    connection.pragma_update(None, "user_version", 99).expect("version");
    drop(connection);

    let error = match NextDatabase::open(&file) {
        Ok(_) => panic!("une base Next plus récente doit être refusée"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("plus récente"), "{error}");
    assert!(
        !file.with_extension("db.legacy").exists(),
        "une base Next ne doit jamais être mise de côté : ses runs seraient perdus de vue"
    );
    assert!(file.exists(), "le fichier doit rester en place");
}
