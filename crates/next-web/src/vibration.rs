//! Vibration, where the browser allows it at all.

use std::time::Duration;

use next_core::service::{NextError, NextResult};
use next_platform::vibration::Vibrator;
use wasm_bindgen::JsValue;

/// True when this browser exposes the Vibration API. **Safari does not**, on any iOS version: there is
/// no way for a web page to vibrate an iPhone, so the `vibrate` service reports itself unavailable
/// rather than pretending. Chrome and Firefox on Android do support it.
fn supported() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let navigator = window.navigator();
    js_sys::Reflect::has(&navigator, &JsValue::from_str("vibrate")).unwrap_or(false)
}

/// The vibration motor as a browser offers it: one call with a duration, nothing to cancel it with
/// beyond asking for zero.
#[derive(Debug, Default, Clone, Copy)]
pub struct WebVibrator;

impl Vibrator for WebVibrator {
    fn vibrate(&self, duration: Duration) -> NextResult<()> {
        if !supported() {
            return Err(NextError::ServiceUnavailable(
                "Ce navigateur ne peut pas faire vibrer l'appareil (c'est le cas de Safari sur iOS).".into(),
            ));
        }
        let millis = duration.as_millis().min(u32::MAX as u128) as u32;
        let navigator = web_sys::window()
            .ok_or_else(|| NextError::ServiceUnavailable("Page sans fenêtre.".into()))?
            .navigator();
        if !navigator.vibrate_with_duration(millis) {
            return Err(NextError::ServiceUnavailable(
                "Le navigateur a refusé de faire vibrer l'appareil.".into(),
            ));
        }
        Ok(())
    }

    fn cancel(&self) {
        if supported() {
            if let Some(window) = web_sys::window() {
                // Zero is how the API stops a vibration that is still running.
                window.navigator().vibrate_with_duration(0);
            }
        }
    }

    fn has_vibrator(&self) -> bool {
        supported()
    }
}
