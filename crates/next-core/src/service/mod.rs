//! The service contract: what a service declares, what it receives, and what it returns.

mod contract;
mod downloads;
mod errors;
mod params;

pub use contract::{BlockRunner, ExecutionContext, NextService, ServiceOutput, StepCheck};
pub use downloads::{
    DownloadCheck, DownloadCheckError, DownloadErrorKind, DownloadFuture, DownloadOutcome, DownloadableResource,
    ProgressReporter,
};
pub use errors::{NextError, NextResult};
pub use params::{ParamSpec, ParamType, ServiceParams, SlotSpec};
