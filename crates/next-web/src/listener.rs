//! Hearing the keyword with the browser's own recognizer.
//!
//! On a phone Next listens through Vosk, on a model it installed, with nothing leaving the device. A
//! browser offers no such engine, so the web build uses the Web Speech API instead, which is a
//! different bargain and the app says so: **Safari sends the audio to Apple's servers** to transcribe
//! it, Chrome sends it to Google's. The recognition is no longer offline, and it needs a connection.
//!
//! The API is reached by reflection rather than through `web-sys`, because Safari exposes it only as
//! `webkitSpeechRecognition` and nothing else answers to the unprefixed name.

use std::sync::Arc;

use async_trait::async_trait;
use futures::channel::{mpsc, oneshot};
use futures::{future, StreamExt};
use next_core::service::{NextError, NextResult};
use next_core::time::Clock;
use next_listener::keyword::keyword_matcher;
use next_listener::{Detection, KeywordListener};
use regex::Regex;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

/// What a recognition session reports back.
enum Heard {
    /// A transcript, partial or final.
    Text(String),
    /// The browser closed the session, as Safari does after every pause.
    Ended,
    /// The session failed for good: the error code the browser gave.
    Failed(String),
}

/// `SpeechRecognition`, under whichever name this browser gives it.
fn constructor() -> Option<js_sys::Function> {
    let window = web_sys::window()?;
    for name in ["SpeechRecognition", "webkitSpeechRecognition"] {
        if let Ok(value) = js_sys::Reflect::get(&window, &JsValue::from_str(name)) {
            if value.is_function() {
                return value.dyn_into::<js_sys::Function>().ok();
            }
        }
    }
    None
}

/// True when the page could record at all: no `getUserMedia`, no microphone.
fn has_media_devices() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    js_sys::Reflect::get(&window.navigator(), &JsValue::from_str("mediaDevices"))
        .map(|devices| !devices.is_undefined() && !devices.is_null())
        .unwrap_or(false)
}

/// Everything the recognizer said in one event, partial results included.
fn transcript_of(event: &JsValue) -> Option<String> {
    let results = js_sys::Reflect::get(event, &JsValue::from_str("results")).ok()?;
    let length = js_sys::Reflect::get(&results, &JsValue::from_str("length"))
        .ok()?
        .as_f64()? as u32;
    let mut text = String::new();
    for index in 0..length {
        let Ok(result) = js_sys::Reflect::get_u32(&results, index) else {
            continue;
        };
        let Ok(alternative) = js_sys::Reflect::get_u32(&result, 0) else {
            continue;
        };
        if let Some(part) = js_sys::Reflect::get(&alternative, &JsValue::from_str("transcript"))
            .ok()
            .and_then(|value| value.as_string())
        {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(part.trim());
        }
    }
    Some(text)
}

/// A browser error code that no amount of retrying will fix.
fn is_fatal(code: &str) -> bool {
    matches!(
        code,
        "not-allowed" | "service-not-allowed" | "audio-capture" | "language-not-supported" | "bad-grammar"
    )
}

/// What the user is told for each of those.
fn message_for(code: &str) -> String {
    match code {
        "not-allowed" | "service-not-allowed" => "Le micro a été refusé pour ce site. Autorisez-le dans \
             les réglages du navigateur, puis relancez."
            .into(),
        "audio-capture" => "Aucun micro disponible.".into(),
        "language-not-supported" => "Ce navigateur ne reconnaît pas cette langue.".into(),
        "network" => "La reconnaissance a besoin d'une connexion : ce navigateur transcrit sur ses \
             serveurs, pas sur l'appareil."
            .into(),
        other => format!("La reconnaissance s'est arrêtée ({other})."),
    }
}

/// Calls a no-argument method of a JS object, ignoring whatever it answers.
fn call(target: &JsValue, method: &str) {
    if let Ok(function) = js_sys::Reflect::get(target, &JsValue::from_str(method)) {
        if let Ok(function) = function.dyn_into::<js_sys::Function>() {
            let _ = function.call0(target);
        }
    }
}

/// Runs one recognition session until the keyword is heard, the session fails for good, or the caller
/// drops its half of `found`.
async fn recognize(matcher: Regex, language: String, found: oneshot::Sender<Result<String, String>>) {
    let Some(constructor) = constructor() else {
        let _ = found.send(Err(
            "Ce navigateur ne sait pas reconnaître la parole. Safari (iOS 14.5 et plus), Chrome et Edge \
             le savent."
                .into(),
        ));
        return;
    };
    let recognition = match js_sys::Reflect::construct(&constructor, &js_sys::Array::new()) {
        Ok(recognition) => recognition,
        Err(_) => {
            let _ = found.send(Err("La reconnaissance vocale n'a pas pu démarrer.".into()));
            return;
        }
    };

    let set = |key: &str, value: JsValue| {
        let _ = js_sys::Reflect::set(&recognition, &JsValue::from_str(key), &value);
    };
    set("lang", JsValue::from_str(&language));
    // Partial results are what make the timestamp land on the word rather than on the pause after it.
    set("interimResults", JsValue::TRUE);
    set("continuous", JsValue::TRUE);
    set("maxAlternatives", JsValue::from_f64(1.0));

    let (events, mut incoming) = mpsc::unbounded::<Heard>();
    let on_result = {
        let events = events.clone();
        Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
            if let Some(text) = transcript_of(&event) {
                let _ = events.unbounded_send(Heard::Text(text));
            }
        })
    };
    let on_error = {
        let events = events.clone();
        Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
            let code = js_sys::Reflect::get(&event, &JsValue::from_str("error"))
                .ok()
                .and_then(|value| value.as_string())
                .unwrap_or_else(|| "unknown".to_string());
            let _ = events.unbounded_send(Heard::Failed(code));
        })
    };
    let on_end = {
        let events = events.clone();
        Closure::<dyn FnMut(JsValue)>::new(move |_event: JsValue| {
            let _ = events.unbounded_send(Heard::Ended);
        })
    };
    set("onresult", on_result.as_ref().clone());
    set("onerror", on_error.as_ref().clone());
    set("onend", on_end.as_ref().clone());

    call(&recognition, "start");

    // The sender's own cancellation is what tells us the caller gave up ("Arrêter", or a timeout).
    let mut found = found;
    let outcome = {
        let cancelled = found.cancellation();
        let listening = async {
            loop {
                match incoming.next().await {
                    Some(Heard::Text(text)) => {
                        if matcher.is_match(&text.to_lowercase()) {
                            return Some(Ok(text));
                        }
                    }
                    // Safari ends the session at every pause: start it again, the run is still waiting.
                    Some(Heard::Ended) => call(&recognition, "start"),
                    Some(Heard::Failed(code)) => {
                        if is_fatal(&code) {
                            return Some(Err(message_for(&code)));
                        }
                        log::info!("recognition hiccup: {code}");
                    }
                    None => return None,
                }
            }
        };
        futures::pin_mut!(cancelled, listening);
        match future::select(cancelled, listening).await {
            // The caller dropped its half: nothing to report, and the session is closed below.
            future::Either::Left(((), _)) => None,
            future::Either::Right((outcome, _)) => outcome,
        }
    };

    // Stop before the closures are dropped, so the browser cannot call code that is no longer there.
    call(&recognition, "abort");
    for handler in ["onresult", "onerror", "onend"] {
        let _ = js_sys::Reflect::set(&recognition, &JsValue::from_str(handler), &JsValue::NULL);
    }
    drop((on_result, on_error, on_end));

    if let Some(outcome) = outcome {
        let _ = found.send(outcome);
    }
}

/// The `listener` service's ear in a browser.
pub struct BrowserListener {
    clock: Arc<dyn Clock>,
}

impl BrowserListener {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }
}

#[async_trait]
impl KeywordListener for BrowserListener {
    fn has_microphone(&self) -> bool {
        has_media_devices()
    }

    fn has_engine(&self) -> bool {
        constructor().is_some()
    }

    fn engine_name(&self) -> &'static str {
        "le navigateur"
    }

    fn is_ready(&self, _language: &str) -> bool {
        self.has_microphone() && self.has_engine()
    }

    async fn listen(&self, keyword: &str, language: &str) -> NextResult<Detection> {
        let matcher = keyword_matcher(keyword)?;
        let language = language.to_owned();
        let (found, wait) = oneshot::channel::<Result<String, String>>();

        // The recognizer is not `Send`: it lives in its own task and answers through the channel.
        wasm_bindgen_futures::spawn_local(recognize(matcher, language, found));

        match wait.await {
            // Taken on this side, right when the transcript arrives, like the device path does.
            Ok(Ok(phrase)) => Ok(Detection {
                phrase,
                at: self.clock.now(),
            }),
            Ok(Err(message)) => Err(NextError::ServiceUnavailable(message)),
            Err(_) => Err(NextError::ServiceUnavailable(
                "L'écoute s'est arrêtée avant d'entendre le mot-clé.".into(),
            )),
        }
    }
}
