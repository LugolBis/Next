//! Spotting a keyword in the microphone stream.
//!
//! The precision this gives: the timestamp is taken the moment the word shows up in a transcript,
//! partial or final. It follows the pronunciation with the engine's own latency (a few hundred
//! milliseconds); it does not mark the acoustic start of the word.

use std::sync::Arc;

use next_core::service::{NextError, NextResult};
use next_core::time::Clock;
use next_platform::audio::{AudioCapture, AudioFormat};
use regex::Regex;

use crate::recognizer::SpeechRecognizer;

/// A keyword that was heard: the `phrase` recognised and `at`, the exact instant of the detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    pub phrase: String,
    pub at: chrono::DateTime<chrono::Utc>,
}

/// Listens to the microphone until it hears a keyword.
pub struct KeywordSpotter {
    audio: Arc<dyn AudioCapture>,
    recognizer: Arc<dyn SpeechRecognizer>,
    clock: Arc<dyn Clock>,
}

impl KeywordSpotter {
    pub fn new(
        audio: Arc<dyn AudioCapture>,
        recognizer: Arc<dyn SpeechRecognizer>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            audio,
            recognizer,
            clock,
        }
    }

    /// True when `language` can be listened to offline right now.
    pub fn is_ready(&self, language: &str) -> bool {
        self.has_microphone() && self.recognizer.is_ready(language)
    }

    /// True when this build and this device can record at all.
    pub fn has_microphone(&self) -> bool {
        self.audio.is_available()
    }

    /// True when a recognition engine is compiled into this build.
    pub fn has_engine(&self) -> bool {
        self.recognizer.engine_name() != "aucun"
    }

    /// The engine's name, for error messages and the About screen.
    pub fn engine_name(&self) -> &'static str {
        self.recognizer.engine_name()
    }

    /// Listens until `keyword` is heard, and returns when it was.
    ///
    /// The microphone is open only while this future lives: dropping it (the "Arrêter" button, or a
    /// timeout) closes the capture and frees the engine.
    pub async fn listen(&self, keyword: &str, language: &str) -> NextResult<Detection> {
        let matcher = keyword_matcher(keyword)?;
        let keywords = vec![keyword.trim().to_lowercase()];

        let mut stream = self.audio.start(AudioFormat::default())?;
        let format = stream.format();
        let mut session = self
            .recognizer
            .open(language, format.sample_rate, &keywords)?;

        while let Some(frame) = stream.next_frame().await {
            if let Some(transcript) = session.accept(&frame)? {
                if matcher.is_match(&transcript.text.to_lowercase()) {
                    // Taken before anything else, so the value is the detection's own instant.
                    let at = self.clock.now();
                    return Ok(Detection {
                        phrase: transcript.text,
                        at,
                    });
                }
            }
        }

        // The capture stopped on its own: the device took the microphone back.
        if let Some(transcript) = session.finish()? {
            if matcher.is_match(&transcript.text.to_lowercase()) {
                return Ok(Detection {
                    phrase: transcript.text,
                    at: self.clock.now(),
                });
            }
        }
        Err(NextError::ServiceUnavailable(
            "L'écoute s'est arrêtée : le microphone a été libéré par le système.".into(),
        ))
    }
}

/// Matches `keyword` as a whole word, case insensitively, the way the Kotlin version did with
/// `\bkeyword\b`.
///
/// `regex` has no `\b` lookaround limitation, so the word boundary is the same; the keyword itself is
/// escaped, since a user may well type a word holding a regex character.
pub fn keyword_matcher(keyword: &str) -> NextResult<Regex> {
    let trimmed = keyword.trim();
    if trimmed.is_empty() {
        return Err(NextError::invalid_parameter("keyword", "ne peut pas être vide"));
    }
    Regex::new(&format!(r"\b{}\b", regex::escape(&trimmed.to_lowercase())))
        .map_err(|e| NextError::invalid_parameter("keyword", format!("mot-clé illisible : {e}")))
}
