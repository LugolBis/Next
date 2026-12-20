//! The recognition engine, behind a trait.

use std::sync::Arc;

use next_core::service::NextResult;

/// What the engine heard. `final_result` marks the end of an utterance, as opposed to a partial guess
/// the engine may still revise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub text: String,
    pub final_result: bool,
}

impl Transcript {
    pub fn partial(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            final_result: false,
        }
    }

    pub fn final_text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            final_result: true,
        }
    }
}

/// One recognition session: samples in, transcripts out. Created per listen, dropped when the listening
/// stops, so the engine frees its buffers.
pub trait Recognizer: Send {
    /// Feeds one frame of 16-bit mono samples and returns what the engine makes of the audio so far.
    /// Returning `None` means "nothing new".
    fn accept(&mut self, samples: &[i16]) -> NextResult<Option<Transcript>>;

    /// Flushes the engine at the end of the audio and returns its last transcript.
    fn finish(&mut self) -> NextResult<Option<Transcript>>;
}

/// Creates recognition sessions for a language.
pub trait SpeechRecognizer: Send + Sync {
    /// Opens a session for `language` (a BCP 47 tag such as `fr-FR`) at `sample_rate`, biased towards
    /// `keywords` when the engine supports a grammar, which makes short words far more reliable.
    fn open(&self, language: &str, sample_rate: u32, keywords: &[String]) -> NextResult<Box<dyn Recognizer>>;

    /// True when `language` can be recognised right now, i.e. its pack is installed.
    fn is_ready(&self, language: &str) -> bool;

    /// A name for the engine, shown in error messages.
    fn engine_name(&self) -> &'static str;
}

/// How the app builds its recognizer.
pub type RecognizerFactory = Arc<dyn SpeechRecognizer>;

/// A recognizer that reports every language as unavailable, used when no engine is compiled in.
pub struct UnavailableRecognizer;

impl SpeechRecognizer for UnavailableRecognizer {
    fn open(&self, _language: &str, _sample_rate: u32, _keywords: &[String]) -> NextResult<Box<dyn Recognizer>> {
        Err(next_core::service::NextError::ServiceUnavailable(
            "Aucun moteur de reconnaissance vocale n'est intégré à cette version de l'application.".into(),
        ))
    }

    fn is_ready(&self, _language: &str) -> bool {
        false
    }

    fn engine_name(&self) -> &'static str {
        "aucun"
    }
}

/// A recognizer driven by a script, for tests: it returns the queued transcripts, one per frame.
#[cfg(any(test, feature = "test-util"))]
pub mod scripted {
    use std::sync::Mutex;

    use next_core::service::NextResult;

    use super::{Recognizer, SpeechRecognizer, Transcript};

    /// Hands out recognizers that replay a fixed script.
    pub struct ScriptedRecognizer {
        script: Mutex<Vec<Vec<Transcript>>>,
    }

    impl ScriptedRecognizer {
        /// One `Vec<Transcript>` per session, replayed one transcript per accepted frame.
        pub fn new(sessions: Vec<Vec<Transcript>>) -> Self {
            Self {
                script: Mutex::new(sessions),
            }
        }
    }

    impl SpeechRecognizer for ScriptedRecognizer {
        fn open(&self, _language: &str, _sample_rate: u32, _keywords: &[String]) -> NextResult<Box<dyn Recognizer>> {
            let mut script = self.script.lock().expect("lock");
            let session = if script.is_empty() {
                Vec::new()
            } else {
                script.remove(0)
            };
            Ok(Box::new(ScriptedSession {
                remaining: session.into_iter().collect(),
            }))
        }

        fn is_ready(&self, _language: &str) -> bool {
            true
        }

        fn engine_name(&self) -> &'static str {
            "scripté"
        }
    }

    struct ScriptedSession {
        remaining: std::collections::VecDeque<Transcript>,
    }

    impl Recognizer for ScriptedSession {
        fn accept(&mut self, _samples: &[i16]) -> NextResult<Option<Transcript>> {
            Ok(self.remaining.pop_front())
        }

        fn finish(&mut self) -> NextResult<Option<Transcript>> {
            Ok(self.remaining.pop_front())
        }
    }
}
