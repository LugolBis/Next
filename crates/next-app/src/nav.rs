//! Which screen is open, and how to get back.
//!
//! The Kotlin version used a `NavHost`; here a stack of routes in one signal does the same job: the
//! two top-level pages ("Next" and "Previous") replace each other, every other screen is pushed on
//! top and the back arrow pops it.

use dioxus::prelude::*;

/// The two top-level pages: "Next" = the activities, "Previous" = the dashboards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Next,
    Previous,
}

/// Every screen of the app. `None` as an identifier means "create one".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Activities,
    Dashboards,
    EditActivity(Option<String>),
    Run(String),
    Dashboard(String),
    EditDashboard(Option<String>),
}

impl Route {
    /// The top-level page this route belongs to, which the header highlights.
    pub fn section(&self) -> Section {
        match self {
            Route::Activities | Route::EditActivity(_) | Route::Run(_) => Section::Next,
            Route::Dashboards | Route::Dashboard(_) | Route::EditDashboard(_) => Section::Previous,
        }
    }
}

/// The navigation stack, shared through the context.
#[derive(Clone, Copy)]
pub struct Nav {
    stack: Signal<Vec<Route>>,
}

impl Nav {
    pub fn new() -> Self {
        Self {
            stack: Signal::new(vec![Route::Activities]),
        }
    }

    /// The screen on top.
    pub fn current(&self) -> Route {
        self.stack.read().last().cloned().unwrap_or(Route::Activities)
    }

    /// Opens a screen on top of the current one.
    pub fn push(&mut self, route: Route) {
        self.stack.write().push(route);
    }

    /// Goes back, never past the first screen.
    pub fn pop(&mut self) {
        let mut stack = self.stack.write();
        if stack.len() > 1 {
            stack.pop();
        }
    }

    /// Switches between the two top-level pages without stacking duplicates.
    pub fn switch(&mut self, section: Section) {
        let route = match section {
            Section::Next => Route::Activities,
            Section::Previous => Route::Dashboards,
        };
        *self.stack.write() = vec![route];
    }
}

impl Default for Nav {
    fn default() -> Self {
        Self::new()
    }
}
