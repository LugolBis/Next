//! The run: who owns it, what the screen shows of it, and how a failed step is resumed.
//!
//! [`RunController`] is the single owner of the activity being run (one at a time). Unlike a screen, it
//! outlives it — that is what lets a run carry on with the display gone.

pub mod controller;
pub mod state;

pub use controller::RunController;
pub use state::{RowKind, RunState, StepState, StepStatus};
