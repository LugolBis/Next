//! The `vibrate` service: makes the device vibrate.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ParamType, ServiceOutput, ServiceParams,
};
use next_core::time::Clock;
use next_platform::permissions::permission;
use next_platform::Vibrator;

/// The longest vibration allowed, to spare the motor.
const MAX_SECONDS: f64 = 60.0;

/// Service `vibrate`: makes the phone vibrate for the chosen number of seconds.
///
/// Output: the end timestamp, in epoch milliseconds.
pub struct VibrateService {
    vibrator: Arc<dyn Vibrator>,
    clock: Arc<dyn Clock>,
}

impl VibrateService {
    pub fn new(vibrator: Arc<dyn Vibrator>, clock: Arc<dyn Clock>) -> Self {
        Self { vibrator, clock }
    }
}

#[async_trait]
impl NextService for VibrateService {
    fn id(&self) -> &'static str {
        "vibrate"
    }

    fn display_name(&self) -> &'static str {
        "Vibrate"
    }

    fn description(&self) -> &'static str {
        "Fait vibrer le smartphone pendant le nombre de secondes choisi."
    }

    /// Renvoie l'instant où la vibration a commencé.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![ParamSpec::new(
            "seconds",
            "Durée en secondes (décimales autorisées, ex. 0.5), 60 au maximum.",
        )
        .of_type(ParamType::Decimal)
        .defaulting("1")]
    }

    fn required_permissions(&self) -> Vec<&'static str> {
        vec![permission::VIBRATE]
    }

    async fn execute(&self, _context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let seconds = params.double("seconds")?;
        if seconds <= 0.0 {
            return Err(NextError::invalid_parameter("seconds", "doit être strictement positif"));
        }
        if seconds > MAX_SECONDS {
            return Err(NextError::invalid_parameter(
                "seconds",
                "ne peut pas excéder les 60 secondes pour préserver l'intégrité physique de l'appareil.",
            ));
        }
        if !self.vibrator.has_vibrator() {
            return Err(NextError::ServiceUnavailable("Cet appareil n'a pas de vibrator".into()));
        }

        let duration = Duration::from_millis((seconds * 1_000.0) as u64);
        self.vibrator.vibrate(duration)?;
        // Keeps the future alive so cancelling (Stop) cuts the vibration short; the guard stops the
        // motor whichever way this returns.
        let _guard = CancelGuard(Arc::clone(&self.vibrator));
        next_core::time::sleep(duration).await;
        Ok(ServiceOutput::value(self.clock.millis().to_string()))
    }

    fn release(&self) {
        // A safety net: an unexpected end of run never leaves a vibration running.
        self.vibrator.cancel();
    }
}

/// Stops the motor when the step ends, whether it finished or was cancelled.
struct CancelGuard(Arc<dyn Vibrator>);

impl Drop for CancelGuard {
    fn drop(&mut self) {
        self.0.cancel();
    }
}
