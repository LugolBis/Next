//! The iOS and macOS specifics: haptics, the microphone permission and the `audio` background mode.
//!
//! Apple grants the microphone through `AVAudioSession`, which `cpal` already drives, and keeps a
//! capturing app alive through the `audio` background mode declared in `Info.plist` — so there is no
//! foreground service to start, only a session to keep open. This module therefore maps the Android
//! permission keys onto what Apple actually gates and leaves the rest as no-ops.

use std::time::Duration;

use next_core::permission::PermissionChecker;
use next_core::service::NextResult;

use crate::background::BackgroundSession;
use crate::permissions::{permission, PlatformPermissions};
use crate::vibration::Vibrator;

/// Haptics through `AudioServicesPlaySystemSound`, the only vibration an app may trigger on iOS. The
/// system decides the pattern, so the requested duration becomes a count of taps.
#[derive(Debug, Default, Clone, Copy)]
pub struct AppleVibrator;

/// The system sound identifier for a vibration.
#[cfg(target_os = "ios")]
const K_SYSTEM_SOUND_ID_VIBRATE: u32 = 4095;

/// One system vibration lasts roughly this long, which is how a duration becomes a tap count.
const TAP_MILLIS: u128 = 400;

#[cfg(target_os = "ios")]
extern "C" {
    fn AudioServicesPlaySystemSound(inSystemSoundID: u32);
}

impl Vibrator for AppleVibrator {
    fn vibrate(&self, duration: Duration) -> NextResult<()> {
        let taps = (duration.as_millis() / TAP_MILLIS).max(1);
        #[cfg(target_os = "ios")]
        for _ in 0..taps {
            // Safety: a plain C call into AudioToolbox, which takes no pointer.
            unsafe { AudioServicesPlaySystemSound(K_SYSTEM_SOUND_ID_VIBRATE) };
        }
        #[cfg(not(target_os = "ios"))]
        let _ = taps;
        Ok(())
    }

    fn cancel(&self) {
        // A system vibration cannot be cut short; it is one short tap.
    }

    fn has_vibrator(&self) -> bool {
        cfg!(target_os = "ios")
    }
}

/// Permissions as Apple gates them.
#[derive(Debug, Default, Clone, Copy)]
pub struct ApplePermissions;

impl PermissionChecker for ApplePermissions {
    fn is_granted(&self, permission: &str) -> bool {
        match permission {
            // The microphone prompt is raised by AVAudioSession when the capture starts, so the
            // listener reports it through its own "indisponible" error rather than a gate here.
            permission::RECORD_AUDIO => true,
            // Haptics and notifications need no runtime grant to the extent Next uses them.
            _ => true,
        }
    }
}

impl PlatformPermissions for ApplePermissions {
    fn request(&self, _permissions: &[&str]) {
        // AVAudioSession raises the prompt itself when the capture starts.
    }

    fn open_app_settings(&self) {
        // Opening Settings needs the UI layer's `UIApplication`; the app wires it in `next-app`.
    }
}

/// The `audio` background mode: nothing to start, since the capture session holds the app awake as long
/// as `Info.plist` declares the mode.
#[derive(Debug, Default, Clone, Copy)]
pub struct AppleBackgroundSession;

impl BackgroundSession for AppleBackgroundSession {
    fn start(&self, _activity_id: &str, _activity_name: &str) -> NextResult<()> {
        Ok(())
    }

    fn update(&self, _progress: &str) {}

    fn stop(&self) {}

    fn is_running(&self) -> bool {
        false
    }
}
