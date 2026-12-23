//! Framework-free core of Next.
//!
//! Everything here is plain Rust: no UI toolkit, no platform API, no file system. It holds the
//! data model persisted in JSON, the small expression language, the execution engine that threads
//! variables between service calls, and the BI layer that turns stored runs into statistics.
//!
//! User-facing strings (error messages, labels, service descriptions) are in French on purpose: they
//! are shown as-is by the UI. Identifiers and documentation are in English.

pub mod bi;
pub mod engine;
pub mod expr;
pub mod model;
pub mod permission;
pub mod registry;
pub mod service;
pub mod task;

#[cfg(any(test, feature = "test-util"))]
pub mod testutil;
pub mod time;

pub use registry::ServiceRegistry;
