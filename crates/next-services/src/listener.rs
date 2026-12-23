//! The `listener` service: waits for a keyword and reports when it heard it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use next_core::engine::VariableResolver;
use next_core::model::ServiceCall;
use next_core::service::{
    DownloadCheck, DownloadCheckError, DownloadErrorKind, DownloadOutcome, DownloadableResource, ExecutionContext,
    NextError, NextResult, NextService, ParamSpec, ParamType, ServiceOutput, ServiceParams, StepCheck,
};
use next_core::time::Timestamps;
use next_listener::models::{LanguagePack, PackStatus};
use next_listener::{KeywordListener, PackLibrary};
use next_platform::permissions::permission;

/// The default recognition language.
pub const DEFAULT_LANGUAGE: &str = "en-US";

/// Stable error codes of the language-pack check.
const ERR_LANGUAGE_INVALID: &str = "listener.language_invalid";
const ERR_LANGUAGE_UNSUPPORTED: &str = "listener.language_unsupported";
const ERR_ENGINE_MISSING: &str = "listener.engine_missing";
const ERR_NO_MICROPHONE: &str = "listener.no_microphone";

/// What the listener needs from the rest of the app.
pub struct ListenerDeps {
    /// Whoever can hear the keyword: the offline engine on a phone, the browser's recognizer on the web.
    pub spotter: Arc<dyn KeywordListener>,
    /// Whoever knows which languages can be listened to, and installs their packs.
    pub models: Arc<dyn PackLibrary>,
}

/// Service `listener`: listens to the microphone until it hears a keyword ("next" by default) and
/// returns the detection's timestamp as its **output** (Europe/Paris by default): name the output
/// variable (e.g. `T_DETECT`) to use it afterwards.
///
/// **Background.** This service declares `requires_foreground`, so any activity holding it runs under a
/// platform background session. On Android that is a foreground service of type `microphone`, with a
/// persistent notification and a wake lock, and the listening carries on with the screen off or locked.
/// In the web build it is the screen wake lock, which only holds while the page is in front.
///
/// **Offline in the Android app.** There, recognition runs entirely on the device through the
/// open-source engine compiled into the app (Vosk), on a per-language model Next installs on request:
/// no proprietary speech service, and no network call while listening. When the language pack is
/// missing, saving the activity in the editor offers to download it
/// ([`NextService::optional_downloads`]).
///
/// **Not offline in the web build.** A browser has no engine Next could ship, so there the service
/// uses the browser's own recognizer — which, in Safari and in Chrome, sends the audio to the
/// vendor's servers. The service works the same way and takes the same parameters; what changes is
/// that it needs a connection and that the voice leaves the device. The README's "iOS" section says
/// so plainly, and there is nothing to download: every language the browser accepts reads as ready.
///
/// Precision: the timestamp is taken the moment the word shows up in a transcript, partial or final. It
/// follows the pronunciation with the engine's latency (a few hundred milliseconds); it does not mark
/// the acoustic start of the word.
///
/// Note for activities saved by the Kotlin version: the old `engine` and `preferOffline` parameters
/// selected between Android recognizers and no longer apply, since recognition is always local. They
/// are ignored, and the rest of the step is read as before.
pub struct ListenerService {
    deps: Arc<ListenerDeps>,
}

impl ListenerService {
    pub fn new(deps: Arc<ListenerDeps>) -> Self {
        Self { deps }
    }

    /// The pack `language` needs, as a resource the editor can offer.
    fn resource(&self, pack: &LanguagePack) -> DownloadableResource {
        let models = Arc::clone(&self.deps.models);
        let pack = pack.clone();
        DownloadableResource::new(pack.key(), pack.title(), pack.description(), move |on_progress| {
            let models = Arc::clone(&models);
            let pack = pack.clone();
            Box::pin(async move {
                models.install(&pack, on_progress).await?;
                Ok(DownloadOutcome::Completed)
            })
        })
    }
}

#[async_trait]
impl NextService for ListenerService {
    fn id(&self) -> &'static str {
        "listener"
    }

    fn display_name(&self) -> &'static str {
        "Listener"
    }

    fn description(&self) -> &'static str {
        "Écoute le micro jusqu'à entendre un mot-clé (« next ») et renvoie l'heure de détection (ex. T_DETECT)."
    }

    fn required_permissions(&self) -> Vec<&'static str> {
        vec![permission::RECORD_AUDIO]
    }

    fn requires_foreground(&self) -> bool {
        true
    }

    /// Renvoie l'heure de détection.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        let mut params = vec![
            ParamSpec::new("keyword", "Mot à détecter").defaulting("next"),
            ParamSpec::new(
                "language",
                "Langue de reconnaissance (ex. en-US, fr-FR) ; le pack hors-ligne est téléchargé depuis l'éditeur",
            )
            .defaulting(DEFAULT_LANGUAGE),
            ParamSpec::new("timeoutSeconds", "Abandon après N secondes (0 = attendre indéfiniment)")
                .of_type(ParamType::Int)
                .defaulting("0"),
        ];
        params.extend(Timestamps::output_params());
        params
    }

    fn validate(&self, call: &ServiceCall) -> Vec<StepCheck> {
        let Some(language) = call.param("language") else {
            return Vec::new();
        };
        // A value holding `$` is a variable: unknown while editing, checked when the step runs.
        if language.contains('$') {
            return Vec::new();
        }
        match self.deps.models.status(language) {
            PackStatus::Unsupported => vec![StepCheck::error(format!(
                "Aucun pack hors-ligne pour la langue « {language} ». Langues disponibles : {}.",
                self.deps.models.languages().join(", ")
            ))],
            PackStatus::InvalidTag => vec![StepCheck::error(format!(
                "« {language} » n'est pas un code de langue valide (exemples : fr-FR, en-US)."
            ))],
            _ => Vec::new(),
        }
    }

    async fn optional_downloads(&self, call: &ServiceCall, globals: &BTreeMap<String, String>) -> DownloadCheck {
        // A language that depends on another step's output is unknown while editing: say nothing.
        let language = match call.param("language") {
            None => DEFAULT_LANGUAGE.to_string(),
            Some(raw) => match VariableResolver::resolve(raw, globals) {
                Ok(resolved) => resolved.trim().to_string(),
                Err(_) => return DownloadCheck::none(),
            },
        };
        if language.is_empty() {
            return DownloadCheck::none();
        }

        // A device with no usable microphone will never listen, whatever the pack: say so here, where
        // the user can still change the step, rather than only when the run starts.
        let mut errors = Vec::new();
        if !self.deps.spotter.has_microphone() {
            errors.push(unavailable_microphone());
        }
        if !self.deps.spotter.has_engine() {
            errors.push(unavailable_engine());
        }

        match self.deps.models.status(&language) {
            PackStatus::Installed(_) if errors.is_empty() => DownloadCheck::none(),
            PackStatus::Installed(_) => DownloadCheck::failed(errors),
            PackStatus::Downloadable(pack) => DownloadCheck {
                resources: vec![self.resource(&pack)],
                errors,
            },
            PackStatus::Unsupported => {
                errors.push(
                    DownloadCheckError::new(
                        DownloadErrorKind::InvalidParameter,
                        format!(
                            "Aucun pack hors-ligne pour la langue « {language} ». Langues disponibles : {}.",
                            self.deps.models.languages().join(", ")
                        ),
                    )
                    .with_code(ERR_LANGUAGE_UNSUPPORTED)
                    .with_param("language"),
                );
                DownloadCheck::failed(errors)
            }
            PackStatus::InvalidTag => {
                errors.push(
                    DownloadCheckError::new(
                        DownloadErrorKind::InvalidParameter,
                        format!("« {language} » n'est pas un code de langue valide (exemples : fr-FR, en-US)."),
                    )
                    .with_code(ERR_LANGUAGE_INVALID)
                    .with_param("language"),
                );
                DownloadCheck::failed(errors)
            }
        }
    }

    async fn execute(&self, _context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let keyword = params.string("keyword")?.trim().to_string();
        if keyword.is_empty() {
            return Err(NextError::invalid_parameter("keyword", "ne peut pas être vide"));
        }
        let timeout = params.int("timeoutSeconds")?;
        // Checked before listening: a format mistake must not surface after the wait.
        let format = Timestamps::parse_format(params.string("format")?)?;
        let zone = Timestamps::parse_zone(params.string("zone")?)?;
        let language = params.string("language")?.to_string();

        let heard = if timeout > 0 {
            match next_core::time::timeout(
                Duration::from_secs(timeout as u64),
                self.deps.spotter.listen(&keyword, &language),
            )
            .await
            {
                Ok(result) => result?,
                Err(_) => {
                    return Err(NextError::ServiceTimeout(format!(
                        "Mot « {keyword} » non détecté en {timeout} s"
                    )))
                }
            }
        } else {
            self.deps.spotter.listen(&keyword, &language).await?
        };

        Ok(ServiceOutput::value(Timestamps::format(heard.at, format, zone)))
    }
}

/// The errors the service reports when the device simply cannot listen. Kept as named helpers so the
/// codes stay stable for anything that reads them.
pub fn unavailable_microphone() -> DownloadCheckError {
    DownloadCheckError::new(
        DownloadErrorKind::Unavailable,
        "Aucun microphone utilisable sur cet appareil.",
    )
    .with_code(ERR_NO_MICROPHONE)
}

/// The error for a build with no recognition engine compiled in.
pub fn unavailable_engine() -> DownloadCheckError {
    DownloadCheckError::new(
        DownloadErrorKind::Unavailable,
        "Aucun moteur de reconnaissance vocale n'est intégré à cette version de l'application.",
    )
    .with_code(ERR_ENGINE_MISSING)
}
