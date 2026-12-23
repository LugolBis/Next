//! The voice, through the browser's own speech synthesis.

use async_trait::async_trait;
use futures::channel::oneshot;
use next_core::service::{NextError, NextResult};
use next_platform::speech::SpeechSynthesizer;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

/// `window.speechSynthesis`, absent in no iOS browser worth naming but checked all the same.
fn synthesis() -> Option<web_sys::SpeechSynthesis> {
    web_sys::window()?.speech_synthesis().ok()
}

/// Reads text aloud with the voices the device already has.
///
/// The voices are the system's, so which languages exist is up to the phone, not to Next. Safari needs
/// the page to have been touched at least once before it will speak: the first `speaker` step of a run
/// the user started by tapping "Démarrer" is fine, a run started any other way is not.
#[derive(Debug, Default, Clone, Copy)]
pub struct WebSpeech;

#[async_trait]
impl SpeechSynthesizer for WebSpeech {
    async fn speak(&self, text: &str, rate: f32, language: &str) -> NextResult<()> {
        let (done, spoken) = oneshot::channel::<Result<(), String>>();
        let text = text.to_owned();
        let language = language.to_owned();

        // The browser objects are not `Send`; they live in a task of their own and report back through
        // the channel, which is all the caller's future holds.
        wasm_bindgen_futures::spawn_local(async move {
            let Some(synthesis) = synthesis() else {
                let _ = done.send(Err("Ce navigateur n'a pas de synthèse vocale.".into()));
                return;
            };
            let utterance = match web_sys::SpeechSynthesisUtterance::new_with_text(&text) {
                Ok(utterance) => utterance,
                Err(_) => {
                    let _ = done.send(Err("Texte impossible à prononcer.".into()));
                    return;
                }
            };
            utterance.set_lang(&language);
            utterance.set_rate(rate);

            let (finished, wait) = oneshot::channel::<Result<(), String>>();
            let finished = std::rc::Rc::new(std::cell::RefCell::new(Some(finished)));

            let on_end = {
                let finished = finished.clone();
                Closure::<dyn FnMut(web_sys::SpeechSynthesisEvent)>::new(move |_event| {
                    if let Some(sender) = finished.borrow_mut().take() {
                        let _ = sender.send(Ok(()));
                    }
                })
            };
            let on_error = {
                let finished = finished.clone();
                Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new(move |event: wasm_bindgen::JsValue| {
                    if let Some(sender) = finished.borrow_mut().take() {
                        let reason = js_sys::Reflect::get(&event, &wasm_bindgen::JsValue::from_str("error"))
                            .ok()
                            .and_then(|value| value.as_string())
                            .unwrap_or_else(|| "interrompue".to_string());
                        let _ = sender.send(Err(format!("La voix s'est arrêtée ({reason}).")));
                    }
                })
            };
            utterance.set_onend(Some(on_end.as_ref().unchecked_ref()));
            utterance.set_onerror(Some(on_error.as_ref().unchecked_ref()));

            synthesis.speak(&utterance);
            let outcome = wait.await.unwrap_or(Ok(()));

            // The handlers are cleared before the closures go, so the browser cannot call freed code.
            utterance.set_onend(None);
            utterance.set_onerror(None);
            drop((on_end, on_error));

            let _ = done.send(outcome);
        });

        match spoken.await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(message)) => Err(NextError::ServiceUnavailable(message)),
            // The future was dropped: the run was stopped, and the voice is silenced below.
            Err(_) => Ok(()),
        }
    }

    fn release(&self) {
        if let Some(synthesis) = synthesis() {
            synthesis.cancel();
        }
    }
}
