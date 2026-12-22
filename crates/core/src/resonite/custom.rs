//! The user's own dynamic variable spaces beside the avatar standard's (task 089; doc/resonite_avatar.md, custom
//! spaces beside the standard): one `DynamicVariableSpace` per space on the root, its variables named
//! `<space>/<name>`, for worn systems that need parts the standard doesn't name (attachment points, settings).
//!
//! ```text
//! <avatar>            DynamicVariableSpace "<space>" per space; value variables (DynamicValueVariable<T>)
//!   <slot>            DynamicReferenceVariable<Slot> on the slot a variable names
//!     <path>/<new>    a new slot (the picker's path below the slot) at its position and rotation, its Slot
//!                     variable on it
//!   Model/<mesh>      DynamicReferenceVariable<SkinnedMeshRenderer>
//!   <material>        DynamicReferenceVariable<IAssetProvider<Material>> on the material's slot
//! ```
//!
//! [`check`] says per space and variable what is written or why not, for the writer ([`add`]) and the page.

use std::collections::{BTreeMap, BTreeSet};

use super::Built;
use super::bson::Value;
use super::record::{SlotId, Tree};
use super::standard::{self, Found};
use crate::config::{
    AvatarConfig, CustomSpace, CustomValue, Placement, SlotRef, SlotTarget, colored_name,
    parse_rgb, plain_name, suffix_parts,
};

/// Why a space or variable is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The name is empty.
    NoName,
    /// Another space, or another variable of the same type in the space, has the same (cleaned) name; the first
    /// one is written.
    Duplicate,
    /// The space is named like the standard's (`Avatar`): its names belong to the standard.
    StandardSpace,
    /// What it points at is not in the package (a mesh that is Off, a bone, the menu, the avatar setup's proxies).
    Missing,
    /// A colour that is not `#rrggbb`.
    BadColor,
    /// A new slot (the space's placement, or a variable's slot) without a name: its picker's path is empty (task
    /// 127).
    NoSlotName,
}

/// What [`check`] found for one variable.
#[derive(Debug, Clone, PartialEq)]
pub struct VariableCheck {
    /// The cleaned name, without the space.
    pub name: String,
    /// The Resonite type it holds, as shown.
    pub type_name: &'static str,
    pub problem: Option<Problem>,
}

/// What [`check`] found for one space.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceCheck {
    /// The cleaned name.
    pub name: String,
    pub problem: Option<Problem>,
    pub variables: Vec<VariableCheck>,
}

/// The Resonite type a variable holds (shown in the type colours).
pub fn type_name(v: &CustomValue) -> &'static str {
    match v {
        CustomValue::Slot { .. } | CustomValue::NewSlot { .. } => "Slot",
        CustomValue::Bool { .. } => "bool",
        CustomValue::Float { .. } => "float",
        CustomValue::Int { .. } => "int",
        CustomValue::Text { .. } => "string",
        CustomValue::Color { .. } => "colorX",
        CustomValue::Renderer { .. } => "SkinnedMeshRenderer",
        CustomValue::Material { .. } => "IAssetProvider<Material>",
    }
}

/// Whether `found` has the slot `r` names (`Systems` is made when missing).
pub(super) fn has_slot(found: &Found, r: &SlotRef) -> bool {
    match r {
        SlotRef::Root | SlotRef::Systems => true,
        SlotRef::Menu => found.menu,
        SlotRef::Proxy { node } => {
            found.avatar_setup && standard::PROXY_NODES.contains(&node.as_str())
        }
        SlotRef::Mesh { mesh } => found.meshes.contains(mesh),
        SlotRef::Bone { bone } => found.bones.contains(bone),
    }
}

/// Every space and variable with its cleaned name and what keeps it from being written.
pub fn check(spaces: &[CustomSpace], found: &Found) -> Vec<SpaceCheck> {
    let mut space_names = BTreeSet::new();
    spaces
        .iter()
        .map(|s| {
            let name = standard::clean(&s.name);
            let problem = if s.name.trim().is_empty() {
                Some(Problem::NoName)
            } else if name == standard::SPACE {
                Some(Problem::StandardSpace)
            } else if !space_names.insert(name.clone()) {
                Some(Problem::Duplicate)
            } else if matches!(&s.placement, Some(Placement::NewSlot(p)) if suffix_parts(&p.suffix).is_empty())
            {
                Some(Problem::NoSlotName)
            } else {
                None
            };
            let mut taken = BTreeSet::new();
            let variables = s
                .variables
                .iter()
                .map(|v| {
                    let name = standard::clean(&v.name);
                    let type_name = type_name(&v.value);
                    let missing = match &v.value {
                        CustomValue::Slot { slot } => !has_slot(found, slot),
                        CustomValue::NewSlot { slot, .. } => !has_slot(found, slot),
                        CustomValue::Renderer { mesh } => !found.meshes.contains(mesh),
                        CustomValue::Material { material } => {
                            !found.materials.contains(&Some(material.clone()))
                        }
                        _ => false,
                    };
                    let problem = if v.name.trim().is_empty() {
                        Some(Problem::NoName)
                    } else if !taken.insert((name.clone(), type_name)) {
                        Some(Problem::Duplicate)
                    } else if matches!(&v.value, CustomValue::NewSlot { suffix, .. } if suffix_parts(suffix).is_empty())
                    {
                        Some(Problem::NoSlotName)
                    } else if missing {
                        Some(Problem::Missing)
                    } else if matches!(&v.value, CustomValue::Color { value } if parse_rgb(value).is_none())
                    {
                        Some(Problem::BadColor)
                    } else {
                        None
                    };
                    VariableCheck {
                        name,
                        type_name,
                        problem,
                    }
                })
                .collect();
            SpaceCheck {
                name,
                problem,
                variables,
            }
        })
        .collect()
}

/// The child of the root named `name`, never an item's slot ([`Tree::child_named`]).
fn root_child(tree: &Tree, name: &str) -> Option<SlotId> {
    tree.child_named(tree.root(), |n| n == name)
}

/// The slot `r` names when the tree and its bones are enough to find it: the root, `Systems` (made when missing) or
/// a bone. `None` for a bone that is not there and for every other kind ([`slot_of`]).
pub(super) fn tree_slot(
    tree: &mut Tree,
    bones: &BTreeMap<String, SlotId>,
    r: &SlotRef,
) -> Option<SlotId> {
    let root = tree.root();
    match r {
        SlotRef::Root => Some(root),
        SlotRef::Systems => Some(
            root_child(tree, standard::SYSTEMS_SLOT)
                .unwrap_or_else(|| tree.add_slot(root, standard::SYSTEMS_SLOT)),
        ),
        SlotRef::Bone { bone } => bones.get(bone).copied(),
        SlotRef::Menu | SlotRef::Proxy { .. } | SlotRef::Mesh { .. } => None,
    }
}

/// The slot `r` names in a built package (the `Systems` slot made when the standard didn't make it).
pub(super) fn slot_of(built: &mut Built, r: &SlotRef) -> Option<SlotId> {
    match r {
        SlotRef::Root | SlotRef::Systems | SlotRef::Bone { .. } => {
            tree_slot(&mut built.builder.tree, &built.bones, r)
        }
        SlotRef::Menu => built.menu,
        SlotRef::Proxy { node } => built
            .avatar
            .as_ref()?
            .proxies
            .iter()
            .find(|(n, _)| n == node)
            .map(|(_, s)| *s),
        SlotRef::Mesh { mesh } => built
            .meshes
            .iter()
            .find(|m| &m.name == mesh)
            .map(|m| m.slot),
    }
}

/// The slot a picker's path ends in below `base` (task 127): each part a child found by its name without rich text
/// tags, or made when missing (a plain name; the last part's name coloured `color`). Made once: pickers naming the
/// same path share it. A material's, texture's or toggle logic's own slot is never taken for a part
/// ([`Tree::child_named`]). Returns the slot and whether the last part was made here; `base` for an empty path.
pub(super) fn path_slot(
    tree: &mut Tree,
    base: SlotId,
    suffix: &str,
    color: Option<&str>,
) -> (SlotId, bool) {
    let parts = suffix_parts(suffix);
    let mut at = base;
    let mut made = false;
    for (i, part) in parts.iter().enumerate() {
        let found = tree.child_named(at, |n| plain_name(n) == *part);
        (at, made) = match found {
            Some(s) => (s, false),
            None => {
                let name = if i + 1 == parts.len() {
                    colored_name(part, color)
                } else {
                    (*part).to_owned()
                };
                (tree.add_slot(at, &name), true)
            }
        };
    }
    (at, made)
}

/// The slot a [`Placement`] puts variables on: `None` for each on its part, for a new slot without a name (the
/// caller reports it) and for a slot that is not in the package. A path below the slot is made once and shared by
/// every box and space naming it ([`path_slot`]).
pub(super) fn placement_slot(built: &mut Built, p: &Placement) -> Option<SlotId> {
    let pick = match p {
        Placement::Own => return None,
        Placement::NewSlot(pick) if suffix_parts(&pick.suffix).is_empty() => return None,
        Placement::Slot(pick) | Placement::NewSlot(pick) => pick,
    };
    let base = slot_of(built, &pick.slot)?;
    let tree = &mut built.builder.tree;
    Some(path_slot(tree, base, &pick.suffix, pick.color.as_deref()).0)
}

/// Whether `found` has what a [`SlotTarget`] needs: the slot, or the slot a new slot's path starts from.
pub(super) fn has_target(found: &Found, t: &SlotTarget) -> bool {
    match t {
        SlotTarget::Slot { slot } | SlotTarget::NewSlot { slot, .. } => has_slot(found, slot),
    }
}

/// A new slot at the end of `suffix` below `slot`, at its position and rotation when it is made here (a slot that
/// is there already keeps its own); `None` when the path is empty or the slot is not in the package.
pub(super) fn new_slot(
    built: &mut Built,
    slot: &SlotRef,
    suffix: &str,
    color: Option<&str>,
    position: [f32; 3],
    rotation: [f32; 3],
) -> Option<SlotId> {
    if suffix_parts(suffix).is_empty() {
        return None;
    }
    let base = slot_of(built, slot)?;
    let (s, made) = path_slot(&mut built.builder.tree, base, suffix, color);
    if made {
        built
            .builder
            .tree
            .set_transform(s, position, euler(rotation), [1.0; 3]);
    }
    Some(s)
}

/// The slot a [`SlotTarget`] names in a built package: the slot, or a new slot ([`new_slot`]).
pub(super) fn target_slot(built: &mut Built, t: &SlotTarget) -> Option<SlotId> {
    match t {
        SlotTarget::Slot { slot } => slot_of(built, slot),
        SlotTarget::NewSlot {
            slot,
            suffix,
            color,
            position,
            rotation,
        } => new_slot(built, slot, suffix, color.as_deref(), *position, *rotation),
    }
}

/// Euler angles in degrees (X, Y, Z; applied Z, then X, then Y, as Unity and Resonite's inspector show them) as a
/// quaternion `[x, y, z, w]`.
pub fn euler(deg: [f32; 3]) -> [f32; 4] {
    let half = deg.map(|d| d.to_radians() / 2.0);
    let (sx, cx) = half[0].sin_cos();
    let (sy, cy) = half[1].sin_cos();
    let (sz, cz) = half[2].sin_cos();
    // q = qy * qx * qz
    [
        cy * sx * cz + sy * cx * sz,
        sy * cx * cz - cy * sx * sz,
        cy * cx * sz - sy * sx * cz,
        cy * cx * cz + sy * sx * sz,
    ]
}

/// Adds the custom spaces and their variables to a built package (after the standard). A space or variable with
/// a [`Problem`] is left out.
pub fn add(built: &mut Built, config: &AvatarConfig, derived: &crate::derived::DerivedData) {
    let spaces = &config.resonite.custom_spaces;
    if spaces.is_empty() {
        return;
    }
    let found = Found::of_built(built, config, derived);
    let checks = check(spaces, &found);
    let root = built.builder.tree.root();
    for (space, c) in spaces.iter().zip(&checks) {
        if c.problem.is_some() {
            continue;
        }
        {
            let mut comp = built.builder.tree.component(root, "DynamicVariableSpace");
            comp.value("SpaceName", c.name.as_str())
                .value("OnlyDirectBinding", false);
            comp.finish();
        }
        // where its variables go (task 109); none: values on the root, references on their parts
        let placement = space
            .placement
            .clone()
            .unwrap_or_else(Placement::default_new_slot);
        // no empty new slot for a space with nothing written
        let place = if c.variables.iter().any(|v| v.problem.is_none()) {
            placement_slot(built, &placement)
        } else {
            None
        };
        for (v, vc) in space.variables.iter().zip(&c.variables) {
            if vc.problem.is_some() {
                continue;
            }
            let name = format!("{}/{}", c.name, vc.name);
            let reference = |built: &mut Built, slot: SlotId, ty: &str, target: &str| {
                let mut comp = built.builder.tree.component(
                    place.unwrap_or(slot),
                    &format!("DynamicReferenceVariable<{ty}>"),
                );
                comp.value("VariableName", name.as_str())
                    .reference("Reference", Some(target))
                    .value("OverrideOnLink", false);
                comp.finish();
            };
            let value = |built: &mut Built, ty: &str, v: Value| {
                let mut comp = built.builder.tree.component(
                    place.unwrap_or(root),
                    &format!("DynamicValueVariable<{ty}>"),
                );
                comp.value("VariableName", name.as_str())
                    .value("Value", v)
                    .value("OverrideOnLink", false);
                comp.finish();
            };
            const SLOT: &str = "[FrooxEngine]FrooxEngine.Slot";
            match &v.value {
                CustomValue::Slot { slot } => {
                    if let Some(s) = slot_of(built, slot) {
                        let id = built.builder.tree.fields(s).id.clone();
                        reference(built, s, SLOT, &id);
                    }
                }
                CustomValue::NewSlot {
                    slot,
                    suffix,
                    color,
                    position,
                    rotation,
                } => {
                    if let Some(s) =
                        new_slot(built, slot, suffix, color.as_deref(), *position, *rotation)
                    {
                        let id = built.builder.tree.fields(s).id.clone();
                        reference(built, s, SLOT, &id);
                    }
                }
                CustomValue::Bool { value: x } => value(built, "bool", Value::from(*x)),
                CustomValue::Float { value: x } => value(built, "float", Value::float(*x)),
                CustomValue::Int { value: x } => value(built, "int", Value::from(*x)),
                CustomValue::Text { value: x } => value(built, "string", Value::str(x)),
                CustomValue::Color { value: x } => {
                    let [r, g, b] = parse_rgb(x)
                        .unwrap_or([255; 3])
                        .map(|c| f32::from(c) / 255.0);
                    value(built, "colorX", super::color([r, g, b, 1.0]));
                }
                CustomValue::Renderer { mesh } => {
                    if let Some(m) = built.meshes.iter().find(|m| &m.name == mesh) {
                        let (slot, id) = (m.slot, m.renderer.id.clone());
                        reference(
                            built,
                            slot,
                            "[FrooxEngine]FrooxEngine.SkinnedMeshRenderer",
                            &id,
                        );
                    }
                }
                CustomValue::Material { material } => {
                    let key = Some(material.clone());
                    if let (Some(slot), Some(id)) = (
                        built.material_slots.get(&key).copied(),
                        built.materials.get(&key).cloned(),
                    ) {
                        reference(
                            built,
                            slot,
                            "[FrooxEngine]FrooxEngine.IAssetProvider<[FrooxEngine]FrooxEngine.Material>",
                            &id,
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::CustomVariable;

    fn var(name: &str, value: CustomValue) -> CustomVariable {
        CustomVariable {
            name: name.into(),
            value,
        }
    }

    fn found() -> Found {
        Found {
            materials: vec![Some("Skin".into())],
            meshes: vec!["Body".into()],
            bones: vec!["Hips".into()],
            avatar_setup: false,
            ..Found::default()
        }
    }

    #[test]
    fn names_are_cleaned_and_duplicates_flagged() {
        let spaces = vec![
            CustomSpace {
                name: "Avatar Ext!".into(),
                placement: None,
                variables: vec![
                    var(
                        "Attach/Wrist",
                        CustomValue::Slot {
                            slot: SlotRef::Root,
                        },
                    ),
                    var(
                        "Attach?Wrist",
                        CustomValue::Slot {
                            slot: SlotRef::Root,
                        },
                    ),
                    // same name, other type: its own variable
                    var("Attach_Wrist", CustomValue::Bool { value: true }),
                    var(" ", CustomValue::Bool { value: true }),
                    var(
                        "Hand",
                        CustomValue::Slot {
                            slot: SlotRef::Bone {
                                bone: "Hand".into(),
                            },
                        },
                    ),
                    var(
                        "Head",
                        CustomValue::Slot {
                            slot: SlotRef::Proxy {
                                node: "Head".into(),
                            },
                        },
                    ),
                    var(
                        "Tint",
                        CustomValue::Color {
                            value: "nope".into(),
                        },
                    ),
                    var(
                        "Skin",
                        CustomValue::Material {
                            material: "Skin".into(),
                        },
                    ),
                ],
            },
            CustomSpace {
                name: "Avatar_Ext_".into(),
                placement: None,
                variables: vec![],
            },
            CustomSpace {
                name: "Avatar".into(),
                placement: None,
                variables: vec![],
            },
            CustomSpace::default(),
        ];
        let c = check(&spaces, &found());
        assert_eq!(c[0].name, "Avatar Ext_");
        assert_eq!(c[0].problem, None);
        let vars: Vec<(&str, Option<Problem>)> = c[0]
            .variables
            .iter()
            .map(|v| (v.name.as_str(), v.problem))
            .collect();
        assert_eq!(
            vars,
            [
                ("Attach_Wrist", None),
                ("Attach_Wrist", Some(Problem::Duplicate)),
                ("Attach_Wrist", None),
                ("_", Some(Problem::NoName)),
                ("Hand", Some(Problem::Missing)),
                ("Head", Some(Problem::Missing)),
                ("Tint", Some(Problem::BadColor)),
                ("Skin", None),
            ]
        );
        assert_eq!(c[1].problem, None, "Avatar_Ext_ is another name");
        assert_eq!(c[2].problem, Some(Problem::StandardSpace));
        assert_eq!(c[3].problem, Some(Problem::NoName));
    }

    #[test]
    fn euler_angles_turn_like_unity() {
        let close = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
        let h = std::f32::consts::FRAC_1_SQRT_2;
        assert!(close(euler([0.0; 3]), [0.0, 0.0, 0.0, 1.0]));
        assert!(close(euler([90.0, 0.0, 0.0]), [h, 0.0, 0.0, h]));
        assert!(close(euler([0.0, 90.0, 0.0]), [0.0, h, 0.0, h]));
        assert!(close(euler([0.0, 0.0, 90.0]), [0.0, 0.0, h, h]));
        // Z first, then X, then Y: (90, 90, 0) is Y * X
        assert!(close(euler([90.0, 90.0, 0.0]), [0.5, 0.5, -0.5, 0.5]));
    }
}
