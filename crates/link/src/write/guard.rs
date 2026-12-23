//! The guard: before a batch is sent, every id it names must be inside the picked avatar (the ids its read gave)
//! or made by an earlier operation of the same batch, and nothing driven in the world may be written. One
//! violation refuses the whole batch: nothing is sent.
//!
//! Checked per operation, in batch order:
//! - the target (the slot of an add, the component of an update or remove, the slot of a slot update) is allowed
//!   and not removed by an earlier operation
//! - every reference target in the members is allowed (null is fine) and not removed earlier; a reference to a
//!   driven value is refused too (it would be a second drive), unless a component removed earlier in the batch
//!   was what drove it
//! - every list element id is the avatar's
//! - every written member of a component in the world, and a slot update's `Position` / `Rotation`, is not
//!   driven (a removed driver releases what it drove, as above)
//! - a slot is only removed when nothing is left on it: no slot below it, every component on it removed earlier in
//!   the batch; never the avatar's root
//! - an add's own id (a component's, a slot's) starts with the app's prefix, never `Reso_`, and is new; after it the id is allowed

use std::collections::BTreeSet;

use avipack_core::resonite::expected::{Key, Val};

use super::plan::{ID_PREFIX, Op};
use crate::live::LiveAvatar;

/// Why the guard refused a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    /// An id outside the picked avatar and not made in this batch.
    Outside { op: usize, id: String },
    /// An id an earlier operation of the batch removed.
    Removed { op: usize, id: String },
    /// An add's own id is not a fresh id of the app's.
    BadNewId { op: usize, id: String },
    /// A driven value would be written (or driven a second time).
    Driven { op: usize, key: String },
    /// A slot would be removed with something else still on or below it.
    NotEmpty { op: usize, id: String },
}

/// Whether removing the slot takes nothing with it but components in `removed`.
fn only_removed_on(live: &LiveAvatar, id: &str, removed: &BTreeSet<&str>) -> bool {
    let Some(at) = live
        .ids
        .get(id)
        .filter(|k| k.component.is_none() && k.member.is_empty() && !k.slot.is_empty())
    else {
        return false;
    };
    let gone: BTreeSet<&Key> = removed.iter().filter_map(|i| live.ids.get(*i)).collect();
    live.tree.slot(&at.slot).is_some_and(|s| {
        live.tree.children(&s.path).next().is_none()
            && s.components.iter().all(|c| {
                gone.contains(&Key {
                    slot: s.path.clone(),
                    component: Some(c.key.clone()),
                    member: String::new(),
                })
            })
    })
}

/// What a component in the world drives (its references to driven values).
fn drives_of(live: &LiveAvatar, component: &Key) -> Vec<Key> {
    let Some(slot) = live.tree.slot(&component.slot) else {
        return Vec::new();
    };
    let Some(c) = slot
        .components
        .iter()
        .find(|c| Some(&c.key) == component.component.as_ref())
    else {
        return Vec::new();
    };
    c.members
        .iter()
        .filter_map(|(_, t)| match &t.value {
            Val::Ref(k) if live.is_driven(k) => Some(k.clone()),
            _ => None,
        })
        .collect()
}

/// The key a written member path stands for: `#<element id>.Member` through the element's own key.
fn member_key(live: &LiveAvatar, component: &Key, path: &str) -> Option<Key> {
    if let Some(rest) = path.strip_prefix('#') {
        let (id, tail) = rest.split_once('.').unwrap_or((rest, ""));
        let mut k = live.ids.get(id)?.clone();
        if !tail.is_empty() {
            k.member = format!("{}.{tail}", k.member);
        }
        return Some(k);
    }
    Some(Key {
        slot: component.slot.clone(),
        component: component.component.clone(),
        member: path.trim_start_matches('.').to_owned(),
    })
}

/// `Ok(())` when the batch may be sent; else every violation (nothing is sent).
pub fn check(ops: &[Op], live: &LiveAvatar) -> Result<(), Vec<Violation>> {
    let avatar = super::avatar_ids(live);
    let mut made: BTreeSet<&str> = BTreeSet::new();
    let mut removed: BTreeSet<&str> = BTreeSet::new();
    let mut released: BTreeSet<Key> = BTreeSet::new();
    let mut bad = Vec::new();
    let driven = |k: &Key, released: &BTreeSet<Key>| live.is_driven(k) && !released.contains(k);
    for (i, op) in ops.iter().enumerate() {
        let mut named: Vec<&str> = Vec::new();
        let mut refs: Vec<&str> = Vec::new();
        let mut elements: Vec<String> = Vec::new();
        if let Op::AddComponent { id, .. } | Op::AddSlot { id, .. } = op {
            let fresh = id.starts_with(ID_PREFIX)
                && !avatar.contains(id.as_str())
                && !made.contains(id.as_str());
            if !fresh {
                bad.push(Violation::BadNewId {
                    op: i,
                    id: id.clone(),
                });
            }
        }
        match op {
            Op::AddComponent { slot, members, .. } => {
                named.push(slot);
                for w in members.values() {
                    w.ref_targets(&mut refs);
                    w.leaves("", &mut Vec::new(), &mut elements);
                }
            }
            Op::AddSlot { parent, .. } => named.push(parent),
            Op::RemoveSlot { id } => {
                named.push(id);
                if !only_removed_on(live, id, &removed) {
                    bad.push(Violation::NotEmpty {
                        op: i,
                        id: id.clone(),
                    });
                }
            }
            Op::UpdateComponent { id, members } => {
                named.push(id);
                let mut leaves = Vec::new();
                for (name, w) in members {
                    w.ref_targets(&mut refs);
                    w.leaves(name, &mut leaves, &mut elements);
                }
                // a component of the world: none of what it writes may be driven
                if let Some(component) = live.ids.get(id) {
                    for leaf in &leaves {
                        if let Some(k) = member_key(live, component, leaf)
                            && driven(&k, &released)
                        {
                            bad.push(Violation::Driven {
                                op: i,
                                key: k.to_string(),
                            });
                        }
                    }
                }
            }
            Op::RemoveComponent { id } => named.push(id),
            Op::UpdateSlot { id, .. } => {
                named.push(id);
                if let Some(slot) = live.ids.get(id) {
                    for f in ["Position", "Rotation"] {
                        let k = Key {
                            slot: slot.slot.clone(),
                            component: None,
                            member: f.into(),
                        };
                        if driven(&k, &released) {
                            bad.push(Violation::Driven {
                                op: i,
                                key: k.to_string(),
                            });
                        }
                    }
                }
            }
        }
        for id in named
            .iter()
            .chain(&refs)
            .copied()
            .chain(elements.iter().map(String::as_str))
        {
            if removed.contains(id) {
                bad.push(Violation::Removed {
                    op: i,
                    id: id.to_owned(),
                });
            } else if !avatar.contains(id) && !made.contains(id) {
                bad.push(Violation::Outside {
                    op: i,
                    id: id.to_owned(),
                });
            }
        }
        for id in &refs {
            if let Some(k) = live.ids.get(*id)
                && driven(k, &released)
            {
                bad.push(Violation::Driven {
                    op: i,
                    key: k.to_string(),
                });
            }
        }
        match op {
            Op::AddComponent { id, .. } | Op::AddSlot { id, .. } => {
                made.insert(id);
            }
            Op::RemoveSlot { id } => {
                removed.insert(id);
            }
            Op::RemoveComponent { id } => {
                removed.insert(id);
                if let Some(k) = live.ids.get(id) {
                    released.extend(drives_of(live, k));
                }
            }
            _ => {}
        }
    }
    if bad.is_empty() { Ok(()) } else { Err(bad) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::write::plan::{Members, W};
    use avipack_core::resonite::expected::{
        ComponentKey, KeyedComponent, KeyedSlot, KeyedTree, Ty, Typed,
    };
    use std::collections::HashMap;

    fn key(slot: &str, comp: Option<&str>, member: &str) -> Key {
        Key {
            slot: slot.into(),
            component: comp.map(|t| ComponentKey {
                ty: t.into(),
                index: 0,
            }),
            member: member.into(),
        }
    }

    /// An avatar `Bone` with a chain `C` (`Reso_c`) driving the bone's position; `D` (`Reso_d`) drives nothing.
    fn live() -> LiveAvatar {
        let t = |v| Typed {
            ty: Some(Ty::Reference),
            value: v,
        };
        let tree = KeyedTree {
            root_name: "A".into(),
            slots: vec![
                KeyedSlot {
                    path: String::new(),
                    name: "A".into(),
                    parent: None,
                    fields: vec![],
                    components: vec![],
                },
                KeyedSlot {
                    path: "Bone".into(),
                    name: "Bone".into(),
                    parent: Some(String::new()),
                    fields: vec![],
                    components: vec![
                        KeyedComponent {
                            key: ComponentKey {
                                ty: "C".into(),
                                index: 0,
                            },
                            members: vec![(
                                "Bones[0]._posDrive".into(),
                                t(Val::Ref(key("Bone", None, "Position"))),
                            )],
                        },
                        KeyedComponent {
                            key: ComponentKey {
                                ty: "D".into(),
                                index: 0,
                            },
                            members: vec![("X".into(), t(Val::Null))],
                        },
                    ],
                },
            ],
            colliders: Vec::new(),
        };
        let ids: HashMap<String, Key> = [
            ("Reso_root", key("", None, "")),
            ("Reso_bone", key("Bone", None, "")),
            ("Reso_pos", key("Bone", None, "Position")),
            ("Reso_c", key("Bone", Some("C"), "")),
            ("Reso_d", key("Bone", Some("D"), "")),
            ("Reso_dx", key("Bone", Some("D"), "X")),
            ("Reso_out", key("[outside]Root/Assets", Some("M"), "")),
        ]
        .into_iter()
        .map(|(i, k)| (i.to_owned(), k))
        .collect();
        LiveAvatar {
            root_id: "Reso_root".into(),
            tree,
            outside: Vec::new(),
            driven: [key("Bone", None, "Position")].into(),
            ids,
            hints: Default::default(),
            stats: Default::default(),
            drive_paths: Default::default(),
        }
    }

    fn update(id: &str, member: &str, w: W) -> Op {
        let mut m = Members::new();
        m.insert(member.into(), w);
        Op::UpdateComponent {
            id: id.into(),
            members: m,
        }
    }

    #[test]
    fn inside_targets_pass() {
        let ok = check(
            &[update("Reso_d", "X", W::Ref(Some("Reso_bone".into())))],
            &live(),
        );
        assert_eq!(ok, Ok(()));
    }

    #[test]
    fn a_target_outside_the_avatar_refuses_all() {
        let err = check(
            &[
                update("Reso_d", "X", W::Ref(None)),
                update("Reso_elsewhere", "X", W::Ref(None)),
            ],
            &live(),
        )
        .unwrap_err();
        assert_eq!(
            err,
            [Violation::Outside {
                op: 1,
                id: "Reso_elsewhere".into()
            }]
        );
        // an outside asset the read followed is no part of the avatar either
        let err = check(
            &[update("Reso_d", "X", W::Ref(Some("Reso_out".into())))],
            &live(),
        )
        .unwrap_err();
        assert!(matches!(&err[0], Violation::Outside { id, .. } if id == "Reso_out"));
    }

    #[test]
    fn made_ids_count_after_their_add_only() {
        let add = Op::AddComponent {
            slot: "Reso_bone".into(),
            id: "avipack-t-0".into(),
            component_type: "T".into(),
            members: Members::new(),
        };
        let l = live();
        assert_eq!(
            check(&[add.clone(), update("avipack-t-0", "X", W::Ref(None))], &l),
            Ok(())
        );
        assert!(check(&[update("avipack-t-0", "X", W::Ref(None)), add.clone()], &l).is_err());
        assert!(check(&[add.clone(), add], &l).is_err());
        let reso = Op::AddComponent {
            slot: "Reso_bone".into(),
            id: "Reso_x".into(),
            component_type: "T".into(),
            members: Members::new(),
        };
        assert!(matches!(
            check(&[reso], &l).unwrap_err()[0],
            Violation::BadNewId { .. }
        ));
    }

    #[test]
    fn driven_values_are_refused_until_their_driver_is_removed() {
        let l = live();
        let reset = Op::UpdateSlot {
            id: "Reso_bone".into(),
            position: vec![0.0; 3],
            rotation: vec![0.0, 0.0, 0.0, 1.0],
        };
        assert!(matches!(
            check(std::slice::from_ref(&reset), &l).unwrap_err()[0],
            Violation::Driven { .. }
        ));
        // a second drive on the driven position
        let drive = update("Reso_d", "X", W::Ref(Some("Reso_pos".into())));
        assert!(check(std::slice::from_ref(&drive), &l).is_err());
        // removing the chain first releases it
        let remove = Op::RemoveComponent {
            id: "Reso_c".into(),
        };
        assert_eq!(check(&[remove.clone(), reset, drive], &l), Ok(()));
        // nothing may name the removed chain after
        let err = check(&[remove, update("Reso_c", "X", W::Ref(None))], &l).unwrap_err();
        assert!(matches!(&err[0], Violation::Removed { op: 1, .. }));
    }

    #[test]
    fn list_element_ids_must_be_the_avatars() {
        let w = W::List(vec![(Some("Reso_nowhere".into()), W::Ref(None))]);
        assert!(check(&[update("Reso_d", "L", w)], &live()).is_err());
    }
}
