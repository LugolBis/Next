//! The entry point of every build: Android, the desktop and the browser all come through here, by way
//! of Dioxus's own trampoline.

fn main() {
    next_app::run();
}
