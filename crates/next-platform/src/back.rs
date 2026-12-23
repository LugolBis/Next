//! The phone's back button.
//!
//! Only Android has one. What it does belongs to the app, which knows what is open on screen; what this
//! module knows is how to hear about it, and how to leave when there is nothing left to go back to.

use std::sync::Arc;

/// Registers what the back button does; replaces any earlier handler. Until there is one, the system does
/// what it always did. The handler is called on the system's own thread, so it must be cheap and must not
/// touch the interface directly.
pub fn on_back_pressed(handler: Arc<dyn Fn() + Send + Sync>) {
    #[cfg(target_os = "android")]
    {
        crate::android::set_back_handler(handler);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = handler;
    }
}

/// Sends the app to the background, as the back button does on any app's first screen. It is not closed:
/// a run goes on, and coming back finds the same screen.
pub fn leave_app() {
    #[cfg(target_os = "android")]
    {
        crate::android::leave_app();
    }
}
