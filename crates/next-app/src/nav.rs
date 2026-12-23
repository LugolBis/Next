//! Which screen is open, and how to get back.
//!
//! The Kotlin version used a `NavHost`; here a stack of routes in one signal does the same job: the
//! two top-level pages ("Next" and "Previous") replace each other, every other screen is pushed on
//! top and the back arrow pops it.
//!
//! The phone's own back button goes through [`Nav::back`], which first closes whatever is open on top of
//! the page: a menu or a dialog says so with [`use_back`].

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
    /// What is open on top of the page, the latest last, and how to close it.
    open: CopyValue<Vec<(u64, Callback<()>)>>,
}

impl Nav {
    pub fn new() -> Self {
        Self {
            stack: Signal::new(vec![Route::Activities]),
            open: CopyValue::new(Vec::new()),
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

    /// The phone's back button: closes what is open on top of the page, otherwise leaves the page,
    /// otherwise returns to the main one. False when there is nothing left to go back to, which is the
    /// platform's cue to leave the app.
    pub fn back(&mut self) -> bool {
        let on_top = self.open.read().last().map(|(_, close)| *close);
        if let Some(close) = on_top {
            close.call(());
            return true;
        }
        if self.stack.peek().len() > 1 {
            self.pop();
            return true;
        }
        if *self.stack.peek() == [Route::Activities] {
            return false;
        }
        self.switch(Section::Next);
        true
    }
}

/// While the component that calls this is on screen, going back calls `close` instead of leaving the
/// page. The latest one to appear is the first to go.
pub fn use_back(close: impl FnMut() + 'static) {
    let mut close = close;
    let mut nav = use_context::<Nav>();
    let close = use_callback(move |()| close());
    let id = use_hook(|| {
        let mut open = nav.open.write();
        let id = open.last().map_or(0, |(last, _)| last + 1);
        open.push((id, close));
        id
    });
    use_drop(move || nav.open.write().retain(|(other, _)| *other != id));
}

impl Default for Nav {
    fn default() -> Self {
        Self::new()
    }
}
