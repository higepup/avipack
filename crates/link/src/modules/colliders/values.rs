//! The in-game values of each collider for the Bones page (task 167; doc/resonite_link/colliders.md): per sphere of a
//! project's collider what the world has, and Take: written into core's `ColliderSphere`s; the spheres only the world
//! has, with what the config would hold for them or why it can't.

use avipack_core::config::ColliderSphere;
use avipack_core::resonite::expected::{Key, Val};

use super::{
    FIELD_BONE, FIELD_OFFSET, FIELD_RADIUS, Found, NOTE_DRIVEN, NOTE_NO_BONE, NOTE_OFF, NOTE_SCALE,
    pairs, slot_name, typed,
};
use crate::compare::{AppValue, Context, FieldDiff, FieldMut, InGame, Note, RowKind, Score, same};

/// A sphere of a project's collider that the world has.
#[derive(Debug, Clone, PartialEq)]
pub struct InGameSphere {
    /// The row's index among the module's rows (what a Send picks).
    pub row: usize,
    /// Same, Differs or NotComparable.
    pub kind: RowKind,
    /// The collider's name, and which of its spheres.
    pub collider: String,
    pub sphere: usize,
    /// In metres, in the bone's axes: what the config holds.
    pub radius: InGame,
    pub offset: InGame,
    /// What differs besides the radius and the offset (its bone, switched off): not taken.
    pub other: Vec<FieldDiff>,
    /// Why it can't be compared, and what else the row says (a chain that needs a Send).
    pub notes: Vec<Note>,
    pub score: Option<Score>,
}

/// A sphere of a project's collider that the world lacks.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectOnlySphere {
    pub row: usize,
    pub collider: String,
    pub sphere: usize,
}

/// A sphere only the world has.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldOnlySphere {
    pub row: usize,
    /// The component in the aligned read.
    pub key: Key,
    /// Its slot's name.
    pub name: String,
    /// Its bone's name and the sphere as the config would hold it, or why it can't.
    pub take: Result<(String, ColliderSphere), Note>,
    /// The root bones of the world's chains that name it.
    pub chains: Vec<String>,
}

fn sphere(radius: f64, offset: [f64; 3]) -> ColliderSphere {
    ColliderSphere {
        radius: radius as f32,
        offset: offset.map(|x| x as f32),
    }
}

/// Every row of the module as the page needs it. Same indices as [`crate::compare::Module::compare`].
pub fn in_game(
    cx: &Context<'_>,
) -> (
    Vec<InGameSphere>,
    Vec<ProjectOnlySphere>,
    Vec<WorldOnlySphere>,
) {
    let (pairs, lists) = pairs(cx);
    let (mut both, mut project, mut world) = (Vec::new(), Vec::new(), Vec::new());
    for (row, pair) in pairs.into_iter().enumerate() {
        match (&pair.project, &pair.world) {
            (Some(p), Some(w)) => {
                let (collider, sphere) = (p.at.collider.clone(), p.at.sphere);
                let other_bone = pair.row.fields.iter().any(|f| f.field.key == FIELD_BONE);
                both.push(InGameSphere {
                    row,
                    kind: pair.row.kind,
                    collider,
                    sphere,
                    radius: if w.radius_driven(cx.world) {
                        InGame::Driven
                    } else {
                        w.radius()
                            .map_or(InGame::Missing, |r| InGame::Value(typed(Val::Float(r))))
                    },
                    offset: if w.offset_driven(cx.world) {
                        InGame::Driven
                    } else if other_bone || w.place.scale.is_none() {
                        // measured from another bone: no value for this one
                        InGame::Missing
                    } else {
                        InGame::Value(typed(Val::Floats(w.place.offset.to_vec())))
                    },
                    other: pair
                        .row
                        .fields
                        .iter()
                        .filter(|f| !matches!(f.field.key, FIELD_RADIUS | FIELD_OFFSET))
                        .cloned()
                        .collect(),
                    notes: pair
                        .row
                        .note
                        .map(Note::new)
                        .into_iter()
                        .chain(pair.row.notes.iter().cloned())
                        .collect(),
                    score: pair.row.score,
                });
            }
            (Some(p), None) => project.push(ProjectOnlySphere {
                row,
                collider: p.at.collider.clone(),
                sphere: p.at.sphere,
            }),
            (None, Some(w)) => world.push(WorldOnlySphere {
                row,
                key: w.key(""),
                name: w.name(),
                take: takeable(cx, w),
                chains: lists.world_users(&w.key(""), &[]),
            }),
            (None, None) => {}
        }
    }
    (both, project, world)
}

/// A world's sphere as the config would hold it: a bone, a radius and an offset, always on and never driven.
fn takeable(cx: &Context<'_>, w: &Found<'_>) -> Result<(String, ColliderSphere), Note> {
    let live = cx.world;
    let Some(bone) = &w.place.bone else {
        return Err(Note::new(NOTE_NO_BONE));
    };
    if w.radius_driven(live) || w.offset_driven(live) || w.enabled_driven(live) {
        return Err(Note::new(NOTE_DRIVEN));
    }
    let Some(radius) = w.radius() else {
        return Err(Note::new(NOTE_SCALE));
    };
    let off = matches!(
        w.comp.member("Enabled").map(|t| &t.value),
        Some(Val::Bool(false))
    );
    if off || !w.slot.active() {
        return Err(Note::new(NOTE_OFF));
    }
    Ok((slot_name(&live.tree, bone), sphere(radius, w.place.offset)))
}

impl InGameSphere {
    /// Writes the in-game radius and offset into `s` where they differ from it; true when something changed. A
    /// driven value, or an offset from another bone, is not taken.
    pub fn take(&self, s: &mut ColliderSphere) -> bool {
        let mut changed = false;
        for (value, field) in [
            (&self.radius, FieldMut::Num(&mut s.radius)),
            (&self.offset, FieldMut::Xyz(&mut s.offset)),
        ] {
            if let InGame::Value(t) = value
                && let Some(v) = AppValue::of(t)
                && !same(t, &AppValue::read(&field))
            {
                changed |= v.write(field);
            }
        }
        changed
    }

    /// Whether [`InGameSphere::take`] would change something.
    pub fn differs(&self, s: &ColliderSphere) -> bool {
        self.take(&mut s.clone())
    }
}
