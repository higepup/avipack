//! The check after a sync: the avatar is read again and every value the batch wrote is compared with the read.
//!
//! - values as the comparison compares them ([`crate::compare::same_value`]: floats within 1e-4); a rotation also
//!   matches its negation (the same rotation)
//! - references by their target: the id written must be the id the read gives for what the reference points at
//! - a value that reads driven is not compared (something sets it every frame): [`Checked::Driven`]
//! - an added component must be there under its id, a removed one gone
//!
//! Only what the batch wrote is checked here; the whole comparison runs again after it as well.

use avipack_core::resonite::expected::{Key, Typed, Val};

use super::plan::W;
use crate::compare::{Shown, same_value, show};
use crate::live::LiveAvatar;

/// One thing the batch should have left in the world.
#[derive(Debug, Clone, PartialEq)]
pub enum Expect {
    /// A member of the component with this id (`Elasticity`, `Bones[1].RadiusModifier`).
    Value {
        component: String,
        path: String,
        value: W,
    },
    /// A list's length.
    Len {
        component: String,
        path: String,
        len: usize,
    },
    Present {
        component: String,
    },
    Gone {
        component: String,
    },
    /// A slot back at a pose.
    SlotPose {
        slot: String,
        position: Vec<f64>,
        rotation: Vec<f64>,
    },
}

impl Expect {
    /// What it is about, for the report (`Elasticity`, `Bones[1].RadiusModifier`, `added`, `removed`, `pose`).
    pub fn what(&self) -> String {
        match self {
            Expect::Value { path, .. } | Expect::Len { path, .. } => path.clone(),
            Expect::Present { .. } => "added".into(),
            Expect::Gone { .. } => "removed".into(),
            Expect::SlotPose { .. } => "rest pose".into(),
        }
    }

    /// The planned value as text.
    pub fn planned(&self) -> String {
        match self {
            Expect::Value { value, .. } => text(value),
            Expect::Len { len, .. } => len.to_string(),
            Expect::Present { .. } => "there".into(),
            Expect::Gone { .. } => "gone".into(),
            Expect::SlotPose { position, .. } => format!("{position:?}"),
        }
    }
}

/// How one expectation read back.
#[derive(Debug, Clone, PartialEq)]
pub enum Checked {
    Ok,
    Differs {
        expected: String,
        found: String,
    },
    /// Not in the read.
    Missing,
    /// Reads driven: not compared.
    Driven,
}

fn shown(s: Shown) -> String {
    match s {
        Shown::Text(t) => t,
        Shown::Yes => "true".into(),
        Shown::No => "false".into(),
        Shown::Empty => "none".into(),
        Shown::Missing => "missing".into(),
        Shown::Unknown => "unknown".into(),
    }
}

fn text(w: &W) -> String {
    match w {
        W::Value(t) => shown(show(Some(t))),
        W::Ref(Some(id)) => id.clone(),
        W::Ref(None) => "none".into(),
        W::List(l) => format!("{} entries", l.len()),
        W::Object(m) => format!("{} values", m.len()),
    }
}

/// A rotation equal to another or its negation.
fn same_rotation(a: &[f64], b: &[f64]) -> bool {
    let close = |p: f64, q: f64| (p - q).abs() <= 1e-4;
    a.len() == b.len()
        && (a.iter().zip(b).all(|(p, q)| close(*p, *q))
            || a.iter().zip(b).all(|(p, q)| close(*p, -*q)))
}

fn same_written(live: &LiveAvatar, expected: &W, found: &Typed) -> bool {
    match (expected, &found.value) {
        (W::Value(e), Val::Floats(f))
            if e.ty == Some(avipack_core::resonite::expected::Ty::FloatQ) =>
        {
            matches!(&e.value, Val::Floats(x) if same_rotation(x, f))
        }
        (W::Value(e), _) => same_value(e, found),
        (W::Ref(None), v) => matches!(v, Val::Null),
        (W::Ref(Some(id)), Val::Ref(k)) => live.ids.get(id) == Some(k),
        (W::Ref(Some(id)), Val::Dangling(d)) => id == d,
        _ => false,
    }
}

fn found_text(live: &LiveAvatar, t: &Typed) -> String {
    match &t.value {
        Val::Ref(k) => {
            // the id the read gives for it, to compare with the id written
            live.ids
                .iter()
                .find(|(_, v)| *v == k)
                .map_or_else(|| k.to_string(), |(id, _)| id.clone())
        }
        _ => shown(show(Some(t))),
    }
}

/// The key of a member of the component with id `component`.
fn member(live: &LiveAvatar, component: &str, path: &str) -> Option<Key> {
    let c = live.ids.get(component)?;
    c.component.as_ref()?;
    Some(Key {
        slot: c.slot.clone(),
        component: c.component.clone(),
        member: path.to_owned(),
    })
}

/// Whether the component with this id is in the read.
fn present(live: &LiveAvatar, component: &str) -> bool {
    live.ids
        .get(component)
        .is_some_and(|k| k.component.is_some() && k.member.is_empty())
}

/// Every expectation against the read after the write, in order.
pub fn check(expects: &[Expect], live: &LiveAvatar) -> Vec<Checked> {
    expects
        .iter()
        .map(|e| match e {
            Expect::Value {
                component,
                path,
                value,
            } => {
                let Some(k) = member(live, component, path) else {
                    return Checked::Missing;
                };
                match live.get(&k) {
                    None => Checked::Missing,
                    Some(_) if live.is_driven(&k) => Checked::Driven,
                    Some(t) if same_written(live, value, t) => Checked::Ok,
                    Some(t) => Checked::Differs {
                        expected: text(value),
                        found: found_text(live, t),
                    },
                }
            }
            Expect::Len {
                component,
                path,
                len,
            } => match member(live, component, path).and_then(|k| live.get(&k).cloned()) {
                Some(Typed {
                    value: Val::Count(n),
                    ..
                }) if n == *len => Checked::Ok,
                Some(Typed {
                    value: Val::Count(n),
                    ..
                }) => Checked::Differs {
                    expected: len.to_string(),
                    found: n.to_string(),
                },
                _ => Checked::Missing,
            },
            Expect::Present { component } => {
                if present(live, component) {
                    Checked::Ok
                } else {
                    Checked::Missing
                }
            }
            Expect::Gone { component } => {
                if present(live, component) {
                    Checked::Differs {
                        expected: "gone".into(),
                        found: "there".into(),
                    }
                } else {
                    Checked::Ok
                }
            }
            Expect::SlotPose {
                slot,
                position,
                rotation,
            } => {
                let Some(path) = live
                    .ids
                    .get(slot)
                    .filter(|k| k.component.is_none() && k.member.is_empty())
                    .map(|k| k.slot.clone())
                else {
                    return Checked::Missing;
                };
                let Some(s) = live.tree.slot(&path) else {
                    return Checked::Missing;
                };
                let field = |f: &str| Key {
                    slot: path.clone(),
                    component: None,
                    member: f.into(),
                };
                if live.is_driven(&field("Position")) || live.is_driven(&field("Rotation")) {
                    return Checked::Driven;
                }
                let floats = |f: &str| match s.field(f).map(|t| &t.value) {
                    Some(Val::Floats(v)) => v.clone(),
                    _ => Vec::new(),
                };
                let (p, r) = (floats("Position"), floats("Rotation"));
                let close = |a: &[f64], b: &[f64]| {
                    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-4)
                };
                if close(position, &p) && same_rotation(rotation, &r) {
                    Checked::Ok
                } else {
                    Checked::Differs {
                        expected: format!("{position:?} {rotation:?}"),
                        found: format!("{p:?} {r:?}"),
                    }
                }
            }
        })
        .collect()
}
