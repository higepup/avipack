//! The write path every sync module uses (task 126; doc/resonite_link/compare_sync.md, "the write path"):
//!
//! 1. [`plan`]: the module plans every operation of a sync from the comparison and the read, with what the
//!    confirm lists ([`Change`]) and what the check after it expects ([`Expect`]); rows that can't be synced are
//!    left out with the reason ([`Skipped`])
//! 2. [`guard`]: every id an operation names must be inside the picked avatar or made by an earlier operation of
//!    the same sync, and no driven value is written; one violation and nothing is sent
//! 3. [`batch`]: one `dataModelOperationBatch` per sync, so a chain never shows half written; its answer read per
//!    operation
//! 4. [`check`]: the avatar is read again and every planned value compared with the read; then the comparison
//!    runs again
//! 5. [`report`]: per change, written and checked, failed (Resonite's words, what read back otherwise), or not
//!    known

pub mod batch;
pub mod check;
pub mod guard;
pub mod plan;

use std::collections::{BTreeSet, HashMap};

use avipack_core::resonite::expected::Key;

pub use batch::{BatchOutcome, BatchSender, OpOutcome};
pub use check::{Checked, Expect};
pub use guard::Violation;
pub use plan::{
    Change, ChangeKind, IdAlloc, Members, Op, Pick, Plan, Planned, Skipped, W, members_of,
};

use crate::live::{LiveAvatar, OUTSIDE};

/// The ids of a read, by key (the read keeps id -> key).
pub struct Ids<'a> {
    by_key: HashMap<&'a Key, &'a str>,
}

impl<'a> Ids<'a> {
    pub fn of(live: &'a LiveAvatar) -> Self {
        let mut by_key = HashMap::new();
        for (id, k) in &live.ids {
            by_key.insert(k, id.as_str());
        }
        Ids { by_key }
    }

    /// The ResoniteLink id of what sits at `key` (a slot, a slot field, a component, a member or list element).
    pub fn id(&self, key: &Key) -> Option<&'a str> {
        self.by_key.get(key).copied()
    }
}

/// The ids the guard lets a sync name: everything the read gave inside the avatar (not the outside assets).
pub fn avatar_ids(live: &LiveAvatar) -> BTreeSet<&str> {
    let mut ids: BTreeSet<&str> = live
        .ids
        .iter()
        .filter(|(_, k)| !k.slot.starts_with(OUTSIDE))
        .map(|(id, _)| id.as_str())
        .collect();
    ids.insert(live.root_id.as_str());
    ids
}

/// How one change of a sync went.
#[derive(Debug, Clone, PartialEq)]
pub enum ChangeStatus {
    /// Every operation done and every value read back as planned.
    Written,
    /// Something failed or read back otherwise.
    Failed {
        /// Resonite's own words for each failed operation.
        errors: Vec<String>,
        /// Values that read back otherwise: what, planned, read.
        mismatches: Vec<(String, String, String)>,
    },
    /// No answer for it and nothing read back yet (the connection dropped): not known whether it was written.
    Unknown,
    /// Not sent (the guard refused the batch).
    NotSent,
}

/// The result of one sync, per change in the plan's order.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub statuses: Vec<ChangeStatus>,
    /// The batch's own error (it failed as a whole, the connection dropped), if any.
    pub batch_error: Option<String>,
    /// The guard's refusals (nothing was sent).
    pub refused: Vec<Violation>,
}

impl Report {
    /// The guard refused the batch: nothing was sent.
    pub fn refused(plan: &Plan, violations: Vec<Violation>) -> Report {
        Report {
            statuses: vec![ChangeStatus::NotSent; plan.changes.len()],
            batch_error: None,
            refused: violations,
        }
    }

    /// Whether every change was written and read back as planned.
    pub fn all_written(&self) -> bool {
        self.refused.is_empty()
            && self.batch_error.is_none()
            && self.statuses.iter().all(|s| *s == ChangeStatus::Written)
    }

    pub fn written(&self) -> usize {
        self.statuses
            .iter()
            .filter(|s| **s == ChangeStatus::Written)
            .count()
    }
}

/// The report of a sent batch: its answer and, when the avatar was read again, the check of that read.
pub fn report(plan: &Plan, outcome: &BatchOutcome, checked: Option<&[Checked]>) -> Report {
    let statuses = (0..plan.changes.len())
        .map(|c| {
            let mut errors = Vec::new();
            let mut unknown = false;
            for (p, o) in plan.ops.iter().zip(&outcome.ops) {
                if p.change != c {
                    continue;
                }
                match o {
                    OpOutcome::Done => {}
                    OpOutcome::Failed(e) => errors.push(e.clone()),
                    OpOutcome::Unknown => unknown = true,
                }
            }
            let mut mismatches = Vec::new();
            match checked {
                Some(checked) => {
                    for ((change, e), k) in plan.expects.iter().zip(checked) {
                        if *change != c {
                            continue;
                        }
                        match k {
                            Checked::Ok | Checked::Driven => {}
                            Checked::Differs { expected, found } => {
                                mismatches.push((e.what(), expected.clone(), found.clone()));
                            }
                            Checked::Missing => {
                                mismatches.push((e.what(), e.planned(), String::new()));
                            }
                        }
                    }
                }
                None if unknown => return ChangeStatus::Unknown,
                None => {}
            }
            if errors.is_empty() && mismatches.is_empty() {
                ChangeStatus::Written
            } else {
                ChangeStatus::Failed { errors, mismatches }
            }
        })
        .collect();
    Report {
        statuses,
        batch_error: outcome.batch_error.clone(),
        refused: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
