//! The entry point of every build: Android and iOS call `main` through Dioxus's own trampoline.

fn main() {
    next_app::run();
}
