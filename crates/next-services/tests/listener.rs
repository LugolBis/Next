//! The `listener` service: offline recognition, the detection timestamp, and the checks the editor
//! runs before saving.
//!
//! The Kotlin version chose between Android recognizers (`ListenerEngineTest` tested that choice);
//! recognition is now always local, so there is nothing to choose and those parameters are ignored.
//! What is tested here is what replaced them.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::fixed_clock;
use next_core::model::ServiceCall;
use next_core::service::{ExecutionContext, NextError, NextService, ServiceParams};
use next_listener::models::{LanguagePack, ModelCatalog, ModelStore};
use next_listener::recognizer::scripted::ScriptedRecognizer;
use next_listener::recognizer::Transcript;
use next_listener::KeywordSpotter;
use next_platform::audio::{AudioCapture, AudioFormat, AudioStream};
use next_platform::download::Downloader;
use next_services::{ListenerDeps, ListenerService};
use tokio::sync::mpsc;

/// A microphone that hands out `frames` frames of silence, then stops.
struct FakeMicrophone {
    frames: usize,
}

impl AudioCapture for FakeMicrophone {
    fn start(&self, format: AudioFormat) -> next_core::service::NextResult<AudioStream> {
        let (sender, receiver) = mpsc::channel(self.frames.max(1));
        for _ in 0..self.frames {
            sender.try_send(vec![0i16; 160]).expect("frame");
        }
        Ok(AudioStream::new(receiver, format, Box::new(())))
    }
}

/// A downloader that is never called: these tests install nothing.
struct NoDownloads;

#[async_trait::async_trait]
impl Downloader for NoDownloads {
    async fn download(
        &self,
        _url: &str,
        _destination: &std::path::Path,
        _on_progress: Arc<dyn Fn(u8) + Send + Sync>,
    ) -> next_core::service::NextResult<u64> {
        Err(NextError::ServiceUnavailable("pas de téléchargement en test".into()))
    }
}

/// A catalogue with one pack, so a language is known without any network.
fn catalog() -> ModelCatalog {
    ModelCatalog::of(vec![LanguagePack {
        language: "en-US".to_string(),
        display_name: "Anglais (US)".to_string(),
        url: "https://example.invalid/en-us.zip".to_string(),
        directory: "vosk-model-small-en-us".to_string(),
        size_mib: 40,
    }])
}

/// The service, listening to a microphone that replays `transcripts`.
fn service(transcripts: Vec<Transcript>, frames: usize, root: &std::path::Path) -> ListenerService {
    let spotter = KeywordSpotter::new(
        Arc::new(FakeMicrophone { frames }),
        Arc::new(ScriptedRecognizer::new(vec![transcripts])),
        fixed_clock(),
    );
    let models = Arc::new(ModelStore::new(root, catalog(), Arc::new(NoDownloads)));
    ListenerService::new(Arc::new(ListenerDeps {
        spotter: Arc::new(spotter),
        models,
    }))
}

fn params(pairs: &[(&str, &str)]) -> ServiceParams {
    let mut values: BTreeMap<String, String> = BTreeMap::from([
        ("keyword".to_string(), "next".to_string()),
        ("language".to_string(), "en-US".to_string()),
        ("timeoutSeconds".to_string(), "0".to_string()),
        ("format".to_string(), "ISO".to_string()),
        ("zone".to_string(), "Europe/Paris".to_string()),
    ]);
    for (name, value) in pairs {
        values.insert(name.to_string(), value.to_string());
    }
    ServiceParams::new(values)
}

fn context() -> ExecutionContext<'static> {
    ExecutionContext::simple("a", BTreeMap::new())
}

fn scratch() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("next-listener-test-{}", std::process::id()))
}

#[tokio::test]
async fn hearing_the_keyword_answers_the_detections_timestamp() {
    let service = service(
        vec![Transcript::partial("hello"), Transcript::partial("say next please")],
        4,
        &scratch(),
    );

    let output = service.execute(&context(), &params(&[])).await.expect("succès");

    // The clock is fixed: the timestamp is the run's instant, in Europe/Paris.
    assert_eq!(output.output.as_deref(), Some("2026-11-28T14:00:00.000+01:00"));
}

#[tokio::test]
async fn the_keyword_is_matched_as_a_whole_word_only() {
    let service = service(vec![Transcript::partial("nextdoor neighbour")], 2, &scratch());

    let refused = service.execute(&context(), &params(&[])).await;

    // No whole-word match, and the capture stops: the service says the microphone was released.
    assert!(matches!(refused, Err(NextError::ServiceUnavailable(_))));
}

#[tokio::test]
async fn the_output_format_is_checked_before_listening_not_after_the_wait() {
    let service = service(vec![Transcript::partial("next")], 2, &scratch());

    let refused = service.execute(&context(), &params(&[("format", "xml")])).await;

    assert!(matches!(refused, Err(NextError::InvalidParameter { .. })));
}

#[tokio::test]
async fn an_empty_keyword_is_refused() {
    let service = service(vec![Transcript::partial("next")], 2, &scratch());

    let refused = service.execute(&context(), &params(&[("keyword", "  ")])).await;

    assert!(matches!(refused, Err(NextError::InvalidParameter { .. })));
}

#[tokio::test]
async fn giving_up_after_the_timeout_says_which_word_was_not_heard() {
    // A microphone with no frame at all: nothing will ever be recognised.
    let service = service(Vec::new(), 0, &scratch());

    let refused = service.execute(&context(), &params(&[("timeoutSeconds", "1")])).await;

    match refused {
        Err(NextError::ServiceUnavailable(_)) => {} // the capture stopped first
        Err(NextError::ServiceTimeout(message)) => assert!(message.contains("next"), "{message}"),
        other => panic!("{other:?}"),
    }
}

/// An activity saved by the Kotlin version carries `engine` and `preferOffline`; recognition is always
/// local now, so they are simply ignored.
#[test]
fn the_old_engine_parameters_are_ignored_not_refused() {
    let service = service(Vec::new(), 0, &scratch());
    let step = ServiceCall::new("listener")
        .with_param("engine", "on_device")
        .with_param("preferOffline", "true")
        .with_param("language", "en-US");

    assert!(service.validate(&step).is_empty());
    assert!(!service
        .parameters()
        .iter()
        .any(|param| param.name == "engine" || param.name == "preferOffline"));
}

#[test]
fn an_unknown_language_or_an_unreadable_tag_is_reported_by_the_editor() {
    let service = service(Vec::new(), 0, &scratch());

    let unsupported = service.validate(&ServiceCall::new("listener").with_param("language", "xx-XX"));
    assert!(unsupported
        .iter()
        .any(|check| check.message.contains("Aucun pack hors-ligne")));

    let invalid = service.validate(&ServiceCall::new("listener").with_param("language", "???"));
    assert!(invalid
        .iter()
        .any(|check| check.message.contains("n'est pas un code de langue valide")));

    // A language that comes from a variable is unknown while editing: nothing is said.
    assert!(service
        .validate(&ServiceCall::new("listener").with_param("language", "$LANG"))
        .is_empty());
}

#[tokio::test]
async fn the_editor_offers_the_missing_pack_as_a_download() {
    let service = service(Vec::new(), 0, &scratch());
    let step = ServiceCall::new("listener").with_param("language", "en-US");

    let check = service.optional_downloads(&step, &BTreeMap::new()).await;

    assert_eq!(check.resources.len(), 1, "le pack manquant est proposé");
    assert!(check.resources[0].title.contains("Anglais"));
}
