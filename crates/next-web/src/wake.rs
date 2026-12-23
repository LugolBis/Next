//! Keeping a run alive in a browser: the screen wake lock, and nothing more.
//!
//! A web page is not an app: no browser gives it a foreground service, and every one of them suspends
//! or discards a page that is no longer visible. What a page *can* do is ask the screen not to turn
//! off while it is in front — Safari has supported that since iOS 16.4 — which is enough to keep a run
//! going as long as the user leaves Next on screen. The moment the user switches apps or locks the
//! phone, the browser takes the lock back and the run is on its own; Safari then freezes the page and
//! the run stops where it stood.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use next_core::service::NextResult;
use next_platform::background::BackgroundSession;
use wasm_bindgen::{JsCast, JsValue};

thread_local! {
    /// The sentinel the browser hands back, kept so it can be released. A page has one task queue, so
    /// one slot is all there is to guard.
    static SENTINEL: RefCell<Option<JsValue>> = const { RefCell::new(None) };
}

/// True when the browser has the Screen Wake Lock API (iOS 16.4 and up, Chrome, Firefox 126 and up).
fn supported() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    js_sys::Reflect::get(&window.navigator(), &JsValue::from_str("wakeLock"))
        .map(|lock| !lock.is_undefined() && !lock.is_null())
        .unwrap_or(false)
}

/// Asks for the lock, and keeps the sentinel. The request is a promise, so the answer lands later; the
/// run does not wait for it, because the lock is a comfort and not a condition.
fn request() {
    let Some(window) = web_sys::window() else { return };
    let Ok(wake_lock) = js_sys::Reflect::get(&window.navigator(), &JsValue::from_str("wakeLock")) else {
        return;
    };
    let Ok(request) = js_sys::Reflect::get(&wake_lock, &JsValue::from_str("request")) else {
        return;
    };
    let Ok(request) = request.dyn_into::<js_sys::Function>() else {
        return;
    };
    let Ok(promise) = request.call1(&wake_lock, &JsValue::from_str("screen")) else {
        return;
    };
    let Ok(promise) = promise.dyn_into::<js_sys::Promise>() else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(promise).await {
            Ok(sentinel) => SENTINEL.with(|slot| *slot.borrow_mut() = Some(sentinel)),
            // Refused: the page is not visible, or the user's settings forbid it. The run continues.
            Err(_) => log::info!("the browser refused the screen wake lock"),
        }
    });
}

/// Gives the lock back, if one was granted.
fn release() {
    SENTINEL.with(|slot| {
        let Some(sentinel) = slot.borrow_mut().take() else {
            return;
        };
        if let Ok(release) = js_sys::Reflect::get(&sentinel, &JsValue::from_str("release")) {
            if let Ok(release) = release.dyn_into::<js_sys::Function>() {
                let _ = release.call0(&sentinel);
            }
        }
    });
}

/// What a browser can do in place of Android's foreground service: hold the screen awake while the page
/// is in front. [`BackgroundSession::update`] has no notification to write to, so it does nothing.
#[derive(Debug, Default)]
pub struct WebWakeLock {
    running: AtomicBool,
}

impl BackgroundSession for WebWakeLock {
    fn start(&self, _activity_id: &str, _activity_name: &str) -> NextResult<()> {
        self.running.store(true, Ordering::SeqCst);
        if supported() {
            request();
        }
        // Never an error: a run that cannot hold the screen awake still runs.
        Ok(())
    }

    fn update(&self, _progress: &str) {}

    fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        release();
    }

    fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}
