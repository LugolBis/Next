//! Offline recognition through [Vosk](https://alphacephei.com/vosk/) (Apache-2.0).
//!
//! Vosk streams: it takes 16-bit mono samples and answers continuously, which is exactly what spotting a
//! keyword needs. Each language is one model directory [`crate::ModelStore`] installs, so recognition
//! never leaves the device and needs no proprietary service.
//!
//! Models are loaded once and kept, because loading one takes a second or two; the recognizer objects
//! themselves are created per listen and dropped with it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use next_core::service::{NextError, NextResult};
use vosk::{DecodingState, Model};

use crate::models::{normalize_tag, ModelStore, PackStatus};
use crate::recognizer::{Recognizer, SpeechRecognizer, Transcript};

/// The Vosk engine.
pub struct VoskEngine {
    store: Arc<ModelStore>,
    /// Loaded models, keyed by canonical language tag: loading one is slow, so it is done once.
    models: Mutex<HashMap<String, Arc<Model>>>,
}

impl VoskEngine {
    pub fn new(store: Arc<ModelStore>) -> Self {
        Self {
            store,
            models: Mutex::new(HashMap::new()),
        }
    }

    /// The model for `language`, loading it on first use.
    fn model(&self, language: &str) -> NextResult<Arc<Model>> {
        let key = normalize_tag(language);
        if let Some(model) = self.models.lock().expect("lock").get(&key) {
            return Ok(Arc::clone(model));
        }

        let path = match self.store.status(language) {
            PackStatus::Installed(path) => path,
            PackStatus::Downloadable(_) => {
                return Err(NextError::ServiceUnavailable(format!(
                    "Le pack de langue hors ligne « {language} » est manquant. \
                     Ouvrez l'activity dans l'éditeur et enregistrez-la : Next proposera de le télécharger."
                )))
            }
            PackStatus::Unsupported => {
                return Err(NextError::invalid_parameter(
                    "language",
                    format!("aucun pack hors-ligne pour la langue « {language} » dans cette version de Next"),
                ))
            }
            PackStatus::InvalidTag => {
                return Err(NextError::invalid_parameter(
                    "language",
                    format!("« {language} » n'est pas un code de langue valide (exemples : fr-FR, en-US)"),
                ))
            }
        };

        let model = load_model(&path)?;
        let model = Arc::new(model);
        self.models.lock().expect("lock").insert(key, Arc::clone(&model));
        Ok(model)
    }

    /// Frees the loaded models. Called when the run screen closes, since a model is tens of megabytes.
    pub fn release(&self) {
        self.models.lock().expect("lock").clear();
    }
}

fn load_model(path: &PathBuf) -> NextResult<Model> {
    let as_str = path
        .to_str()
        .ok_or_else(|| NextError::ServiceUnavailable("Chemin du modèle de reconnaissance illisible.".into()))?;
    Model::new(as_str).ok_or_else(|| {
        NextError::ServiceUnavailable(format!(
            "Le modèle de reconnaissance vocale n'a pas pu être chargé ({as_str}). \
             Réinstallez le pack de langue depuis l'éditeur."
        ))
    })
}

impl SpeechRecognizer for VoskEngine {
    fn open(&self, language: &str, sample_rate: u32, keywords: &[String]) -> NextResult<Box<dyn Recognizer>> {
        let model = self.model(language)?;
        let mut recognizer = vosk::Recognizer::new(&model, sample_rate as f32).ok_or_else(|| {
            NextError::ServiceUnavailable("Impossible d'initialiser la reconnaissance vocale.".into())
        })?;
        // Partial results are what makes the detection prompt: the keyword is reported as soon as it
        // shows up, without waiting for the end of the utterance.
        recognizer.set_partial_words(true);
        let _ = keywords;
        Ok(Box::new(VoskSession {
            recognizer,
            // Keeping the model alive matters: the recognizer borrows it.
            _model: model,
            last_partial: String::new(),
        }))
    }

    fn is_ready(&self, language: &str) -> bool {
        matches!(self.store.status(language), PackStatus::Installed(_))
    }

    fn engine_name(&self) -> &'static str {
        "Vosk"
    }
}

/// One listening session.
struct VoskSession {
    recognizer: vosk::Recognizer,
    _model: Arc<Model>,
    /// The last partial transcript, so an unchanged partial is not reported again.
    last_partial: String,
}

impl Recognizer for VoskSession {
    fn accept(&mut self, samples: &[i16]) -> NextResult<Option<Transcript>> {
        match self.recognizer.accept_waveform(samples) {
            Ok(DecodingState::Finalized) => {
                let text = self
                    .recognizer
                    .result()
                    .single()
                    .map(|r| r.text.to_string())
                    .unwrap_or_default();
                self.last_partial.clear();
                Ok((!text.trim().is_empty()).then(|| Transcript::final_text(text)))
            }
            Ok(DecodingState::Running) => {
                let partial = self.recognizer.partial_result().partial.to_string();
                if partial.trim().is_empty() || partial == self.last_partial {
                    return Ok(None);
                }
                self.last_partial = partial.clone();
                Ok(Some(Transcript::partial(partial)))
            }
            Ok(DecodingState::Failed) | Err(_) => Err(NextError::ServiceUnavailable(
                "La reconnaissance vocale a rejeté le flux audio (fréquence d'échantillonnage inattendue ?).".into(),
            )),
        }
    }

    fn finish(&mut self) -> NextResult<Option<Transcript>> {
        let text = self
            .recognizer
            .final_result()
            .single()
            .map(|r| r.text.to_string())
            .unwrap_or_default();
        Ok((!text.trim().is_empty()).then(|| Transcript::final_text(text)))
    }
}
