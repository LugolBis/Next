//! The run screen's rows, put through Dioxus's real diff.
//!
//! `crates/next-runtime/tests/run_rows.rs` checks the invariant directly — no two rows share an id.
//! This one checks that the invariant is the right one, by building the keyed list the run screen
//! builds and making Dioxus diff two renders of it. That diff is where the application died:
//!
//! ```text
//! assertion `left == right` failed: keyed siblings must each have a unique key
//!   left: 14   right: 10
//! ```
//!
//! A VirtualDom panicking inside `rebuild`/`render_immediate` is exactly what the browser showed, so
//! a green run here means the screen survives being redrawn — which is all "Démarrer" does.

use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;

/// The ids of one demo's rows, as `RunController::steps_of` lays them out: a loop, its two slot
/// headers, its steps, then a second loop with a nested one. The slot ids are the fixed ones —
/// `<bloc>/<slot>` — not the bare slot names that collided.
fn row_ids() -> Vec<String> {
    [
        "loop-1",
        "loop-1/body",
        "say-1",
        "wait-1",
        "loop-1/stopWhen",
        "condition-1",
        "say-2",
        "loop-2",
        "loop-2/body",
        "loop-3",
        "loop-3/body",
        "say-3",
        "loop-2/stopWhen",
        "loop-3/stopWhen",
    ]
    .iter()
    .map(|id| id.to_string())
    .collect()
}

/// The bare slot names the run screen used to produce: "body" three times, "stopWhen" three times.
fn colliding_ids() -> Vec<String> {
    [
        "loop-1",
        "body",
        "say-1",
        "wait-1",
        "stopWhen",
        "condition-1",
        "say-2",
        "loop-2",
        "body",
        "loop-3",
        "body",
        "say-3",
        "stopWhen",
        "stopWhen",
    ]
    .iter()
    .map(|id| id.to_string())
    .collect()
}

/// Renders the ids as keyed siblings, the way the run screen renders its rows, and redraws once so
/// Dioxus has two trees to diff.
fn diff_keyed(ids: Vec<String>) {
    let mut dom = VirtualDom::new_with_props(
        |props: Rows| {
            let ids = props.ids.clone();
            rsx! {
                div {
                    for id in ids {
                        div { key: "{id}", "{id}" }
                    }
                }
            }
        },
        Rows { ids },
    );
    dom.rebuild(&mut NoOpMutations);
    dom.mark_dirty(ScopeId::APP);
    dom.render_immediate(&mut NoOpMutations);
}

#[derive(Props, Clone, PartialEq)]
struct Rows {
    ids: Vec<String>,
}

#[test]
fn the_rows_of_a_demo_survive_a_redraw() {
    diff_keyed(row_ids());
}

/// Proves the test above is actually watching for something: the ids the screen used to build make
/// Dioxus panic, with the message the browser showed.
#[test]
fn the_old_bare_slot_names_still_bring_dioxus_down() {
    let crash = std::panic::catch_unwind(|| diff_keyed(colliding_ids()));
    let payload = crash.expect_err("Dioxus doit refuser deux frères de même clé");
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    assert!(message.contains("unique key"), "panique inattendue : {message}");
}
