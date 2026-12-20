//! Runtime permissions, named by their platform key.

use std::sync::Arc;

use next_core::permission::PermissionChecker;

/// The permission keys the services ask for. They are Android strings; the Apple implementation maps
/// them onto the matching usage descriptions.
pub mod permission {
    /// Microphone access, needed by the `listener`.
    pub const RECORD_AUDIO: &str = "android.permission.RECORD_AUDIO";
    /// Haptics, needed by `vibrate`.
    pub const VIBRATE: &str = "android.permission.VIBRATE";
    /// Showing the persistent notification of a background run (Android 13+).
    pub const POST_NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";
}

/// Asks for a permission, on top of merely probing it.
pub trait PlatformPermissions: PermissionChecker {
    /// Prompts the user for `permissions` and resolves once the dialog closes. The caller then probes
    /// them again, exactly as the Kotlin version did.
    fn request(&self, permissions: &[&str]);

    /// Opens the app's own settings page, the only way out once a permission is permanently denied.
    fn open_app_settings(&self);

    /// True when the system is allowed to suspend the app while it runs in the background (Android's
    /// Doze), which the run screen warns about.
    fn battery_optimized(&self) -> bool {
        false
    }

    /// Opens the battery-optimisation settings.
    fn open_battery_settings(&self) {}
}

/// The checker this build offers.
pub fn default_checker() -> Arc<dyn PermissionChecker> {
    #[cfg(target_os = "android")]
    {
        Arc::new(crate::android::AndroidPermissions)
    }
    #[cfg(target_os = "ios")]
    {
        Arc::new(crate::apple::ApplePermissions)
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        Arc::new(next_core::permission::AllowAll)
    }
}

/// The full permission interface of this build, when it has one.
pub fn default_platform_permissions() -> Option<Arc<dyn PlatformPermissions>> {
    #[cfg(target_os = "android")]
    {
        Some(Arc::new(crate::android::AndroidPermissions))
    }
    #[cfg(target_os = "ios")]
    {
        Some(Arc::new(crate::apple::ApplePermissions))
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        None
    }
}
