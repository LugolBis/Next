//! Platform permission probing, abstracted so the core stays testable off-device.

/// Tells whether a platform permission has been granted. Implemented per platform in `next-platform`
/// and faked in tests.
pub trait PermissionChecker: Send + Sync {
    /// `permission` is a platform-specific key, e.g. `android.permission.RECORD_AUDIO`.
    fn is_granted(&self, permission: &str) -> bool;
}

/// Grants everything: the default off-device, where no platform gate exists.
#[derive(Debug, Default, Clone, Copy)]
pub struct AllowAll;

impl PermissionChecker for AllowAll {
    fn is_granted(&self, _permission: &str) -> bool {
        true
    }
}

/// Grants nothing: useful to exercise the engine's permission checks.
#[derive(Debug, Default, Clone, Copy)]
pub struct DenyAll;

impl PermissionChecker for DenyAll {
    fn is_granted(&self, _permission: &str) -> bool {
        false
    }
}
