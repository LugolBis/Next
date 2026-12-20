//! The tree of steps: walking it, editing it, and the rows the editor draws from it.
//!
//! Ported from `StepTreeTest.kt`. The real `loop` lives in `next-services`, so the slots here come
//! from a stand-in with the same two slots; `next-services`' own tests check the service itself.

use next_core::model::{ServiceCall, StepTree, TreeRow};
use next_core::service::SlotSpec;
use next_core::testutil::{condition_step, simple_loop, step};

/// The slots of the real `loop`: "Répéter" and "Arrêter quand".
fn slots_of(service_id: &str) -> Vec<SlotSpec> {
    if service_id == "loop" {
        vec![
            SlotSpec::new("body", "Répéter", ""),
            SlotSpec::new("stopWhen", "Arrêter quand", ""),
        ]
    } else {
        Vec::new()
    }
}

/// `a ; outer{ b ; inner{ c ; d } }`
struct Tree {
    a: ServiceCall,
    b: ServiceCall,
    c: ServiceCall,
    d: ServiceCall,
    inner: ServiceCall,
    outer: ServiceCall,
    steps: Vec<ServiceCall>,
}

fn tree() -> Tree {
    let a = step("probe");
    let b = step("probe");
    let c = step("probe");
    let d = step("probe");
    let inner = simple_loop("1", vec![c.clone(), d.clone()]);
    let outer = simple_loop("1", vec![b.clone(), inner.clone()]);
    let steps = vec![a.clone(), outer.clone()];
    Tree {
        a,
        b,
        c,
        d,
        inner,
        outer,
        steps,
    }
}

fn step_rows(rows: &[TreeRow]) -> Vec<&next_core::model::StepRow> {
    rows.iter()
        .filter_map(|row| match row {
            TreeRow::Step(step) => Some(step),
            _ => None,
        })
        .collect()
}

fn slot_rows(rows: &[TreeRow]) -> usize {
    rows.iter().filter(|row| matches!(row, TreeRow::Slot(_))).count()
}

fn add_rows(rows: &[TreeRow]) -> usize {
    rows.iter().filter(|row| matches!(row, TreeRow::Add(_))).count()
}

fn ids_of_slot(steps: &[ServiceCall], owner: &str, slot: &str) -> Vec<String> {
    StepTree::find(steps, owner)
        .expect("le bloc")
        .slots
        .get(slot)
        .expect("l'emplacement")
        .iter()
        .map(|step| step.id.clone())
        .collect()
}

#[test]
fn a_depth_first_walk_in_execution_order() {
    let t = tree();
    let ids: Vec<String> = StepTree::all_steps(&t.steps)
        .into_iter()
        .map(|step| step.id)
        .collect();

    assert_eq!(
        ids,
        vec![
            t.a.id.clone(),
            t.outer.id.clone(),
            t.b.id.clone(),
            t.inner.id.clone(),
            t.c.id.clone(),
            t.d.id.clone()
        ]
    );
    assert_eq!(StepTree::count(&t.steps), 6);
    assert_eq!(StepTree::find(&t.steps, &t.d.id), Some(t.d.clone()));
    assert_eq!(StepTree::find(&t.steps, "inconnu"), None);
}

#[test]
fn update_changes_a_nested_step() {
    let t = tree();
    let updated = StepTree::update(&t.steps, &t.d.id, &|step: &ServiceCall| {
        step.clone().storing("Z")
    });

    assert_eq!(
        StepTree::find(&updated, &t.d.id).expect("l'étape").output_variable,
        Some("Z".to_string())
    );
}

#[test]
fn remove_takes_the_step_and_everything_inside_it() {
    let t = tree();
    // a, outer, b remain.
    assert_eq!(StepTree::count(&StepTree::remove(&t.steps, &t.inner.id)), 3);
    assert_eq!(StepTree::find(&StepTree::remove(&t.steps, &t.c.id), &t.c.id), None);
}

#[test]
fn append_adds_at_the_end_of_a_slot_or_of_the_root() {
    let t = tree();
    let with_stop = StepTree::append(
        &t.steps,
        Some(&t.outer.id),
        Some("stopWhen"),
        condition_step("true", false),
    );
    assert_eq!(ids_of_slot(&with_stop, &t.outer.id, "stopWhen").len(), 1);
    assert_eq!(StepTree::append(&t.steps, None, None, step("probe")).len(), 3);
}

#[test]
fn move_within_only_moves_among_siblings() {
    let t = tree();
    let moved = StepTree::move_within(&t.steps, &t.d.id, -1);

    assert_eq!(
        ids_of_slot(&moved, &t.inner.id, "body"),
        vec![t.d.id.clone(), t.c.id.clone()]
    );
    assert_eq!(
        StepTree::move_within(&t.steps, &t.c.id, -1),
        t.steps,
        "déjà en premier : inchangé"
    );
}

#[test]
fn move_to_moves_into_another_block() {
    let t = tree();
    let moved = StepTree::move_to(&t.steps, &t.a.id, Some(&t.inner.id), Some("body"));

    assert_eq!(
        ids_of_slot(&moved, &t.inner.id, "body"),
        vec![t.c.id.clone(), t.d.id.clone(), t.a.id.clone()]
    );
    assert_eq!(moved.len(), 1);
}

#[test]
fn move_to_refuses_to_put_a_step_inside_its_own_contents() {
    let t = tree();
    assert_eq!(
        StepTree::move_to(&t.steps, &t.outer.id, Some(&t.inner.id), Some("body")),
        t.steps
    );
}

#[test]
fn flatten_numbers_hierarchically_and_adds_headers_and_buttons() {
    let t = tree();
    let rows = StepTree::flatten(&t.steps, &slots_of, true);
    let steps = step_rows(&rows);

    assert_eq!(
        steps.iter().map(|row| row.number.clone()).collect::<Vec<String>>(),
        vec!["1", "2", "2.1", "2.2", "2.2.1", "2.2.2"]
    );
    assert_eq!(
        steps.iter().map(|row| row.depth).collect::<Vec<usize>>(),
        vec![0, 0, 1, 1, 2, 2]
    );
    assert_eq!(slot_rows(&rows), 4, "2 blocs × 2 emplacements");
    assert_eq!(add_rows(&rows), 5, "1 par emplacement + 1 pour la racine");
    assert!(matches!(rows.last(), Some(TreeRow::Add(_))));
    let mut keys: Vec<String> = rows.iter().map(TreeRow::key).collect();
    let total = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), total, "clés uniques (animations)");
}

#[test]
fn flatten_without_the_add_buttons() {
    let t = tree();
    assert_eq!(add_rows(&StepTree::flatten(&t.steps, &slots_of, false)), 0);
}

#[test]
fn where_a_step_may_be_moved() {
    let t = tree();
    let standalone = |id: &str| id != "case";
    let name_of = |id: &str| id.to_string();
    let targets = StepTree::move_targets(&t.steps, &t.c.id, &slots_of, &standalone, &name_of);

    assert!(
        !targets
            .iter()
            .any(|target| target.parent_id.as_deref() == Some(t.inner.id.as_str())
                && target.slot.as_deref() == Some("body")),
        "pas la position actuelle"
    );
    assert!(
        targets.iter().any(|target| target.parent_id.is_none()),
        "la racine est proposée"
    );
    assert!(targets
        .iter()
        .any(|target| target.parent_id.as_deref() == Some(t.outer.id.as_str())
            && target.slot.as_deref() == Some("stopWhen")));

    let for_outer = StepTree::move_targets(&t.steps, &t.outer.id, &slots_of, &standalone, &name_of);
    assert!(
        !for_outer.iter().any(|target| {
            let parent = target.parent_id.as_deref();
            parent == Some(t.outer.id.as_str()) || parent == Some(t.inner.id.as_str())
        }),
        "jamais dans son propre contenu"
    );
}

#[test]
fn an_unknown_service_has_no_slots() {
    let rows = StepTree::flatten(&[step("inconnu")], &slots_of, false);

    assert_eq!(rows.len(), 1);
    assert!(!step_rows(&rows)[0].is_block);
}
