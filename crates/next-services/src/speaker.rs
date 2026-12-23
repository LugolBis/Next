//! The `speaker` service: reads a text aloud.

use std::sync::Arc;

use async_trait::async_trait;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ParamType, ServiceOutput, ServiceParams,
};
use next_platform::SpeechSynthesizer;
use tokio::sync::Mutex;

/// Service `speaker`: reads a text aloud through the platform speech engine, and waits for it to
/// finish.
///
/// The engine is created lazily on first use and freed by [`NextService::release`]. Dropping the future
/// (the "Arrêter" button) silences the voice.
pub struct SpeakerService {
    speech: Arc<dyn SpeechSynthesizer>,
    /// One utterance at a time: an engine has a single progress callback.
    speaking: Mutex<()>,
}

impl SpeakerService {
    pub fn new(speech: Arc<dyn SpeechSynthesizer>) -> Self {
        Self {
            speech,
            speaking: Mutex::new(()),
        }
    }
}

#[async_trait]
impl NextService for SpeakerService {
    fn id(&self) -> &'static str {
        "speaker"
    }

    fn display_name(&self) -> &'static str {
        "Speaker"
    }

    fn description(&self) -> &'static str {
        "Lit un texte à voix haute (synthèse vocale)."
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("text", "Texte à lire ; peut contenir $VARIABLE"),
            ParamSpec::new("speechRate", "Vitesse de lecture (1.0 = normale)")
                .of_type(ParamType::Decimal)
                .defaulting("1.0"),
            ParamSpec::new("language", "Langue de la voix (ex. en-US, fr-FR)").defaulting("en-US"),
        ]
    }

    async fn execute(&self, _context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let text = params.string("text")?.trim().to_string();
        if text.is_empty() {
            return Err(NextError::invalid_parameter("text", "le texte à lire est vide"));
        }
        let max = self.speech.max_input_length();
        if text.chars().count() > max {
            return Err(NextError::invalid_parameter(
                "text",
                format!("texte trop long ({max} caractères maximum)"),
            ));
        }
        let rate = params.double("speechRate")?.clamp(0.25, 4.0) as f32;
        let language = params.string("language")?.to_string();

        let _guard = self.speaking.lock().await;
        self.speech.speak(&text, rate, &language).await?;
        Ok(ServiceOutput::empty())
    }

    fn release(&self) {
        self.speech.release();
    }
}
