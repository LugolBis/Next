//! Keeping a run alive with the screen off.

use std::sync::Arc;

use next_core::service::NextResult;

/// Keeps the process, and the microphone, alive while an activity holding a `requires_foreground`
/// service runs.
///
/// On Android this is a foreground service of type `microphone`: a persistent notification with a
/// "Arrêter" action, plus a bounded partial wake lock. On iOS it is the `audio` background mode, which
/// the capture session keeps alive on its own, plus a local notification so the user can come back.
pub trait BackgroundSession: Send + Sync {
    /// Starts the session for `activity_name`. Fails when the platform refuses (a missing permission, a
    /// background start Android does not allow): the message is shown to the user.
    fn start(&self, activity_id: &str, activity_name: &str) -> NextResult<()>;

    /// Updates the text of the persistent notification ("Loop #3 › Listener").
    fn update(&self, progress: &str);

    /// Stops the session and releases the wake lock.
    fn stop(&self);

    /// True when a background session is running.
    fn is_running(&self) -> bool;
}

/// No background session: desktop builds, where a run simply follows the window.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoBackgroundSession;

impl BackgroundSession for NoBackgroundSession {
    fn start(&self, _activity_id: &str, _activity_name: &str) -> NextResult<()> {
        Ok(())
    }

    fn update(&self, _progress: &str) {}

    fn stop(&self) {}

    fn is_running(&self) -> bool {
        false
    }
}

/// Registers what the persistent notification's "Arrêter" button does. The app passes the run
/// controller's stop; on a platform with no such notification this does nothing.
pub fn on_stop_requested(handler: Arc<dyn Fn() + Send + Sync>) {
    #[cfg(target_os = "android")]
    {
        crate::android::set_stop_handler(handler);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = handler;
    }
}

/// The background session this build offers.
pub fn default_session() -> Arc<dyn BackgroundSession> {
    #[cfg(target_os = "android")]
    {
        Arc::new(crate::android::AndroidBackgroundSession)
    }
    #[cfg(target_os = "ios")]
    {
        Arc::new(crate::apple::AppleBackgroundSession)
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        Arc::new(NoBackgroundSession)
    }
}
