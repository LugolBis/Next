//! Everything Next needs from the device, behind traits.
//!
//! The core and the services never touch a platform API: they take these traits. Each has a portable
//! implementation where the Rust ecosystem provides one (microphone through `cpal`, speech synthesis
//! through `tts`, downloads through `ureq`) and a no-op implementation used off-device and in tests.
//! The Android specifics that no crate covers (vibration, runtime permissions, the foreground service
//! that keeps the microphone alive with the screen off) live in [`android`].
//!
//! There is no iOS module: Next reaches iPhones as a web page, and what a browser provides is
//! implemented against these same traits in `next-web`.

pub mod audio;
pub mod back;
pub mod background;
pub mod documents;
pub mod download;
pub mod paths;
pub mod permissions;
pub mod speech;
pub mod vibration;

#[cfg(target_os = "android")]
pub mod android;

pub use audio::{AudioCapture, AudioFormat, AudioStream, NoAudioCapture};
pub use background::{BackgroundSession, NoBackgroundSession};
pub use documents::DocumentPicker;
pub use download::{Downloader, HttpDownloader, OfflineDownloader};
pub use paths::AppPaths;
pub use permissions::{permission, PlatformPermissions};
pub use speech::{NoSpeech, SpeechSynthesizer};
pub use vibration::{NoVibrator, Vibrator};

/// The capabilities an app assembles once and hands to the services.
pub struct Platform {
    pub audio: std::sync::Arc<dyn AudioCapture>,
    pub speech: std::sync::Arc<dyn SpeechSynthesizer>,
    pub vibration: std::sync::Arc<dyn Vibrator>,
    pub background: std::sync::Arc<dyn BackgroundSession>,
    pub downloader: std::sync::Arc<dyn Downloader>,
    pub permissions: std::sync::Arc<dyn next_core::permission::PermissionChecker>,
    /// `None` where there is no file browser to open: the app then works from its own directory.
    pub documents: Option<std::sync::Arc<dyn DocumentPicker>>,
    pub paths: AppPaths,
}

impl Platform {
    /// The capabilities of the device this binary runs on, with `paths` rooted at the app's data
    /// directory.
    pub fn detect(paths: AppPaths) -> Self {
        Self {
            audio: audio::default_capture(),
            speech: speech::default_synthesizer(),
            vibration: vibration::default_vibrator(),
            background: background::default_session(),
            downloader: download::default_downloader(),
            permissions: permissions::default_checker(),
            documents: documents::default_document_picker(),
            paths,
        }
    }

    /// Capabilities that do nothing, for tests and for a build without the device features.
    pub fn inert(paths: AppPaths) -> Self {
        use std::sync::Arc;
        Self {
            audio: Arc::new(NoAudioCapture),
            speech: Arc::new(NoSpeech),
            vibration: Arc::new(NoVibrator::default()),
            background: Arc::new(NoBackgroundSession),
            downloader: Arc::new(OfflineDownloader),
            permissions: Arc::new(next_core::permission::AllowAll),
            documents: None,
            paths,
        }
    }
}
