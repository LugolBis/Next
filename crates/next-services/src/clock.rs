//! The `clock` service: the current instant.

use std::sync::Arc;

use async_trait::async_trait;
use next_core::service::{ExecutionContext, NextResult, NextService, ParamSpec, ServiceOutput, ServiceParams};
use next_core::time::{Clock, Timestamps};

/// Service `clock`: returns the current instant as its **output**. Name the step's output variable
/// (e.g. `T0`) to reuse it afterwards (`$T0`, the `bi` service, dashboards...).
///
/// Parameters: `format` (`ISO` by default, or `EPOCH_MILLIS`) and `zone` (`Europe/Paris` by default,
/// `UTC`...).
pub struct ClockService {
    clock: Arc<dyn Clock>,
}

impl ClockService {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }
}

#[async_trait]
impl NextService for ClockService {
    fn id(&self) -> &'static str {
        "clock"
    }

    fn display_name(&self) -> &'static str {
        "Clock"
    }

    fn description(&self) -> &'static str {
        "Renvoie l'heure courante (Europe/Paris par défaut) ; à stocker dans une variable de sortie, ex. T0."
    }

    /// Renvoie l'heure courante.
    fn has_output(&self) -> bool {
        true
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        Timestamps::output_params()
    }

    async fn execute(&self, _context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        Ok(ServiceOutput::value(Timestamps::format_with(self.clock.now(), params)?))
    }
}
