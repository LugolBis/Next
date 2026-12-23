//! Exporting and importing a backup.
//!
//! Ported from the backup part of `StorageTest.kt`. The two tests about Android's internal/external
//! file migration have no counterpart: there is one data directory per platform now, so there is no
//! old location to move a file from.

use std::collections::BTreeMap;
use std::sync::Arc;

use next_core::bi::{BiRepository, Run, RunFilters};
use next_core::model::{Activity, Dashboard};
use next_core::testutil::InMemoryBiRepository;
use next_core::time::{Clock, FixedClock};
use next_storage::{
    ActivityRepository, BackupManager, DashboardRepository, ImportReport, JsonActivityRepository,
    JsonDashboardRepository,
};
use tempfile::TempDir;

/// 2026-11-28T13:00:00Z.
const NOW: i64 = 1_795_870_800_000;

fn clock() -> Arc<dyn Clock> {
    Arc::new(FixedClock::at_millis(NOW))
}

fn activity() -> Activity {
    Activity {
        id: "a1".to_string(),
        ..Activity::named("Act")
    }
}

fn dashboard() -> Dashboard {
    // Built once: `Dashboard::new` mints fresh widget identifiers on every call.
    static DASHBOARD: std::sync::OnceLock<Dashboard> = std::sync::OnceLock::new();
    DASHBOARD
        .get_or_init(|| Dashboard {
            id: "d1".to_string(),
            ..Dashboard::new("Dash", "a1")
        })
        .clone()
}

fn run() -> Run {
    Run::new("a1", 1_000, BTreeMap::from([("T0".to_string(), "x".to_string())]))
}

/// Empty repositories in their own temporary directory.
struct Install {
    _dir: TempDir,
    activities: Arc<JsonActivityRepository>,
    dashboards: Arc<JsonDashboardRepository>,
    bi: Arc<InMemoryBiRepository>,
}

impl Install {
    fn new() -> Self {
        let dir = TempDir::new().expect("dossier temporaire");
        Self {
            activities: Arc::new(JsonActivityRepository::new(
                dir.path().join("activities.json"),
                Vec::new(),
            )),
            dashboards: Arc::new(JsonDashboardRepository::new(dir.path().join("dashboards.json"))),
            bi: Arc::new(InMemoryBiRepository::new()),
            _dir: dir,
        }
    }

    fn manager(&self) -> BackupManager {
        BackupManager::with_clock(
            Arc::clone(&self.activities) as Arc<dyn ActivityRepository>,
            Arc::clone(&self.dashboards) as Arc<dyn DashboardRepository>,
            Arc::clone(&self.bi) as Arc<dyn BiRepository>,
            clock(),
        )
    }
}

/// A backup holding one activity, one dashboard and one run.
async fn full_backup() -> String {
    let install = Install::new();
    install.activities.save(activity()).await.expect("sauvegarde");
    install.dashboards.save(dashboard()).await.expect("sauvegarde");
    install.bi.import_all(vec![run()]).await.expect("import");
    install.manager().export().await.expect("export")
}

#[tokio::test]
async fn exporting_then_importing_into_an_empty_install_restores_everything() {
    let json = full_backup().await;
    let install = Install::new();

    let report = install.manager().import(&json).await.expect("import");

    assert_eq!(
        report,
        ImportReport {
            activities: 1,
            dashboards: 1,
            runs: 1
        }
    );
    assert_eq!(install.activities.get("a1").await, Some(activity()));
    assert_eq!(install.dashboards.get("d1").await, Some(dashboard()));
    assert_eq!(install.bi.export_all().await.expect("export"), vec![run()]);
}

#[tokio::test]
async fn importing_merges_without_deleting_anything() {
    let json = full_backup().await;
    let install = Install::new();
    install
        .activities
        .save(Activity {
            id: "autre".to_string(),
            ..Activity::named("Déjà là")
        })
        .await
        .expect("sauvegarde");

    install.manager().import(&json).await.expect("import");

    let mut ids: Vec<String> = install
        .activities
        .activities()
        .await
        .into_iter()
        .map(|activity| activity.id)
        .collect();
    ids.sort();
    assert_eq!(ids, vec!["a1".to_string(), "autre".to_string()]);
}

#[tokio::test]
async fn a_file_that_is_not_a_next_backup_is_refused_with_no_side_effect() {
    let install = Install::new();
    let manager = install.manager();

    for (text, expected) in [
        ("n'importe quoi", "n'est pas une sauvegarde Next valide"),
        (r#"{"format":"autre"}"#, "n'est pas une sauvegarde Next."),
        (
            r#"{"format":"next-backup","version":99}"#,
            "version plus récente de Next",
        ),
    ] {
        let error = manager
            .import(text)
            .await
            .expect_err(&format!("« {text} » devrait être refusé"));
        assert!(error.to_string().contains(expected), "{error}");
    }
    assert!(install.activities.activities().await.is_empty());
    assert!(install
        .bi
        .list_runs("a1", RunFilters::default())
        .await
        .expect("lecture")
        .is_empty());
}

#[tokio::test]
async fn the_backup_says_when_it_was_made() {
    let json = full_backup().await;

    assert!(json.contains("\"format\": \"next-backup\""));
    assert!(
        json.contains("2026-11-28T14:00:00.000+01:00"),
        "l'instant de l'export, en Europe/Paris"
    );
}
