//! The hooks the screens share.

use dioxus::prelude::*;
use tokio::sync::watch;

/// Turns a repository's change notifications into a signal: every write to the file bumps it, and the
/// resources that read it reload. This is what replaces observing a `Flow` from the Kotlin version.
pub fn use_changes(receiver: watch::Receiver<u64>) -> Signal<u64> {
    let mut revision = use_signal(|| 0u64);
    let receiver = use_hook(move || receiver);
    use_future(move || {
        let mut receiver = receiver.clone();
        async move {
            while receiver.changed().await.is_ok() {
                revision += 1;
            }
        }
    });
    revision
}
