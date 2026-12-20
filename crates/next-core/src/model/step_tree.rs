//! Pure operations on the step tree: a step may carry slots that hold further steps.

use super::activity::ServiceCall;
use crate::service::SlotSpec;

/// A flattened row of the step tree, for the editor and the run screen (one list renders the blocks).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeRow {
    Step(StepRow),
    Slot(SlotRow),
    /// The "add a step" button closing a slot (`parent_id == None`: the end of the root).
    Add(AddRow),
}

impl TreeRow {
    /// Stable key, for keyed lists and animations.
    pub fn key(&self) -> String {
        match self {
            TreeRow::Step(row) => row.step.id.clone(),
            TreeRow::Slot(row) => format!("{}/{}", row.owner.id, row.spec.name),
            TreeRow::Add(row) => format!(
                "{}/{}/add",
                row.parent_id.as_deref().unwrap_or(""),
                row.slot.as_deref().unwrap_or("")
            ),
        }
    }

    /// Nesting level: 0 at the root, +1 per block crossed (drives the vertical rails).
    pub fn depth(&self) -> usize {
        match self {
            TreeRow::Step(row) => row.depth,
            TreeRow::Slot(row) => row.depth,
            TreeRow::Add(row) => row.depth,
        }
    }
}

/// One step. `number` is hierarchical (`2`, `2.1`, `2.1.3`); `parent_id`/`slot` locate it
/// (`None` = the root).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRow {
    pub step: ServiceCall,
    pub depth: usize,
    pub number: String,
    pub parent_id: Option<String>,
    pub slot: Option<String>,
    pub index_in_slot: usize,
    pub sibling_count: usize,
    pub is_block: bool,
}

/// The header of one slot of a block ("Répéter", "Arrêter quand").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotRow {
    pub owner: ServiceCall,
    pub spec: SlotSpec,
    pub depth: usize,
}

/// The trailing "add a step" row of a slot, or of the root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddRow {
    pub parent_id: Option<String>,
    pub slot: Option<String>,
    pub depth: usize,
}

/// Where a step may be moved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveTarget {
    pub parent_id: Option<String>,
    pub slot: Option<String>,
    pub label: String,
}

/// Pure operations on the step tree. Each returns a new list; an unknown identifier leaves the tree
/// untouched.
pub struct StepTree;

impl StepTree {
    /// Every step, depth first, in execution order.
    pub fn all_steps(steps: &[ServiceCall]) -> Vec<ServiceCall> {
        let mut out = Vec::new();
        Self::collect(steps, &mut out);
        out
    }

    fn collect(steps: &[ServiceCall], out: &mut Vec<ServiceCall>) {
        for step in steps {
            out.push(step.clone());
            for children in step.slots.values() {
                Self::collect(children, out);
            }
        }
    }

    /// Total number of steps, nested ones included.
    pub fn count(steps: &[ServiceCall]) -> usize {
        steps
            .iter()
            .map(|step| 1 + step.slots.values().map(|c| Self::count(c)).sum::<usize>())
            .sum()
    }

    /// The step with this identifier, anywhere in the tree.
    pub fn find(steps: &[ServiceCall], id: &str) -> Option<ServiceCall> {
        for step in steps {
            if step.id == id {
                return Some(step.clone());
            }
            for children in step.slots.values() {
                if let Some(found) = Self::find(children, id) {
                    return Some(found);
                }
            }
        }
        None
    }

    /// True if `root` or any of its descendants has this identifier.
    pub fn contains_id(root: &ServiceCall, id: &str) -> bool {
        root.id == id
            || root
                .slots
                .values()
                .any(|children| children.iter().any(|child| Self::contains_id(child, id)))
    }

    /// Replaces the step with this identifier by `transform(step)`.
    pub fn update<F>(steps: &[ServiceCall], id: &str, transform: &F) -> Vec<ServiceCall>
    where
        F: Fn(&ServiceCall) -> ServiceCall,
    {
        steps
            .iter()
            .map(|step| {
                if step.id == id {
                    transform(step)
                } else if step.slots.is_empty() {
                    step.clone()
                } else {
                    let mut copy = step.clone();
                    copy.slots = step
                        .slots
                        .iter()
                        .map(|(name, children)| (name.clone(), Self::update(children, id, transform)))
                        .collect();
                    copy
                }
            })
            .collect()
    }

    /// Removes the step with this identifier, wherever it is.
    pub fn remove(steps: &[ServiceCall], id: &str) -> Vec<ServiceCall> {
        steps
            .iter()
            .filter(|step| step.id != id)
            .map(|step| {
                if step.slots.is_empty() {
                    step.clone()
                } else {
                    let mut copy = step.clone();
                    copy.slots = step
                        .slots
                        .iter()
                        .map(|(name, children)| (name.clone(), Self::remove(children, id)))
                        .collect();
                    copy
                }
            })
            .collect()
    }

    /// Appends `step` at the end of slot `slot` of block `parent_id` (`None`: the end of the root).
    pub fn append(
        steps: &[ServiceCall],
        parent_id: Option<&str>,
        slot: Option<&str>,
        step: ServiceCall,
    ) -> Vec<ServiceCall> {
        match (parent_id, slot) {
            (Some(parent), Some(slot)) => Self::update(steps, parent, &|owner| {
                let mut copy = owner.clone();
                let mut children = copy.slots.get(slot).cloned().unwrap_or_default();
                children.push(step.clone());
                copy.slots.insert(slot.to_string(), children);
                copy
            }),
            _ => {
                let mut out = steps.to_vec();
                out.push(step);
                out
            }
        }
    }

    /// Moves a step up (`delta = -1`) or down (`+1`) among the siblings of its own slot.
    pub fn move_within(steps: &[ServiceCall], id: &str, delta: isize) -> Vec<ServiceCall> {
        if let Some(index) = steps.iter().position(|step| step.id == id) {
            let target = index as isize + delta;
            if target < 0 || target as usize >= steps.len() {
                return steps.to_vec();
            }
            let mut out = steps.to_vec();
            let moved = out.remove(index);
            out.insert(target as usize, moved);
            return out;
        }
        steps
            .iter()
            .map(|step| {
                if step.slots.is_empty() {
                    step.clone()
                } else {
                    let mut copy = step.clone();
                    copy.slots = step
                        .slots
                        .iter()
                        .map(|(name, children)| (name.clone(), Self::move_within(children, id, delta)))
                        .collect();
                    copy
                }
            })
            .collect()
    }

    /// Moves a step (with its descendants) to the end of another slot. Refuses to put it inside itself.
    pub fn move_to(steps: &[ServiceCall], id: &str, parent_id: Option<&str>, slot: Option<&str>) -> Vec<ServiceCall> {
        let Some(step) = Self::find(steps, id) else {
            return steps.to_vec();
        };
        if let Some(parent) = parent_id {
            if Self::contains_id(&step, parent) {
                return steps.to_vec();
            }
        }
        Self::append(&Self::remove(steps, id), parent_id, slot, step)
    }

    /// Flattens the tree. `slots_of` gives a service's slots (empty for an ordinary service). With
    /// `with_add_rows`, an [`AddRow`] closes every slot and the root (editor mode).
    pub fn flatten<F>(steps: &[ServiceCall], slots_of: &F, with_add_rows: bool) -> Vec<TreeRow>
    where
        F: Fn(&str) -> Vec<SlotSpec>,
    {
        let mut out = Vec::new();
        Self::walk(steps, 0, "", None, None, slots_of, with_add_rows, &mut out);
        if with_add_rows {
            out.push(TreeRow::Add(AddRow {
                parent_id: None,
                slot: None,
                depth: 0,
            }));
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn walk<F>(
        list: &[ServiceCall],
        depth: usize,
        prefix: &str,
        parent_id: Option<&str>,
        slot: Option<&str>,
        slots_of: &F,
        with_add_rows: bool,
        out: &mut Vec<TreeRow>,
    ) where
        F: Fn(&str) -> Vec<SlotSpec>,
    {
        for (index, step) in list.iter().enumerate() {
            let number = format!("{prefix}{}", index + 1);
            let specs = slots_of(&step.service_id);
            out.push(TreeRow::Step(StepRow {
                step: step.clone(),
                depth,
                number: number.clone(),
                parent_id: parent_id.map(str::to_string),
                slot: slot.map(str::to_string),
                index_in_slot: index,
                sibling_count: list.len(),
                is_block: !specs.is_empty(),
            }));
            for spec in specs {
                out.push(TreeRow::Slot(SlotRow {
                    owner: step.clone(),
                    spec: spec.clone(),
                    depth: depth + 1,
                }));
                Self::walk(
                    step.slot(&spec.name),
                    depth + 1,
                    &format!("{number}."),
                    Some(&step.id),
                    Some(&spec.name),
                    slots_of,
                    with_add_rows,
                    out,
                );
                if with_add_rows {
                    out.push(TreeRow::Add(AddRow {
                        parent_id: Some(step.id.clone()),
                        slot: Some(spec.name.clone()),
                        depth: depth + 1,
                    }));
                }
            }
        }
    }

    /// Slots the step `moved_id` may be moved into (not itself, not its descendants, not where it
    /// already is). A slot that only accepts certain services is offered to those alone; a service that
    /// is not standalone (e.g. `case`) is offered only where it is explicitly accepted, never at the root.
    pub fn move_targets<S, A, N>(
        steps: &[ServiceCall],
        moved_id: &str,
        slots_of: &S,
        is_standalone: &A,
        name_of: &N,
    ) -> Vec<MoveTarget>
    where
        S: Fn(&str) -> Vec<SlotSpec>,
        A: Fn(&str) -> bool,
        N: Fn(&str) -> String,
    {
        let Some(moved) = Self::find(steps, moved_id) else {
            return Vec::new();
        };
        let rows: Vec<StepRow> = Self::flatten(steps, slots_of, false)
            .into_iter()
            .filter_map(|row| match row {
                TreeRow::Step(step) => Some(step),
                _ => None,
            })
            .collect();
        let current = rows.iter().find(|row| row.step.id == moved_id).cloned();
        let mut targets = Vec::new();
        if is_standalone(&moved.service_id) {
            targets.push(MoveTarget {
                parent_id: None,
                slot: None,
                label: "Racine de l'activity".into(),
            });
        }
        for row in rows.iter().filter(|row| !Self::contains_id(&moved, &row.step.id)) {
            for spec in slots_of(&row.step.service_id) {
                let accepted = match &spec.accepts {
                    Some(accepts) => accepts.iter().any(|id| id == &moved.service_id),
                    None => is_standalone(&moved.service_id),
                };
                if accepted {
                    targets.push(MoveTarget {
                        parent_id: Some(row.step.id.clone()),
                        slot: Some(spec.name.clone()),
                        label: format!(
                            "Étape {} ({}) › {}",
                            row.number,
                            name_of(&row.step.service_id),
                            spec.label
                        ),
                    });
                }
            }
        }
        targets
            .into_iter()
            .filter(|target| {
                let same_parent = target.parent_id == current.as_ref().and_then(|row| row.parent_id.clone());
                let same_slot = target.slot == current.as_ref().and_then(|row| row.slot.clone());
                !(same_parent && same_slot)
            })
            .collect()
    }
}
