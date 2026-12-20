//! The BI over a real SQLite database: merging, filtering, statistics, and the file surviving a
//! close-and-reopen.
//!
//! Ported from `RoomDatabaseTest.kt`; `MigrationsTest.kt` is covered by the unit tests of
//! `database.rs`.

use std::collections::BTreeMap;

use next_core::bi::{BiRepository, DeltaSpec, RunFilters};
use next_storage::{NextDatabase, SqliteBiRepository};
use tempfile::TempDir;

fn variables(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn in_memory() -> SqliteBiRepository {
    SqliteBiRepository::new(NextDatabase::in_memory().expect("base en mémoire"))
}

/// The timestamps of the runs of `activity_id`, oldest first.
async fn timestamps(bi: &SqliteBiRepository, activity_id: &str, filters: RunFilters) -> Vec<i64> {
    bi.list_runs(activity_id, filters)
        .await
        .expect("lecture")
        .into_iter()
        .map(|run| run.timestamp)
        .collect()
}

#[tokio::test]
async fn the_composite_key_replaces_the_same_activity_and_timestamp() {
    let bi = in_memory();
    bi.record_run("a", 1, variables(&[("v", "1")])).await.expect("écriture");
    bi.record_run("a", 1, variables(&[("v", "2")])).await.expect("écriture");
    bi.record_run("b", 1, BTreeMap::new()).await.expect("écriture");

    // (a,1) replaced, plus (b,1).
    assert_eq!(bi.export_all().await.expect("export").len(), 2);
    let run = bi
        .list_runs("a", RunFilters::default())
        .await
        .expect("lecture")
        .remove(0);
    assert_eq!(run.variables, variables(&[("v", "2")]));
}

#[tokio::test]
async fn runs_are_filtered_by_time_bounds_and_cut_to_the_most_recent_n_oldest_first() {
    let bi = in_memory();
    for index in 1..=5i64 {
        bi.record_run("a", index * 100, BTreeMap::new())
            .await
            .expect("écriture");
    }
    bi.record_run("autre", 250, BTreeMap::new()).await.expect("écriture");

    assert_eq!(
        timestamps(&bi, "a", RunFilters::default()).await,
        vec![100, 200, 300, 400, 500]
    );
    assert_eq!(
        timestamps(
            &bi,
            "a",
            RunFilters {
                from_millis: Some(200),
                to_millis: Some(400),
                last_n: None,
            }
        )
        .await,
        vec![200, 300, 400]
    );
    assert_eq!(
        timestamps(
            &bi,
            "a",
            RunFilters {
                last_n: Some(2),
                ..RunFilters::default()
            }
        )
        .await,
        vec![400, 500]
    );
}

#[tokio::test]
async fn the_sql_aggregate_gives_the_count_and_the_first_and_last_timestamp() {
    let bi = in_memory();
    for index in 1..=5i64 {
        bi.record_run("a", index * 100, BTreeMap::new())
            .await
            .expect("écriture");
    }

    let all = bi.run_summary("a", RunFilters::default()).await.expect("résumé");
    assert_eq!(
        (all.count, all.first_run_at, all.last_run_at),
        (5, Some(100), Some(500))
    );

    let last_two = bi
        .run_summary(
            "a",
            RunFilters {
                last_n: Some(2),
                ..RunFilters::default()
            },
        )
        .await
        .expect("résumé");
    assert_eq!(
        (last_two.count, last_two.first_run_at, last_two.last_run_at),
        (2, Some(400), Some(500))
    );

    let empty = bi.run_summary("vide", RunFilters::default()).await.expect("résumé");
    assert_eq!((empty.count, empty.first_run_at, empty.last_run_at), (0, None, None));
}

#[tokio::test]
async fn deleting_a_run_an_activity_and_listing_the_activities() {
    let bi = in_memory();
    bi.record_run("a", 1, BTreeMap::new()).await.expect("écriture");
    bi.record_run("a", 2, BTreeMap::new()).await.expect("écriture");
    bi.record_run("b", 1, BTreeMap::new()).await.expect("écriture");

    assert_eq!(
        bi.activity_ids().await.expect("activités"),
        vec!["a".to_string(), "b".to_string()]
    );

    bi.delete_run("a", 1).await.expect("suppression");
    assert_eq!(timestamps(&bi, "a", RunFilters::default()).await, vec![2]);

    bi.delete_runs("a").await.expect("suppression");
    assert_eq!(bi.activity_ids().await.expect("activités"), vec!["b".to_string()]);
}

#[tokio::test]
async fn record_run_merges_the_variables_of_an_existing_run() {
    let bi = in_memory();
    bi.record_run("a", 1_000, variables(&[("T0", "x")]))
        .await
        .expect("écriture");
    bi.record_run("a", 1_000, variables(&[("T_DETECT", "y"), ("T0", "x2")]))
        .await
        .expect("écriture");

    let runs = bi.list_runs("a", RunFilters::default()).await.expect("lecture");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].variables, variables(&[("T0", "x2"), ("T_DETECT", "y")]));
}

#[tokio::test]
async fn run_stats_computes_the_delta_and_the_intervals_from_the_database() {
    let bi = in_memory();
    for (index, ms) in [500i64, 700, 900].iter().enumerate() {
        let t0 = 1_800_000_000_000i64 + index as i64 * 60_000;
        bi.record_run(
            "a",
            t0,
            variables(&[("T0", &t0.to_string()), ("T_DETECT", &(t0 + ms).to_string())]),
        )
        .await
        .expect("écriture");
    }

    let stats = bi
        .run_stats("a", RunFilters::default(), vec![DeltaSpec::new("T0", "T_DETECT")])
        .await
        .expect("statistiques");

    assert_eq!(stats.run_count, 3);
    assert_eq!(stats.deltas[0].series.summary.expect("un résumé").avg, 700.0);
    assert_eq!(stats.intervals.summary.expect("un résumé").avg, 60_000.0);

    let last_two = bi
        .run_stats(
            "a",
            RunFilters {
                last_n: Some(2),
                ..RunFilters::default()
            },
            Vec::new(),
        )
        .await
        .expect("statistiques");
    assert_eq!(last_two.run_count, 2);
    assert_eq!(
        bi.run_summary("a", RunFilters::default()).await.expect("résumé").count,
        3
    );
}

#[tokio::test]
async fn export_all_then_import_all_restores_the_runs() {
    let bi = in_memory();
    bi.record_run("a", 1, variables(&[("k", "v")])).await.expect("écriture");
    let exported = bi.export_all().await.expect("export");

    bi.delete_runs("a").await.expect("suppression");
    assert!(bi
        .list_runs("a", RunFilters::default())
        .await
        .expect("lecture")
        .is_empty());

    assert_eq!(bi.import_all(exported.clone()).await.expect("import"), 1);
    assert_eq!(bi.export_all().await.expect("export"), exported);
}

#[tokio::test]
async fn a_database_at_an_absolute_path_survives_a_close_and_reopen() {
    let dir = TempDir::new().expect("dossier temporaire");
    let file = dir.path().join("files/databases/next.db");
    std::fs::create_dir_all(file.parent().expect("le dossier")).expect("création");

    {
        let bi = SqliteBiRepository::new(NextDatabase::open(&file).expect("ouverture"));
        bi.record_run("a", 42, variables(&[("T0", "x")]))
            .await
            .expect("écriture");
    }

    assert!(file.exists(), "le fichier .db doit exister à l'emplacement demandé");

    let reopened = SqliteBiRepository::new(NextDatabase::open(&file).expect("réouverture"));
    let runs = reopened.list_runs("a", RunFilters::default()).await.expect("lecture");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].variables, variables(&[("T0", "x")]));
}
