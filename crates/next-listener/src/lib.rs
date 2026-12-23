//! Offline keyword spotting, and the language packs it needs.
//!
//! The `listener` service waits for a keyword and reports *when* it heard it. Everything specific to a
//! recognition engine sits behind [`SpeechRecognizer`], so the service itself knows only about
//! microphone frames and transcripts.
//!
//! The engine shipped with Next is [Vosk](https://alphacephei.com/vosk/) (Apache-2.0): it streams, it
//! runs entirely on the device, and each language is one downloadable archive of a few tens of
//! megabytes. [`ModelCatalog`] and [`ModelStore`] offer those packs in the editor and install them under
//! the app's data directory, so recognition works with no network and no proprietary service.

pub mod keyword;
pub mod models;
pub mod recognizer;

#[cfg(feature = "vosk")]
pub mod vosk_engine;

pub use keyword::{Detection, KeywordListener, KeywordSpotter};
pub use models::{InstalledModel, LanguagePack, ModelCatalog, ModelStore, PackLibrary, PackStatus};
pub use recognizer::{Recognizer, RecognizerFactory, SpeechRecognizer, Transcript, UnavailableRecognizer};
