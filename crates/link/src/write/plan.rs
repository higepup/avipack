//! What a sync will do, planned in full before anything is sent: the operations (in the batch's order), what the
//! confirm lists, what the check after the write expects, and the rows left out.
//!
//! Batch order ([`Plan::order`]): removes first (a replaced chain lets go of its bones before the new one takes
//! them), then the slots only they needed, then slot updates (bones a removed chain no longer moves back at their
//! rest pose), then updates of what is in the world, then new slots, then adds, then updates of what was just added (an added component's enum values: if
//! Resonite refuses one, the component itself is in). Inside a phase the module's order is kept.

use std::collections::{BTreeMap, BTreeSet};

use avipack_core::resonite::expected::{Key, KeyedComponent, Ty, Typed, Val};

use super::check::Expect;
use crate::compare::{FieldDiff, Note};

/// A member value as written: ids, not keys.
#[derive(Debug, Clone, PartialEq)]
pub enum W {
    /// A plain value with its type (`{"$type": "float", "value": 0.2}`, an enum with its `enumType`).
    Value(Typed),
    /// `{"$type": "reference", "targetId": …}`; `None` writes null.
    Ref(Option<String>),
    /// `{"$type": "list", "elements": […]}`: each element with the id of the element it is written over, or
    /// none (set in place at its position, or added past the end; doc/resonite_link/compare_sync.md, writing lists).
    List(Vec<(Option<String>, W)>),
    /// `{"$type": "syncObject", "members": {…}}` (a `Bones` entry, `GravitySpace`).
    Object(Members),
}

/// Members by name.
pub type Members = BTreeMap<String, W>;

impl W {
    pub fn float(f: f64) -> W {
        W::Value(Typed {
            ty: Some(Ty::Float),
            value: Val::Float(f),
        })
    }

    pub fn bool(b: bool) -> W {
        W::Value(Typed {
            ty: Some(Ty::Bool),
            value: Val::Bool(b),
        })
    }

    pub fn float3(v: &[f64]) -> W {
        W::Value(Typed {
            ty: Some(Ty::Float3),
            value: Val::Floats(v.to_vec()),
        })
    }

    pub fn float_q(v: &[f64]) -> W {
        W::Value(Typed {
            ty: Some(Ty::FloatQ),
            value: Val::Floats(v.to_vec()),
        })
    }

    /// Every reference target id inside (for the guard).
    pub fn ref_targets<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            W::Ref(Some(id)) => out.push(id),
            W::List(els) => els.iter().for_each(|(_, w)| w.ref_targets(out)),
            W::Object(m) => m.values().for_each(|w| w.ref_targets(out)),
            _ => {}
        }
    }

    /// Every written leaf with its member path below `path` (`Bones[2].RadiusModifier`; an element written over
    /// another by id is named by that id: `#<id>.RadiusModifier`), and every element id used.
    pub fn leaves(&self, path: &str, out: &mut Vec<String>, element_ids: &mut Vec<String>) {
        match self {
            W::Value(_) | W::Ref(_) => out.push(path.to_owned()),
            W::List(els) => {
                for (i, (id, w)) in els.iter().enumerate() {
                    let p = match id {
                        Some(id) => {
                            element_ids.push(id.clone());
                            format!("#{id}")
                        }
                        None => format!("{path}[{i}]"),
                    };
                    w.leaves(&p, out, element_ids);
                }
            }
            W::Object(m) => {
                for (k, w) in m {
                    w.leaves(&format!("{path}.{k}"), out, element_ids);
                }
            }
        }
    }
}

/// One data model operation (all of them may sit in a `dataModelOperationBatch`).
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// `addComponent` with an id the app chose ([`IdAlloc`]), so later operations and the check can name it.
    AddComponent {
        slot: String,
        id: String,
        /// The full type (`[FrooxEngine]FrooxEngine.DynamicBoneChain`).
        component_type: String,
        members: Members,
    },
    UpdateComponent {
        id: String,
        members: Members,
    },
    RemoveComponent {
        id: String,
    },
    /// `addSlot` below `parent` with an id the app chose, so components can be added on it in the same batch.
    AddSlot {
        parent: String,
        id: String,
        name: String,
        position: Vec<f64>,
    },
    /// `removeSlot` of a slot that held nothing but what the batch removed (the guard checks it).
    RemoveSlot {
        id: String,
    },
    /// `updateSlot` of the transform (a bone back at its rest pose after its chain let it go).
    UpdateSlot {
        id: String,
        position: Vec<f64>,
        rotation: Vec<f64>,
    },
}

impl Op {
    /// The component or slot the operation is about.
    pub fn target(&self) -> &str {
        match self {
            Op::AddComponent { slot, .. } => slot,
            Op::AddSlot { parent, .. } => parent,
            Op::UpdateComponent { id, .. }
            | Op::RemoveComponent { id }
            | Op::RemoveSlot { id }
            | Op::UpdateSlot { id, .. } => id,
        }
    }
}

/// One operation and the change (index into [`Plan::changes`]) it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub op: Op,
    pub change: usize,
}

/// What kind of change the confirm lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// A component added (a chain only in the project).
    Add,
    /// A component removed (a chain only in the world, picked, or replaced by the project's chains).
    Remove,
    /// Removed and added again in the same batch (its bone list changed).
    Replace,
    /// Values written on what is there.
    Set,
    /// A slot put back at its rest pose (a bone no chain moves any more).
    RestPose,
}

/// One line of the confirm: what changes on what.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub kind: ChangeKind,
    /// The thing's name (the chain's, the bone's).
    pub subject: String,
    /// Its slot path.
    pub slot: String,
    /// For [`ChangeKind::Set`]: each value, `project` the new one, `world` the one it replaces.
    pub fields: Vec<FieldDiff>,
    /// Why, or what is left out (a collider the world lacks).
    pub notes: Vec<Note>,
    /// How well the world's thing it writes matched (task 135): a guess below the threshold
    /// ([`crate::compare::Score::flagged`]) is listed apart in the confirm.
    pub score: Option<crate::compare::Score>,
}

impl Change {
    pub fn new(kind: ChangeKind, subject: &str, slot: &str) -> Change {
        Change {
            kind,
            subject: subject.to_owned(),
            slot: slot.to_owned(),
            fields: Vec::new(),
            notes: Vec::new(),
            score: None,
        }
    }
}

/// A row the sync leaves out, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    /// The row's index in the module's rows.
    pub row: usize,
    pub subject: String,
    pub note: Note,
}

/// Which rows a sync takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// "Sync all": every row that differs and everything only in the project; never what was built in the world
    /// alone (a module may still replace something the project's own rows take over, listed in the confirm).
    All,
    /// These rows (indices into the module's rows); a row only in the world is removed.
    Rows(BTreeSet<usize>),
}

impl Pick {
    pub fn row(i: usize) -> Pick {
        Pick::Rows([i].into())
    }
}

/// A planned sync.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    /// The operations, in the batch's order once [`Plan::order`] ran.
    pub ops: Vec<Planned>,
    /// What the check after the write expects, per change.
    pub expects: Vec<(usize, Expect)>,
    pub changes: Vec<Change>,
    pub skipped: Vec<Skipped>,
}

impl Plan {
    /// Starts a change; returns its index.
    pub fn change(&mut self, c: Change) -> usize {
        self.changes.push(c);
        self.changes.len() - 1
    }

    pub fn push(&mut self, change: usize, op: Op) {
        self.ops.push(Planned { op, change });
    }

    pub fn expect(&mut self, change: usize, e: Expect) {
        self.expects.push((change, e));
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// Sorts the operations into the batch's order (stable: the module's order inside a phase).
    pub fn order(&mut self) {
        let added: BTreeSet<String> = self
            .ops
            .iter()
            .filter_map(|p| match &p.op {
                Op::AddComponent { id, .. } => Some(id.clone()),
                _ => None,
            })
            .collect();
        self.ops.sort_by_key(|p| match &p.op {
            Op::RemoveComponent { .. } => 0,
            Op::RemoveSlot { .. } => 1,
            Op::UpdateSlot { .. } => 2,
            Op::UpdateComponent { id, .. } if added.contains(id) => 6,
            Op::UpdateComponent { .. } => 3,
            Op::AddSlot { .. } => 4,
            Op::AddComponent { .. } => 5,
        });
    }

    /// The operations alone, in order.
    pub fn op_list(&self) -> Vec<Op> {
        self.ops.iter().map(|p| p.op.clone()).collect()
    }
}

/// Ids for components a sync adds: `avipack-<run>-<n>`. ResoniteLink's own ids start `Reso_`, which a client
/// must not use; Resonite remembers a client's id for the ResoniteLink session (not across a save).
#[derive(Debug, Clone)]
pub struct IdAlloc {
    prefix: String,
    next: u64,
}

/// What every id the app makes starts with.
pub const ID_PREFIX: &str = "avipack-";

impl IdAlloc {
    /// `run`: unique per app run (the app uses the time it started).
    pub fn new(run: &str) -> Self {
        IdAlloc {
            prefix: format!("{ID_PREFIX}{run}-"),
            next: 0,
        }
    }

    pub fn new_id(&mut self) -> String {
        let id = format!("{}{}", self.prefix, self.next);
        self.next += 1;
        id
    }
}

/// A component's members as written, from its keyed form (the project's side): every member `keep` accepts,
/// sync objects (`GravitySpace.Default`) nested again, references through `target` (a key to the world's id;
/// `None` leaves the member out). Lists and their elements are left out (a module writes those itself), as are
/// values ResoniteLink can't take (`empty` outputs, curves).
pub fn members_of(
    component: &KeyedComponent,
    keep: impl Fn(&str, &Typed) -> bool,
    target: impl Fn(&Key) -> Option<String>,
) -> Members {
    let mut out = Members::new();
    for (path, t) in &component.members {
        if path.contains('[')
            || matches!(
                t.ty,
                Some(Ty::List | Ty::Dictionary | Ty::Empty | Ty::Curve)
            )
            || !keep(path, t)
        {
            continue;
        }
        let w = match &t.value {
            Val::Ref(k) => match target(k) {
                Some(id) => W::Ref(Some(id)),
                None => continue,
            },
            Val::Dangling(_) => continue,
            Val::Null if matches!(t.ty, Some(Ty::Reference) | None) => W::Ref(None),
            _ => W::Value(t.clone()),
        };
        let mut steps = path.split('.').peekable();
        let mut at = &mut out;
        while let Some(step) = steps.next() {
            if steps.peek().is_none() {
                at.insert(step.to_owned(), w);
                break;
            }
            let next = at
                .entry(step.to_owned())
                .or_insert_with(|| W::Object(Members::new()));
            let W::Object(m) = next else { break };
            at = m;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use avipack_core::resonite::expected::ComponentKey;

    fn upd(id: &str) -> Planned {
        Planned {
            op: Op::UpdateComponent {
                id: id.into(),
                members: Members::new(),
            },
            change: 0,
        }
    }

    #[test]
    fn order_puts_removes_first_and_updates_of_added_last() {
        let mut p = Plan {
            ops: vec![
                Planned {
                    op: Op::AddComponent {
                        slot: "s".into(),
                        id: "avipack-t-0".into(),
                        component_type: "T".into(),
                        members: Members::new(),
                    },
                    change: 0,
                },
                upd("avipack-t-0"),
                upd("u1"),
                Planned {
                    op: Op::RemoveComponent { id: "r1".into() },
                    change: 0,
                },
                Planned {
                    op: Op::UpdateSlot {
                        id: "b".into(),
                        position: vec![0.0; 3],
                        rotation: vec![0.0, 0.0, 0.0, 1.0],
                    },
                    change: 0,
                },
                upd("u2"),
            ],
            ..Plan::default()
        };
        p.order();
        let targets: Vec<&str> = p.ops.iter().map(|o| o.op.target()).collect();
        assert_eq!(targets, ["r1", "b", "u1", "u2", "s", "avipack-t-0"]);
    }

    #[test]
    fn ids_are_prefixed_and_count_up() {
        let mut a = IdAlloc::new("x1");
        assert_eq!(a.new_id(), "avipack-x1-0");
        assert_eq!(a.new_id(), "avipack-x1-1");
    }

    #[test]
    fn leaves_name_elements_by_position_or_id() {
        let mut e = Members::new();
        e.insert("BoneSlot".into(), W::Ref(Some("s1".into())));
        e.insert("RadiusModifier".into(), W::float(0.5));
        let w = W::List(vec![
            (Some("e0".into()), W::Object(e)),
            (None, W::Ref(None)),
        ]);
        let (mut leaves, mut ids, mut refs) = (Vec::new(), Vec::new(), Vec::new());
        w.leaves("Bones", &mut leaves, &mut ids);
        w.ref_targets(&mut refs);
        assert_eq!(leaves, ["#e0.BoneSlot", "#e0.RadiusModifier", "Bones[1]"]);
        assert_eq!(ids, ["e0"]);
        assert_eq!(refs, ["s1"]);
    }

    #[test]
    fn members_nest_sync_objects_and_leave_lists_out() {
        let t = |ty: Ty, value: Val| Typed {
            ty: Some(ty),
            value,
        };
        let key = Key {
            slot: "A".into(),
            component: None,
            member: String::new(),
        };
        let c = KeyedComponent {
            key: ComponentKey {
                ty: "T".into(),
                index: 0,
            },
            members: vec![
                ("Damping".into(), t(Ty::Float, Val::Float(5.0))),
                (
                    "GravitySpace.Default".into(),
                    t(
                        Ty::Enum("DefaultSpace".into()),
                        Val::Text("WorldRoot".into()),
                    ),
                ),
                (
                    "GravitySpace.LocalSpace".into(),
                    t(Ty::Reference, Val::Null),
                ),
                ("Effector".into(), t(Ty::Reference, Val::Ref(key.clone()))),
                ("Other".into(), t(Ty::Reference, Val::Ref(key))),
                ("Bones".into(), t(Ty::List, Val::Count(1))),
                ("Bones[0].Collide".into(), t(Ty::Bool, Val::Bool(true))),
                ("CurrentStretchRatio".into(), t(Ty::Empty, Val::Null)),
            ],
        };
        let m = members_of(
            &c,
            |p, _| p != "Other",
            |k| (k.slot == "A").then(|| "Reso_A".to_owned()),
        );
        assert_eq!(
            m.keys().collect::<Vec<_>>(),
            ["Damping", "Effector", "GravitySpace"]
        );
        let W::Object(g) = &m["GravitySpace"] else {
            panic!()
        };
        assert_eq!(g["LocalSpace"], W::Ref(None));
        assert_eq!(m["Effector"], W::Ref(Some("Reso_A".into())));
    }
}
