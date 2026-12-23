//! Import and export: through the device's file browser when there is one, through the app's own
//! directory otherwise.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use next_app::exchange::{self, Offer};
use next_app::AppState;
use next_core::service::{NextError, NextResult};
use next_platform::{AppPaths, DocumentPicker, Platform};

/// A file browser whose user always answers the same thing.
struct Browser {
    answer: NextResult<Option<String>>,
    written: Mutex<Vec<(String, String)>>,
}

impl Browser {
    fn answering(answer: NextResult<Option<&str>>) -> Arc<Self> {
        Arc::new(Self {
            answer: answer.map(|text| text.map(str::to_string)),
            written: Mutex::default(),
        })
    }

    fn answer(&self) -> NextResult<Option<String>> {
        match &self.answer {
            Ok(text) => Ok(text.clone()),
            Err(error) => Err(NextError::ServiceUnavailable(error.to_string())),
        }
    }
}

#[async_trait]
impl DocumentPicker for Browser {
    async fn open(&self) -> NextResult<Option<String>> {
        self.answer()
    }

    async fn save(&self, name: &str, text: &str) -> NextResult<Option<String>> {
        self.written.lock().unwrap().push((name.into(), text.into()));
        self.answer()
    }
}

/// The app over a directory of its own, removed with it.
struct App {
    state: AppState,
    root: PathBuf,
}

impl App {
    fn new(name: &str, documents: Option<Arc<Browser>>) -> Self {
        let root = std::env::temp_dir().join(format!("next-exchange-{}-{name}", std::process::id()));
        let platform = Platform {
            documents: documents.map(|browser| browser as Arc<dyn DocumentPicker>),
            ..Platform::inert(AppPaths::rooted(&root).expect("data directory"))
        };
        let state = AppState::with_platform(platform).expect("state");
        Self { state, root }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[tokio::test]
async fn an_export_goes_where_the_user_chose() {
    let browser = Browser::answering(Ok(Some("Téléchargements/choisi.json")));
    let app = App::new("export", Some(Arc::clone(&browser)));

    let saved = exchange::save(&app.state, "next-backup.json", "{}".into()).await;

    assert_eq!(saved, Ok(Some("Téléchargements/choisi.json".to_string())));
    assert_eq!(
        *browser.written.lock().unwrap(),
        [("next-backup.json".to_string(), "{}".to_string())]
    );
    assert!(!app.root.join("next-backup.json").exists());
}

#[tokio::test]
async fn a_backup_picked_anywhere_is_restored() {
    let source = App::new("import-source", None);
    let backup = source.state.backup().export().await.expect("export");
    let app = App::new("import", Some(Browser::answering(Ok(Some(&backup)))));

    let Ok(Offer::Picked(Some(text))) = exchange::open(&app.state).await else {
        panic!("the picked file was expected");
    };

    assert!(app.state.backup().import(&text).await.is_ok());
}

#[tokio::test]
async fn giving_up_is_not_an_error() {
    let app = App::new("cancel", Some(Browser::answering(Ok(None))));

    assert_eq!(exchange::save(&app.state, "a.json", "{}".into()).await, Ok(None));
    assert!(matches!(exchange::open(&app.state).await, Ok(Offer::Picked(None))));
}

#[tokio::test]
async fn a_file_that_cannot_be_read_says_why() {
    let browser = Browser::answering(Err(NextError::ServiceUnavailable("fichier trop volumineux".into())));
    let app = App::new("failure", Some(browser));

    let error = exchange::open(&app.state).await.err().expect("an error");

    assert!(error.contains("fichier trop volumineux"), "{error}");
}

#[tokio::test]
async fn without_a_browser_the_apps_own_directory_is_offered() {
    let app = App::new("directory", None);
    exchange::save(&app.state, "next-backup.json", "{}".into())
        .await
        .expect("export");

    let Ok(Offer::Listed(names)) = exchange::open(&app.state).await else {
        panic!("the directory's files were expected");
    };

    assert_eq!(names, ["next-backup.json"]);
    assert_eq!(exchange::load(&app.state, &names[0]).await, Ok("{}".to_string()));
}
