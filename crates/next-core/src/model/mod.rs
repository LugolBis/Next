//! The data model persisted in `activities.json` and `dashboards.json`, plus pure operations on it.

mod activity;
mod dashboard;
mod samples;
mod step_tree;

pub use activity::{new_id, Activity, ServiceCall, Variable};
pub use dashboard::{ChartKind, Dashboard, DashboardFilters, Widget, WidgetType};
pub use samples::SampleActivities;
pub use step_tree::{AddRow, MoveTarget, SlotRow, StepRow, StepTree, TreeRow};
