//! The `wait` service: a pause.

use std::time::Duration;

use async_trait::async_trait;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ParamType, ServiceOutput, ServiceParams,
};

/// Service `wait`: pauses. It also doubles as the smallest example of an extension (see the README).
pub struct WaitService;

#[async_trait]
impl NextService for WaitService {
    fn id(&self) -> &'static str {
        "wait"
    }

    fn display_name(&self) -> &'static str {
        "Wait"
    }

    fn description(&self) -> &'static str {
        "Attend un nombre de secondes."
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![ParamSpec::new("seconds", "Durée de la pause en secondes").of_type(ParamType::Decimal)]
    }

    async fn execute(&self, _context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let seconds = params.double("seconds")?;
        if seconds < 0.0 {
            return Err(NextError::invalid_parameter("seconds", "doit être positif ou nul"));
        }
        // `sleep` is cancel-safe: dropping the future is what makes "Arrêter" work.
        next_core::time::sleep(Duration::from_millis((seconds * 1_000.0) as u64)).await;
        Ok(ServiceOutput::empty())
    }
}
