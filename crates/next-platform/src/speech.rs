//! Speech synthesis, behind a trait so a fully offline engine can replace the platform one.

use std::sync::Arc;

use async_trait::async_trait;
use next_core::service::{NextError, NextResult};

/// Reads text aloud. On Android this is `TextToSpeech`, driven through the app's own Kotlin
/// (`crate::android::AndroidSpeech`); on a computer it is the system's voice through the open-source
/// `tts` crate; the web build uses the browser's own voices, in `next-web`. A future offline engine
/// (Piper and a downloadable voice, say) only has to implement this trait.
#[async_trait]
pub trait SpeechSynthesizer: Send + Sync {
    /// Speaks `text` at `rate` (1.0 is normal) and resolves once it has been read. Dropping the future
    /// must silence the voice.
    async fn speak(&self, text: &str, rate: f32, language: &str) -> NextResult<()>;

    /// The longest utterance this engine accepts.
    fn max_input_length(&self) -> usize {
        4_000
    }

    /// Stops any utterance and frees the engine.
    fn release(&self) {}
}

/// No voice: every build without the `speech` feature, and the tests.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoSpeech;

#[async_trait]
impl SpeechSynthesizer for NoSpeech {
    async fn speak(&self, _text: &str, _rate: f32, _language: &str) -> NextResult<()> {
        Err(NextError::ServiceUnavailable(
            "Synthèse vocale indisponible dans cette version de l'application.".into(),
        ))
    }
}

/// The synthesizer this build offers.
pub fn default_synthesizer() -> Arc<dyn SpeechSynthesizer> {
    #[cfg(all(feature = "speech", target_os = "android"))]
    {
        Arc::new(crate::android::AndroidSpeech)
    }
    #[cfg(all(feature = "speech", not(target_os = "android")))]
    {
        Arc::new(platform_tts::PlatformTts::default())
    }
    #[cfg(not(feature = "speech"))]
    {
        Arc::new(NoSpeech)
    }
}

#[cfg(all(feature = "speech", not(target_os = "android")))]
mod platform_tts {
    //! The platform voice through the `tts` crate.

    use std::sync::Mutex;

    use async_trait::async_trait;
    use next_core::service::{NextError, NextResult};
    use tokio::sync::oneshot;

    use super::SpeechSynthesizer;

    /// How long one utterance may take before the service gives up on it.
    const UTTERANCE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

    #[derive(Default)]
    pub struct PlatformTts {
        /// Created lazily on first use and freed by `release`, exactly as the Kotlin version did.
        engine: Mutex<Option<tts::Tts>>,
    }

    impl PlatformTts {
        /// Runs `action` against the engine, creating it when needed.
        fn with_engine<T>(&self, action: impl FnOnce(&mut tts::Tts) -> NextResult<T>) -> NextResult<T> {
            let mut guard = self.engine.lock().expect("lock");
            if guard.is_none() {
                let engine = tts::Tts::default()
                    .map_err(|e| NextError::ServiceUnavailable(format!("Synthèse vocale indisponible : {e}.")))?;
                *guard = Some(engine);
            }
            action(guard.as_mut().expect("just created"))
        }
    }

    #[async_trait]
    impl SpeechSynthesizer for PlatformTts {
        async fn speak(&self, text: &str, rate: f32, _language: &str) -> NextResult<()> {
            let (done_tx, done_rx) = oneshot::channel::<()>();
            let done_tx = Mutex::new(Some(done_tx));

            self.with_engine(|engine| {
                if engine.supported_features().utterance_callbacks {
                    engine
                        .on_utterance_end(Some(Box::new(move |_| {
                            if let Some(tx) = done_tx.lock().expect("lock").take() {
                                let _ = tx.send(());
                            }
                        })))
                        .map_err(|e| NextError::ServiceUnavailable(format!("Synthèse vocale indisponible : {e}.")))?;
                }
                if engine.supported_features().rate {
                    let normal = engine.normal_rate();
                    let clamped = (normal * rate).clamp(engine.min_rate(), engine.max_rate());
                    let _ = engine.set_rate(clamped);
                }
                engine
                    .speak(text, true)
                    .map(|_| ())
                    .map_err(|e| NextError::ServiceUnavailable(format!("Impossible de lancer la lecture : {e}.")))
            })?;

            // Engines without utterance callbacks never resolve the channel; the timeout is the floor.
            let _ = next_core::time::timeout(UTTERANCE_TIMEOUT, done_rx).await;
            Ok(())
        }

        fn release(&self) {
            if let Some(engine) = self.engine.lock().expect("lock").as_mut() {
                let _ = engine.stop();
            }
            *self.engine.lock().expect("lock") = None;
        }
    }

    impl Drop for PlatformTts {
        fn drop(&mut self) {
            self.release();
        }
    }
}
