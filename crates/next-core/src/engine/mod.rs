//! The execution engine: variable scoping, parameter resolution, static validation and the run itself.

mod activity_engine;
mod events;
mod failure;
mod scope_walker;
mod validator;
mod variable_name_list;
mod variable_resolver;

pub use activity_engine::ActivityEngine;
pub use events::ExecutionEvent;
pub use failure::{FailureDecision, FailureHandler, StepFailure};
pub use scope_walker::{ScopeVisit, ScopeWalker};
pub use validator::{ActivityValidator, ValidationIssue};
pub use variable_name_list::VariableNameList;
pub use variable_resolver::VariableResolver;
