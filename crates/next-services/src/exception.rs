//! The `exception` service: fails on purpose.

use async_trait::async_trait;
use next_core::service::{
    ExecutionContext, NextError, NextResult, NextService, ParamSpec, ParamType, ServiceOutput, ServiceParams,
};

/// Service `exception`: fails on purpose with the given message.
///
/// Useful to exercise an activity's error handling (resuming, `retry`, logging...). The `text`
/// parameter is an ordinary string: the engine substitutes `$VARIABLE` before the call, exactly as for
/// every other service. Nothing to do here.
pub struct ExceptionService;

#[async_trait]
impl NextService for ExceptionService {
    fn id(&self) -> &'static str {
        "exception"
    }

    fn display_name(&self) -> &'static str {
        "Exception"
    }

    fn description(&self) -> &'static str {
        "Échoue volontairement avec le message fourni."
    }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![ParamSpec::new("text", "Message d'erreur ; peut contenir $VARIABLE").of_type(ParamType::String)]
    }

    async fn execute(&self, _context: &ExecutionContext<'_>, params: &ServiceParams) -> NextResult<ServiceOutput> {
        let text = params.string("text")?.trim().to_string();
        if text.is_empty() {
            return Err(NextError::invalid_parameter("text", "le message ne peut pas être vide"));
        }
        Err(NextError::service_failure(self.id(), text))
    }
}
