//! The JSON files: activities, dashboards, nested blocks and the corrupt-file rescue.
//!
//! Ported from `JsonActivityRepositoryTest.kt`, `NestedStepsPersistenceTest.kt` and the JSON part of
//! `StorageTest.kt`.

use std::path::PathBuf;

use next_core::model::{Activity, Dashboard, SampleActivities, ServiceCall, Variable};
use next_services::DashboardSource;
use next_storage::{ActivityRepository, DashboardRepository, JsonActivityRepository, JsonDashboardRepository};
use tempfile::TempDir;

fn sample() -> Activity {
    Activity {
        id: "a1".to_string(),
        variables: vec![Variable::new("WORD", "hello")],
        steps: vec![ServiceCall {
            id: "s1".to_string(),
            ..ServiceCall::new("speaker").with_param("text", "$WORD").storing("OUT")
        }],
        ..Activity::named("Test")
    }
}

/// A temporary directory and the path of `activities.json` inside it.
fn scratch(name: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("dossier temporaire");
    let file = dir.path().join(name);
    (dir, file)
}

#[tokio::test]
async fn saving_then_reading_back_from_a_new_repository() {
    let (_dir, file) = scratch("activities.json");
    JsonActivityRepository::new(&file, Vec::new())
        .save(sample())
        .await
        .expect("sauvegarde");

    let reloaded = JsonActivityRepository::new(&file, Vec::new());
    assert_eq!(reloaded.get("a1").await, Some(sample()));
    assert!(std::fs::read_to_string(&file)
        .expect("lecture")
        .contains("\"version\": 1"));
}

#[tokio::test]
async fn save_replaces_by_id_and_delete_removes() {
    let (_dir, file) = scratch("activities.json");
    let repo = JsonActivityRepository::new(&file, Vec::new());
    repo.save(sample()).await.expect("sauvegarde");
    repo.save(Activity {
        name: "Renomme".to_string(),
        ..sample()
    })
    .await
    .expect("sauvegarde");

    assert_eq!(
        repo.activities()
            .await
            .into_iter()
            .map(|activity| activity.name)
            .collect::<Vec<String>>(),
        vec!["Renomme".to_string()]
    );

    repo.delete("a1").await.expect("suppression");
    assert_eq!(repo.get("a1").await, None);
    assert!(repo.activities().await.is_empty());
}

#[tokio::test]
async fn a_corrupt_file_is_set_aside_and_the_repository_starts_empty() {
    let (dir, file) = scratch("activities.json");
    std::fs::write(&file, "{ ceci n'est pas du json").expect("écriture");

    assert!(JsonActivityRepository::new(&file, Vec::new())
        .activities()
        .await
        .is_empty());
    assert!(dir.path().join("activities.json.corrupt").exists());
}

#[tokio::test]
async fn a_file_from_a_future_version_is_refused_without_losing_it() {
    let (dir, file) = scratch("activities.json");
    std::fs::write(&file, r#"{"version": 999, "activities": []}"#).expect("écriture");

    assert!(JsonActivityRepository::new(&file, Vec::new())
        .activities()
        .await
        .is_empty());
    assert!(dir.path().join("activities.json.corrupt").exists());
}

#[tokio::test]
async fn with_no_file_the_demo_is_offered() {
    let (_dir, file) = scratch("activities.json");

    let repo = JsonActivityRepository::new(&file, SampleActivities::demo());

    let activities = repo.activities().await;
    assert_eq!(activities.len(), 1);
    assert_eq!(activities[0].id, "demo-activity");
}

// --- Nested blocks ------------------------------------------------------------------------------

#[tokio::test]
async fn nested_loops_make_the_json_round_trip_without_loss() {
    let (_dir, file) = scratch("activities.json");
    let inner = ServiceCall::new("loop")
        .with_param("times", "2")
        .with_param("indexVariable", "J")
        .with_slot("body", vec![ServiceCall::new("speaker").with_param("text", "$I-$J")]);
    let activity = Activity {
        id: "a1".to_string(),
        steps: vec![ServiceCall::new("loop")
            .with_param("times", "2")
            .with_param("indexVariable", "I")
            .with_slot("body", vec![inner])
            .with_slot(
                "stopWhen",
                vec![ServiceCall::new("condition")
                    .with_param("expression", "$I >= 2")
                    .storing("STOP")],
            )],
        ..Activity::named("Boucles")
    };

    JsonActivityRepository::new(&file, Vec::new())
        .save(activity.clone())
        .await
        .expect("sauvegarde");

    assert_eq!(
        JsonActivityRepository::new(&file, Vec::new()).get("a1").await,
        Some(activity)
    );
    assert!(
        std::fs::read_to_string(&file)
            .expect("lecture")
            .contains("\"stopWhen\""),
        "les emplacements sont écrits dans le JSON"
    );
}

#[tokio::test]
async fn a_file_written_before_blocks_existed_is_still_readable() {
    let (_dir, file) = scratch("activities.json");
    std::fs::write(
        &file,
        r#"{"version":1,"activities":[{"id":"a1","name":"Ancien","steps":[{"id":"s1","serviceId":"speaker","params":{"text":"hi"}}]}]}"#,
    )
    .expect("écriture");

    let activity = JsonActivityRepository::new(&file, Vec::new())
        .get("a1")
        .await
        .expect("l'activité");
    let step = activity.steps.first().expect("une étape");

    assert_eq!(step.service_id, "speaker");
    assert!(step.slots.is_empty());
}

// --- dashboards.json ------------------------------------------------------------------------------

#[tokio::test]
async fn the_dashboards_crud_persists_as_json_and_survives_a_new_repository() {
    let (_dir, file) = scratch("dashboards.json");
    let dashboard = Dashboard {
        id: "d1".to_string(),
        ..Dashboard::new("Réaction", "a1")
    };
    JsonDashboardRepository::new(&file)
        .save(dashboard.clone())
        .await
        .expect("sauvegarde");

    let reloaded = JsonDashboardRepository::new(&file);
    assert_eq!(reloaded.get("d1").await, Some(dashboard.clone()));

    reloaded
        .save(Dashboard {
            name: "Renommé".to_string(),
            ..dashboard
        })
        .await
        .expect("sauvegarde");
    assert_eq!(
        reloaded
            .dashboards()
            .await
            .into_iter()
            .map(|dashboard| dashboard.name)
            .collect::<Vec<String>>(),
        vec!["Renommé".to_string()]
    );
    assert_eq!(
        reloaded
            .find_by_id_or_name("renommé")
            .await
            .expect("recherche")
            .map(|dashboard| dashboard.id),
        Some("d1".to_string())
    );

    reloaded.delete("d1").await.expect("suppression");
    assert!(JsonDashboardRepository::new(&file).dashboards().await.is_empty());
    assert!(std::fs::read_to_string(&file)
        .expect("lecture")
        .contains("\"version\": 1"));
}

#[tokio::test]
async fn a_corrupt_dashboards_file_is_set_aside() {
    let (dir, file) = scratch("dashboards.json");
    std::fs::write(&file, "pas du json").expect("écriture");

    assert!(JsonDashboardRepository::new(&file).dashboards().await.is_empty());
    assert!(dir.path().join("dashboards.json.corrupt").exists());
}

/// The web build keeps the same JSON somewhere that is not a file. What follows is that indirection,
/// exercised with a blob held in memory: everything the stores do above it has to behave the same.
mod blobs {
    use std::sync::Mutex;

    use next_core::model::Activity;
    use next_storage::json_store::Blob;
    use next_storage::{ActivityRepository, JsonActivityRepository};

    #[derive(Default)]
    struct MemoryBlob {
        text: Mutex<Option<String>>,
        corrupt: Mutex<Option<String>>,
    }

    impl Blob for MemoryBlob {
        fn read(&self) -> Option<String> {
            self.text.lock().expect("text").clone()
        }

        fn write(&self, text: &str) -> Result<(), String> {
            *self.text.lock().expect("text") = Some(text.to_string());
            Ok(())
        }

        fn keep_corrupt(&self) {
            *self.corrupt.lock().expect("corrupt") = self.text.lock().expect("text").clone();
        }

        fn name(&self) -> String {
            "memory".into()
        }
    }

    fn activity(id: &str, name: &str) -> Activity {
        Activity {
            id: id.to_string(),
            ..Activity::named(name)
        }
    }

    #[tokio::test]
    async fn a_store_on_a_blob_reads_back_what_it_wrote() {
        let blob = std::sync::Arc::new(MemoryBlob::default());
        let repository = JsonActivityRepository::with_blob(Box::new(SharedBlob(blob.clone())), Vec::new());
        repository.save(activity("a1", "Réveil")).await.expect("save");

        assert_eq!(repository.activities().await.len(), 1);
        let written = blob.text.lock().expect("text").clone().expect("something written");
        assert!(written.contains("Réveil"), "the blob holds the JSON: {written}");

        // A second store on the same blob sees it, which is what re-opening the page does.
        let reopened = JsonActivityRepository::with_blob(Box::new(SharedBlob(blob.clone())), Vec::new());
        assert_eq!(reopened.get("a1").await.expect("kept").name, "Réveil");
    }

    #[tokio::test]
    async fn an_empty_blob_offers_the_samples_and_a_broken_one_does_not() {
        let fresh =
            JsonActivityRepository::with_blob(Box::new(MemoryBlob::default()), vec![activity("demo", "Démonstration")]);
        assert_eq!(fresh.activities().await.len(), 1, "a first visit gets the samples");

        let broken = std::sync::Arc::new(MemoryBlob::default());
        broken.write("{ pas du JSON").expect("write");
        let repository =
            JsonActivityRepository::with_blob(Box::new(SharedBlob(broken.clone())), vec![activity("demo", "D")]);
        assert!(
            repository.activities().await.is_empty(),
            "unreadable contents are not replaced by the samples"
        );
        assert!(
            broken.corrupt.lock().expect("corrupt").is_some(),
            "and they are kept aside, as a corrupt file would be"
        );
    }

    /// Lets a test keep a handle on the blob the store owns.
    struct SharedBlob(std::sync::Arc<MemoryBlob>);

    impl Blob for SharedBlob {
        fn read(&self) -> Option<String> {
            self.0.read()
        }

        fn write(&self, text: &str) -> Result<(), String> {
            self.0.write(text)
        }

        fn keep_corrupt(&self) {
            self.0.keep_corrupt()
        }

        fn name(&self) -> String {
            self.0.name()
        }
    }
}
