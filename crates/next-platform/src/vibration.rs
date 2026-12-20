//! Haptics: a timed vibration the "Arrêter" button can cut short.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use next_core::service::{NextError, NextResult};

/// Makes the device vibrate.
pub trait Vibrator: Send + Sync {
    /// Starts a vibration lasting `duration`. It returns at once; the caller waits and then calls
    /// [`Vibrator::cancel`], so dropping the future stops the motor.
    fn vibrate(&self, duration: Duration) -> NextResult<()>;

    /// Stops any vibration. A no-op when none is running.
    fn cancel(&self);

    /// True when the device has a vibration motor.
    fn has_vibrator(&self) -> bool {
        true
    }
}

/// No motor: desktop builds and the tests. It records what it was asked for, which the tests assert on.
#[derive(Debug, Default)]
pub struct NoVibrator {
    /// Total milliseconds asked for, so a test can check the service computed the right duration.
    requested_millis: AtomicU32,
}

impl NoVibrator {
    /// Milliseconds asked for since this vibrator was created.
    pub fn requested_millis(&self) -> u32 {
        self.requested_millis.load(Ordering::SeqCst)
    }
}

impl Vibrator for NoVibrator {
    fn vibrate(&self, duration: Duration) -> NextResult<()> {
        self.requested_millis
            .fetch_add(duration.as_millis() as u32, Ordering::SeqCst);
        Ok(())
    }

    fn cancel(&self) {}

    fn has_vibrator(&self) -> bool {
        false
    }
}

/// A vibrator that reports there is none, so the service fails the way it does on a tablet without one.
#[derive(Debug, Default, Clone, Copy)]
pub struct MissingVibrator;

impl Vibrator for MissingVibrator {
    fn vibrate(&self, _duration: Duration) -> NextResult<()> {
        Err(NextError::ServiceUnavailable(
            "Cet appareil n'a pas de vibrator".into(),
        ))
    }

    fn cancel(&self) {}

    fn has_vibrator(&self) -> bool {
        false
    }
}

/// The vibrator this build offers.
pub fn default_vibrator() -> Arc<dyn Vibrator> {
    #[cfg(target_os = "android")]
    {
        Arc::new(crate::android::AndroidVibrator)
    }
    #[cfg(target_os = "ios")]
    {
        Arc::new(crate::apple::AppleVibrator)
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        Arc::new(NoVibrator::default())
    }
}
