//! What a browser provides, so that Next runs in Safari and in the other browsers on iOS.
//!
//! Next has no native iOS application. Apple's rules make one expensive to hand out — a certificate to
//! renew, a build to re-sign every seven days — and everything Next needs from a phone, a browser on
//! that same phone already offers: storage that survives, a voice, a microphone, a recognizer, and a
//! screen it can keep awake. This crate is the device layer written against those, behind exactly the
//! traits the Android build implements, so the interface, the engine and the fourteen services are the
//! same code in both.
//!
//! What a browser does **not** offer is written down too, in [`wake`] (no background execution),
//! [`vibration`] (nothing at all on iOS) and [`listener`] (the recognition is the browser's, and leaves
//! the device). The README's "iOS" section says it in the user's words.

#![cfg(target_arch = "wasm32")]

pub mod files;
pub mod listener;
pub mod logger;
pub mod packs;
pub mod speech;
pub mod storage;
pub mod vibration;
pub mod wake;

use std::sync::Arc;

use next_core::permission::AllowAll;
use next_core::time::{Clock, SystemClock};
use next_platform::audio::NoAudioCapture;
use next_platform::download::OfflineDownloader;
use next_platform::{AppPaths, Platform};

pub use listener::BrowserListener;
pub use packs::BrowserPacks;
pub use storage::{BrowserBiRepository, LocalBlob};

/// Everything the browser can do, assembled the way `Platform::detect` assembles a phone's.
///
/// The microphone is [`NoAudioCapture`] on purpose: the web build never opens a capture of its own,
/// because the browser's recognizer opens one for itself (see [`listener`]). The downloader is
/// [`OfflineDownloader`] because there is nothing to download: no language pack, no model.
pub fn platform() -> Platform {
    Platform {
        audio: Arc::new(NoAudioCapture),
        speech: Arc::new(speech::WebSpeech),
        vibration: Arc::new(vibration::WebVibrator),
        background: Arc::new(wake::WebWakeLock::default()),
        downloader: Arc::new(OfflineDownloader),
        // The browser asks the user itself, when the recognizer opens the microphone; there is no
        // permission the app could check beforehand.
        permissions: Arc::new(AllowAll),
        // Files go through `files` instead: a page offers a download, and keeps copies of its own.
        documents: None,
        // Named, not opened: the data lives in the browser's storage, and the screens only show this.
        paths: AppPaths::named("navigateur"),
    }
}

/// The clock the web build runs on: `chrono` reads the browser's own, through `wasmbind`.
pub fn clock() -> Arc<dyn Clock> {
    Arc::new(SystemClock)
}
