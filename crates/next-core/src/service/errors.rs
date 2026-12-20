//! Every business error of Next. The messages are written for the user and shown on the run screen.

use thiserror::Error;

/// A business error of Next. A service may return any of these from `execute`; anything else it
/// returns is wrapped by the engine in [`NextError::ServiceFailure`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NextError {
    /// The activity refers to a service that is not registered.
    #[error("Service introuvable : « {0} »")]
    ServiceNotFound(String),

    /// A parameter refers to `$NAME` while that variable does not exist (yet).
    #[error("Variable non définie : ${0}")]
    UnresolvedVariable(String),

    /// A parameter is missing, empty, or of the wrong type.
    #[error("Paramètre « {param} » invalide : {detail}")]
    InvalidParameter { param: String, detail: String },

    /// A platform permission the service requires has not been granted.
    #[error("Permission refusée : {0}")]
    PermissionDenied(String),

    /// A system resource is unavailable (speech synthesis down, recognizer missing...).
    #[error("{0}")]
    ServiceUnavailable(String),

    /// The service did not finish within the requested delay.
    #[error("{0}")]
    ServiceTimeout(String),

    /// A `condition` marked `failIfFalse` evaluated to false.
    #[error("Condition non satisfaite : {0}")]
    ConditionNotMet(String),

    /// An unexpected failure raised by a service.
    #[error("Le service « {service_id} » a échoué : {detail}")]
    ServiceFailure { service_id: String, detail: String },
}

impl NextError {
    /// Shorthand for [`NextError::InvalidParameter`].
    pub fn invalid_parameter(param: impl Into<String>, detail: impl Into<String>) -> Self {
        NextError::InvalidParameter {
            param: param.into(),
            detail: detail.into(),
        }
    }

    /// Shorthand for [`NextError::ServiceFailure`].
    pub fn service_failure(service_id: impl Into<String>, detail: impl Into<String>) -> Self {
        NextError::ServiceFailure {
            service_id: service_id.into(),
            detail: detail.into(),
        }
    }

    /// The parameter this error points at, when it points at one. Lets the editor focus the field.
    pub fn param(&self) -> Option<&str> {
        match self {
            NextError::InvalidParameter { param, .. } => Some(param),
            _ => None,
        }
    }
}

/// What every service returns.
pub type NextResult<T> = Result<T, NextError>;
