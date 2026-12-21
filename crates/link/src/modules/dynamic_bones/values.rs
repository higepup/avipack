//! The in-game values of each chain for the Bones page (task 132; doc/resonite_link/compare_sync.md, the module
//! API): per chain (a row of the comparison, matched by its root bone) every value as the world has it, whether it
//! is driven, and Take: the in-game values written into core's `DynamicBoneSettings`. The module knows Resonite's
//! member names and how they map onto core's fields; the page only names core's fields (their JSON names,
//! `inertia`, `inertiaForce`, …) and applies what Take gives it.

use avipack_core::config::{DynamicBoneBone, DynamicBoneSettings};
use avipack_core::resonite::expected::{Typed, Val};

use super::{Chain, DynamicBones, slot_name};
use crate::compare::{Context, RowKind, same_value};

/// A core field of `DynamicBoneSettings` to write into.
pub enum FieldMut<'a> {
    Num(&'a mut f32),
    Bool(&'a mut bool),
    Xyz(&'a mut [f32; 3]),
}

macro_rules! fields {
    ($(($core:literal, $member:literal, $f:ident, $kind:ident)),* $(,)?) => {
        /// Core's field (its JSON name in the config) -> Resonite's member, in the order of
        /// [`super::VALUES`].
        pub const FIELDS: &[(&str, &str)] = &[$(($core, $member)),*];

        fn field_mut<'a>(d: &'a mut DynamicBoneSettings, core: &str) -> Option<FieldMut<'a>> {
            match core {
                $($core => Some(FieldMut::$kind(&mut d.$f)),)*
                _ => None,
            }
        }
    };
}

fields![
    ("inertia", "Inertia", inertia, Num),
    ("inertiaForce", "InertiaForce", inertia_force, Num),
    ("damping", "Damping", damping, Num),
    ("elasticity", "Elasticity", elasticity, Num),
    ("stiffness", "Stiffness", stiffness, Num),
    (
        "simulateTerminalBones",
        "SimulateTerminalBones",
        simulate_terminal_bones,
        Bool
    ),
    ("baseBoneRadius", "BaseBoneRadius", base_bone_radius, Num),
    (
        "dynamicPlayerCollision",
        "DynamicPlayerCollision",
        dynamic_player_collision,
        Bool
    ),
    (
        "collideWithOwnBody",
        "CollideWithOwnBody",
        collide_with_own_body,
        Bool
    ),
    (
        "collideWithHead",
        "CollideWithHead",
        collide_with_head,
        Bool
    ),
    (
        "collideWithBody",
        "CollideWithBody",
        collide_with_body,
        Bool
    ),
    (
        "collideWithLeftHand",
        "CollideWithLeftHand",
        collide_with_left_hand,
        Bool
    ),
    (
        "collideWithRightHand",
        "CollideWithRightHand",
        collide_with_right_hand,
        Bool
    ),
    ("gravity", "Gravity", gravity, Xyz),
    (
        "useUserGravityDirection",
        "UseUserGravityDirection",
        use_user_gravity_direction,
        Bool
    ),
    ("localForce", "LocalForce", local_force, Xyz),
    ("globalStretch", "GlobalStretch", global_stretch, Num),
    ("maxStretchRatio", "MaxStretchRatio", max_stretch_ratio, Num),
    (
        "stretchRestoreSpeed",
        "StretchRestoreSpeed",
        stretch_restore_speed,
        Num
    ),
    ("isGrabbable", "IsGrabbable", is_grabbable, Bool),
    ("allowSteal", "AllowSteal", allow_steal, Bool),
    (
        "ignoreGrabOnFirstBone",
        "IgnoreGrabOnFirstBone",
        ignore_grab_on_first_bone,
        Bool
    ),
    (
        "grabRadiusTolerance",
        "GrabRadiusTolerance",
        grab_radius_tolerance,
        Num
    ),
    (
        "grabReleaseDistance",
        "GrabReleaseDistance",
        grab_release_distance,
        Num
    ),
    ("grabSlipping", "GrabSlipping", grab_slipping, Bool),
    (
        "grabTerminalBones",
        "GrabTerminalBones",
        grab_terminal_bones,
        Bool
    ),
];

/// A value as the app holds it, to compare with the in-game one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppValue {
    Num(f64),
    Bool(bool),
    Xyz([f64; 3]),
}

impl AppValue {
    /// The in-game value as the app would hold it; `None` for a value of another shape.
    pub fn of(t: &Typed) -> Option<AppValue> {
        match &t.value {
            Val::Float(f) => Some(AppValue::Num(*f)),
            Val::Int(i) => Some(AppValue::Num(*i as f64)),
            Val::Bool(b) => Some(AppValue::Bool(*b)),
            Val::Floats(v) if v.len() == 3 => Some(AppValue::Xyz([v[0], v[1], v[2]])),
            _ => None,
        }
    }

    fn typed(&self) -> Typed {
        Typed {
            ty: None,
            value: match self {
                AppValue::Num(f) => Val::Float(*f),
                AppValue::Bool(b) => Val::Bool(*b),
                AppValue::Xyz(v) => Val::Floats(v.to_vec()),
            },
        }
    }

    /// Writes this value into a core field of the same shape; true when it changed something.
    pub fn write(&self, into: FieldMut<'_>) -> bool {
        match (self, into) {
            (AppValue::Num(f), FieldMut::Num(v)) => set(v, *f as f32),
            (AppValue::Bool(b), FieldMut::Bool(v)) => set(v, *b),
            (AppValue::Xyz(x), FieldMut::Xyz(v)) => set(v, x.map(|f| f as f32)),
            _ => false,
        }
    }

    /// The app's value of a core field.
    pub fn read(from: &FieldMut<'_>) -> AppValue {
        match from {
            FieldMut::Num(v) => AppValue::Num(f64::from(**v)),
            FieldMut::Bool(v) => AppValue::Bool(**v),
            FieldMut::Xyz(v) => AppValue::Xyz(v.map(f64::from)),
        }
    }
}

fn set<T: PartialEq>(v: &mut T, new: T) -> bool {
    let changed = *v != new;
    *v = new;
    changed
}

/// Whether the in-game value is the app's (the comparison's equality: floats within its tolerance).
pub fn same(world: &Typed, app: &AppValue) -> bool {
    same_value(&app.typed(), world)
}

/// One value of a chain as the world has it.
#[derive(Debug, Clone, PartialEq)]
pub enum InGame {
    Value(Typed),
    /// Something in the world drives it (the user's ProtoFlux): not compared, not taken.
    Driven,
    /// The world's chain has no such member.
    Missing,
}

/// One bone entry of a world chain.
#[derive(Debug, Clone, PartialEq)]
pub struct InGameBone {
    /// The bone's name (its slot's name).
    pub name: String,
    pub radius: Option<f64>,
    pub collide: Option<bool>,
}

/// A chain the world has, as the page shows it (one row of the comparison).
#[derive(Debug, Clone, PartialEq)]
pub struct InGameChain {
    /// The row's index among the module's rows (what a Send picks).
    pub row: usize,
    /// Same, Differs or OnlyInWorld.
    pub kind: RowKind,
    /// The chain's root bone (the row's subject).
    pub root: String,
    /// The host slot's path.
    pub slot: String,
    /// Per Resonite member of [`FIELDS`].
    values: Vec<(&'static str, InGame)>,
    /// The bones the world's chain lists, in its order.
    pub bones: Vec<InGameBone>,
    /// The bone list is not the project's: the bones are not taken (they come from the model).
    pub bones_differ: bool,
    /// How well it matched the project's chain (task 135); `None` for a chain only in the world.
    pub score: Option<crate::compare::Score>,
}

/// One project chain only in the project (not in the world): its row and root, for Send (it adds it).
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectOnly {
    pub row: usize,
    pub root: String,
}

/// Every row of the module as the page needs it: the chains the world has (matched or only in the world) and the
/// project's chains it lacks. Same order and indices as [`crate::compare::Module::compare`].
pub fn in_game(cx: &Context<'_>) -> (Vec<InGameChain>, Vec<ProjectOnly>) {
    let mut chains = Vec::new();
    let mut only = Vec::new();
    for (row, pair) in DynamicBones.pairs(cx).into_iter().enumerate() {
        match &pair.world {
            Some(w) => chains.push(InGameChain {
                row,
                kind: pair.row.kind,
                root: pair.row.subject.clone(),
                slot: pair.row.slot.clone(),
                values: values_of(cx, w),
                bones: w
                    .bones
                    .iter()
                    .map(|b| InGameBone {
                        name: b
                            .slot
                            .as_deref()
                            .map(|s| slot_name(&cx.world.tree, s))
                            .unwrap_or_default(),
                        radius: b.radius,
                        collide: b.collide,
                    })
                    .collect(),
                bones_differ: pair.replace,
                score: pair.row.score,
            }),
            None => only.push(ProjectOnly {
                row,
                root: pair.row.subject.clone(),
            }),
        }
    }
    (chains, only)
}

fn values_of(cx: &Context<'_>, w: &Chain<'_>) -> Vec<(&'static str, InGame)> {
    FIELDS
        .iter()
        .map(|(_, member)| {
            let v = if cx.world.is_driven(&w.member_key(member)) {
                InGame::Driven
            } else {
                w.value(member)
                    .map_or(InGame::Missing, |t| InGame::Value(t.clone()))
            };
            (*member, v)
        })
        .collect()
}

fn member_of(core: &str) -> Option<&'static str> {
    FIELDS.iter().find(|(c, _)| *c == core).map(|(_, m)| *m)
}

impl InGameChain {
    /// The in-game value of a core field (`inertia`, `gravity`, …).
    pub fn value(&self, core: &str) -> Option<&InGame> {
        let member = member_of(core)?;
        self.values
            .iter()
            .find(|(m, _)| *m == member)
            .map(|(_, v)| v)
    }

    /// The world's entry for a bone, while the bone list is the project's.
    pub fn bone(&self, name: &str) -> Option<&InGameBone> {
        (!self.bones_differ)
            .then(|| self.bones.iter().find(|b| b.name == name))
            .flatten()
    }

    /// The names of the bones below the root (what a new project chain lists; the root of a chain on its parent
    /// is its only bone).
    pub fn bones_below_root(&self) -> Vec<String> {
        self.bones
            .iter()
            .map(|b| b.name.clone())
            .filter(|n| *n != self.root)
            .collect()
    }

    /// Writes the in-game value of one core field into `d`; true when it changed something. A driven or missing
    /// value is not taken.
    pub fn take_field(&self, core: &str, d: &mut DynamicBoneSettings) -> bool {
        let (Some(InGame::Value(t)), Some(f)) = (self.value(core), field_mut(d, core)) else {
            return false;
        };
        AppValue::of(t).is_some_and(|v| v.write(f))
    }

    /// Writes one bone's in-game radius and collide into `d.bones` where they differ from `current` (the values
    /// the page shows for it: stored or worked out); true when it changed something.
    pub fn take_bone(
        &self,
        name: &str,
        current: DynamicBoneBone,
        d: &mut DynamicBoneSettings,
    ) -> bool {
        let Some(b) = self.bone(name) else {
            return false;
        };
        let new = DynamicBoneBone {
            radius_modifier: b.radius.map_or(current.radius_modifier, |r| r as f32),
            collide: b.collide.unwrap_or(current.collide),
        };
        let radius_differs = b.radius.is_some_and(|r| {
            !same(
                &AppValue::Num(r).typed(),
                &AppValue::Num(f64::from(current.radius_modifier)),
            )
        });
        let differs = radius_differs || new.collide != current.collide;
        if !differs {
            return false;
        }
        d.bones.insert(name.to_owned(), new);
        true
    }

    /// Takes every in-game value of the chain into `d`: its values, and per bone its radius and collide where the
    /// bone list is the project's (`bones`: each bone of the chain with the values the page shows). True when
    /// something changed.
    pub fn take(&self, d: &mut DynamicBoneSettings, bones: &[(String, DynamicBoneBone)]) -> bool {
        let mut changed = false;
        for (core, _) in FIELDS {
            if let Some(InGame::Value(t)) = self.value(core)
                && let Some(v) = AppValue::of(t)
                && let Some(f) = field_mut(d, core)
                && !same(t, &AppValue::read(&f))
            {
                changed |= v.write(f);
            }
        }
        for (name, current) in bones {
            changed |= self.take_bone(name, *current, d);
        }
        changed
    }

    /// Whether anything Take would take differs from `d` and `bones` (as [`InGameChain::take`] gets them).
    pub fn differs(&self, d: &DynamicBoneSettings, bones: &[(String, DynamicBoneBone)]) -> bool {
        let mut copy = d.clone();
        self.take(&mut copy, bones)
    }
}

#[cfg(test)]
mod tests {
    use super::super::VALUES;
    use super::*;

    #[test]
    fn every_value_maps_onto_a_core_field() {
        let members: Vec<&str> = FIELDS.iter().map(|(_, m)| *m).collect();
        assert_eq!(members, VALUES);
        let json = serde_json::to_value(DynamicBoneSettings::default()).unwrap();
        let mut d = DynamicBoneSettings::default();
        for (core, _) in FIELDS {
            assert!(json.get(core).is_some(), "{core} is not a core field");
            assert!(field_mut(&mut d, core).is_some());
        }
    }

    #[test]
    fn values_compare_and_write_as_the_app_holds_them() {
        let t = |v: Val| Typed { ty: None, value: v };
        assert!(same(&t(Val::Float(0.55)), &AppValue::Num(0.550001)));
        assert!(!same(&t(Val::Float(0.55)), &AppValue::Num(0.6)));
        let mut d = DynamicBoneSettings::default();
        let v = AppValue::of(&t(Val::Floats(vec![0.0, -2.0, 0.0]))).unwrap();
        assert!(v.write(field_mut(&mut d, "gravity").unwrap()));
        assert_eq!(d.gravity, [0.0, -2.0, 0.0]);
        assert!(!v.write(field_mut(&mut d, "gravity").unwrap()));
        // another shape is not written
        assert!(!AppValue::Bool(true).write(field_mut(&mut d, "inertia").unwrap()));
    }
}
