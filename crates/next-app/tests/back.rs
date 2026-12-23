//! The phone's back button: what is open goes first, then the page, and only then the app.

use std::cell::Cell;

use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use next_app::components::{Dialog, Menu};
use next_app::nav::{Nav, Route, Section};

/// What the test needs to reach from outside the interface.
#[derive(Clone, Copy)]
struct Handles {
    nav: Nav,
    dialog: Signal<bool>,
    menu: Signal<bool>,
}

thread_local! {
    static HANDLES: Cell<Option<Handles>> = const { Cell::new(None) };
}

/// A page with a dialog, which may be one that cannot be dismissed, and a menu.
#[component]
fn Page(dismissible: bool) -> Element {
    let nav = use_context_provider(Nav::new);
    let mut dialog = use_signal(|| false);
    let mut menu = use_signal(|| false);
    use_hook(|| HANDLES.set(Some(Handles { nav, dialog, menu })));
    rsx! {
        if dialog() {
            Dialog {
                title: "Dialogue",
                dismissible,
                on_dismiss: move |_| dialog.set(false),
                actions: rsx! {},
            }
        }
        if menu() {
            Menu { on_close: move |_| menu.set(false) }
        }
    }
}

struct Phone {
    dom: VirtualDom,
    handles: Handles,
}

impl Phone {
    fn new(dismissible: bool) -> Self {
        let mut dom = VirtualDom::new_with_props(Page, PageProps { dismissible });
        dom.rebuild(&mut NoOpMutations);
        let handles = HANDLES.take().expect("the page was drawn");
        Self { dom, handles }
    }

    /// Does something to the interface, then lets it redraw.
    fn act<T>(&mut self, action: impl FnOnce(&mut Handles) -> T) -> T {
        let mut handles = self.handles;
        let result = self.dom.in_scope(ScopeId::ROOT, || action(&mut handles));
        self.dom.render_immediate(&mut NoOpMutations);
        result
    }

    fn back(&mut self) -> bool {
        self.act(|handles| handles.nav.back())
    }

    fn route(&mut self) -> Route {
        self.act(|handles| handles.nav.current())
    }
}

#[test]
fn back_leaves_a_run_for_the_main_page_and_only_then_the_app() {
    let mut phone = Phone::new(true);
    phone.act(|handles| handles.nav.push(Route::Run("a".into())));

    assert!(phone.back());
    assert_eq!(phone.route(), Route::Activities);
    assert!(!phone.back(), "the main page has nothing to go back to");
}

#[test]
fn back_goes_through_every_page_that_was_opened() {
    let mut phone = Phone::new(true);
    phone.act(|handles| {
        handles.nav.switch(Section::Previous);
        handles.nav.push(Route::Dashboard("d".into()));
        handles.nav.push(Route::EditDashboard(Some("d".into())));
    });

    assert!(phone.back());
    assert_eq!(phone.route(), Route::Dashboard("d".into()));
    assert!(phone.back());
    assert_eq!(phone.route(), Route::Dashboards);
    assert!(phone.back());
    assert_eq!(phone.route(), Route::Activities);
    assert!(!phone.back());
}

#[test]
fn back_closes_what_is_open_before_leaving_the_page() {
    let mut phone = Phone::new(true);
    phone.act(|handles| handles.nav.push(Route::EditActivity(None)));
    phone.act(|handles| handles.dialog.set(true));
    phone.act(|handles| handles.menu.set(true));

    // The menu came last, so it goes first.
    assert!(phone.back());
    assert_eq!(
        phone.act(|handles| ((handles.dialog)(), (handles.menu)())),
        (true, false)
    );
    assert!(phone.back());
    assert!(!phone.act(|handles| (handles.dialog)()));
    assert_eq!(phone.route(), Route::EditActivity(None));

    assert!(phone.back());
    assert_eq!(phone.route(), Route::Activities);
}

#[test]
fn back_does_nothing_behind_a_dialog_that_must_be_answered() {
    let mut phone = Phone::new(false);
    phone.act(|handles| handles.nav.push(Route::EditActivity(None)));
    phone.act(|handles| handles.dialog.set(true));

    assert!(phone.back());
    assert!(phone.act(|handles| (handles.dialog)()));
    assert_eq!(phone.route(), Route::EditActivity(None));
}
