//! Next's interface, written once in Dioxus: rendered by Android's WebView in the phone app, and by
//! the browser itself in the web build that serves iOS.
//!
//! Identifiers and comments here are in English, like the rest of the codebase; **every string the
//! user reads is in French**, exactly as in the version this one replaces.

pub mod components;
pub mod exchange;
pub mod hooks;
pub mod nav;
pub mod screens;
pub mod state;

use dioxus::prelude::*;

pub use state::AppState;

/// The stylesheet, embedded in the binary: no asset pipeline to set up, and the interface is styled
/// the moment the WebView opens.
const STYLE: &str = include_str!("../assets/next.css");

/// Builds the application and hands it to the platform's renderer.
///
/// On a phone or a computer the Tokio runtime is entered before the interface starts and stays entered
/// for its whole life: the engine, the downloads and SQLite all run on it, off the thread that draws.
/// A browser has no threads to hand out and no runtime to build: the page's own task queue runs
/// everything, and `next_core::task` and `next_core::time` are what the engine waits on there.
pub fn run() {
    // Avant tout le reste : sur un téléphone, une panique Rust ne laisse qu'une boîte de dialogue
    // muette et une ligne dans un journal système qu'il faut un câble et `adb` pour lire. Ce crochet
    // la recopie dans `crash.log`, à côté des données de l'application, d'où elle se récupère en
    // branchant le téléphone. Il ne change rien à la façon dont le processus se termine.
    #[cfg(target_os = "android")]
    next_platform::android::report_panics();

    #[cfg(not(target_arch = "wasm32"))]
    {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("runtime Tokio");
        let _guard = runtime.enter();
        dioxus::launch(Root);
    }
    #[cfg(target_arch = "wasm32")]
    {
        dioxus::launch(Root);
    }
}

/// The root: loads the state once, then shows the current screen.
#[component]
fn Root() -> Element {
    let state = use_resource(|| async { AppState::load().await });

    rsx! {
        style { "{STYLE}" }
        match &*state.read_unchecked() {
            Some(Ok(state)) => rsx! { Shell { state: state.clone() } },
            Some(Err(error)) => rsx! {
                div { class: "fatal",
                    h1 { "Next n'a pas pu démarrer" }
                    p { "{error}" }
                }
            },
            None => rsx! { div { class: "boot", div { class: "spinner" } } },
        }
    }
}

/// Everything below here can reach the state and the navigation through the context.
#[component]
fn Shell(state: AppState) -> Element {
    use_context_provider(|| state);
    let mut nav = use_context_provider(nav::Nav::new);
    // The phone's back button is heard on Android's own thread; the screens are only touched from here.
    use_future(move || async move {
        let (sender, mut presses) = tokio::sync::mpsc::unbounded_channel::<()>();
        next_platform::back::on_back_pressed(std::sync::Arc::new(move || {
            let _ = sender.send(());
        }));
        while presses.recv().await.is_some() {
            if !nav.back() {
                next_platform::back::leave_app();
            }
        }
    });
    rsx! { screens::Screen {} }
}
