//! One module per screen of the application.

pub mod activity_editor;
pub mod activity_list;
pub mod charts;
pub mod dashboard;
pub mod dashboard_editor;
pub mod dashboard_list;
pub mod downloads;
pub mod home;
pub mod run;

use dioxus::prelude::*;

use crate::nav::{Nav, Route};

/// Shows the screen on top of the navigation stack.
#[component]
pub fn Screen() -> Element {
    let nav = use_context::<Nav>();
    match nav.current() {
        Route::Activities => rsx! { activity_list::ActivityListScreen {} },
        Route::Run(id) => rsx! { run::RunScreen { activity_id: id } },
        Route::Dashboards => rsx! { dashboard_list::DashboardListScreen {} },
        Route::Dashboard(id) => rsx! { dashboard::DashboardScreen { dashboard_id: id } },
        Route::EditDashboard(id) => rsx! { dashboard_editor::DashboardEditorScreen { dashboard_id: id } },
        Route::EditActivity(id) => rsx! { activity_editor::ActivityEditorScreen { activity_id: id } },
    }
}
