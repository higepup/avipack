//! Additional models (task 043, doc/generation.md, additional models): more model files merged into the main one,
//! so their meshes are ordinary meshes everywhere (config, rules, writers).
//!
//! Each additional model is read by Blender like the main model (`derive.py`, its own names). [`merge`] then
//! builds the merged [`ModelData`] the rest of the app sees, pure Rust:
//! - **armature-linked** (clothing): its meshes are bound to the main armature by bone name. A bone the main
//!   armature has (same name) is that bone; a bone named differently that maps to the same humanoid bone as a main
//!   bone not matched by name is that bone ([`match_bones`], task 044, `warn-additional-bones-humanoid`, info; a
//!   humanoid bone without a counterpart gets `warn-additional-bones-unmatched`); any other bone is added to the
//!   main armature under its parent (the
//!   bone of the same name, or one added before it), a root bone under the main armature's first root bone
//!   (`warn-additional-bones-added`, info). Shared bones whose heads are more than 1 cm apart get
//!   `warn-additional-bones-offset` (the piece was modelled on another body). Without an armature of its own it
//!   is attached like a parented model to the automatic bone (`warn-additional-no-armature`, info)
//! - **parented** (hair): attached to one bone of the main armature, the user's choice or automatically the
//!   humanoid head (else a bone named `head`, else the first root bone). It keeps its place: nothing is moved.
//!   Its own armature's bones, if any, are added below that bone (so they can be PhysBone chains); meshes it does
//!   not deform are skinned to the bone with full weight
//! - **name clashes**: a mesh named like a mesh (or the armature object) of the main model or an earlier
//!   additional model, a material named like an earlier material, and an added bone named like any bone of the
//!   main armature or an earlier added one get `_<model file stem>` appended, then `_2`, `_3`... until unique
//!   (`warn-additional-renamed`, info, one per name). The main model's names never change
//!
//! - **offset** (task 050): the user's offset moves the whole file (meshes and bones) before anything above: an
//!   added bone's head and the shared-bone distance check use the moved heads
//!
//! Added bones are listed in [`Armature::added_bones`]; the humanoid mapping leaves them out. The export
//! (`export.py`) imports each file into the main scene and does the same binding with the mapping stored here
//! ([`AdditionalModel`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use crate::derived::{
    AdditionalModel, Armature, AttachMode, Bone, Mesh, ModelData, Severity, Subject, Warning,
};
use crate::unity::meta::{Finger, HumanBone, HumanoidMap, Side, humanoid_bones, map_humanoid};

/// The export's module for additional models (GPL-2.0-or-later, see `scripts/blender/README.md`).
pub const MODULE: crate::tools::Script<'static> = crate::tools::Script {
    name: "avipack_additional.py",
    code: include_str!("../../../../scripts/blender/avipack_additional.py"),
};

/// Warning codes (keys in `locales/en/model.ftl`).
pub const WARN_RENAMED: &str = "warn-additional-renamed";
pub const WARN_BONES_ADDED: &str = "warn-additional-bones-added";
pub const WARN_BONES_OFFSET: &str = "warn-additional-bones-offset";
pub const WARN_NO_ARMATURE: &str = "warn-additional-no-armature";
pub const WARN_BONE_UNKNOWN: &str = "warn-additional-bone-unknown";
pub const WARN_MAIN_NO_ARMATURE: &str = "warn-additional-main-no-armature";
pub const WARN_BONES_HUMANOID: &str = "warn-additional-bones-humanoid";
pub const WARN_BONES_UNMATCHED: &str = "warn-additional-bones-unmatched";

/// Every warning code of this module.
pub const WARNING_CODES: &[&str] = &[
    WARN_RENAMED,
    WARN_BONES_ADDED,
    WARN_BONES_OFFSET,
    WARN_NO_ARMATURE,
    WARN_BONE_UNKNOWN,
    WARN_MAIN_NO_ARMATURE,
    WARN_BONES_HUMANOID,
    WARN_BONES_UNMATCHED,
];

/// Every code starts with this.
pub const WARNING_PREFIX: &str = "warn-additional-";

/// Shared bones further apart than this (metres) get [`WARN_BONES_OFFSET`].
pub const OFFSET_TOLERANCE: f32 = 0.01;

/// At most this many names are listed in one warning.
const LISTED: usize = 6;

/// The file name shown for a model (`Hair.fbx`).
pub fn label(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// The suffix a clashing name gets: the file stem, spaces made `_`.
pub fn suffix(path: &str) -> String {
    let stem = Path::new(path)
        .file_stem()
        .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned());
    stem.split_whitespace().collect::<Vec<_>>().join("_")
}

/// `name` if nothing has it yet, else `name_<suffix>`, then `name_<suffix>_2`, ... The result is taken.
fn unique(name: &str, suffix: &str, taken: &mut HashSet<String>) -> String {
    let mut out = name.to_owned();
    if taken.contains(&out) {
        out = format!("{name}_{suffix}");
        let mut n = 2;
        while taken.contains(&out) {
            out = format!("{name}_{suffix}_{n}");
            n += 1;
        }
    }
    taken.insert(out.clone());
    out
}

/// The bone a parented model is attached to when the user chose none: the humanoid head, else a bone named
/// `head` (any case), else the first root bone.
pub fn default_bone(armature: &Armature) -> Option<String> {
    if let Some(head) = map_humanoid(armature)
        .0
        .and_then(|m| m.get(HumanBone::Head).map(str::to_owned))
    {
        return Some(head);
    }
    let main = armature
        .bones
        .iter()
        .filter(|b| !armature.added_bones.contains_key(&b.name));
    let mut first = None;
    for b in main {
        if b.name.eq_ignore_ascii_case("head") {
            return Some(b.name.clone());
        }
        if first.is_none() && b.parent.is_none() {
            first = Some(b.name.clone());
        }
    }
    first
}

/// A place in the humanoid mapping both armatures are put on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    Bone(HumanBone),
    Metacarpal(Side, Finger),
}

fn slots(map: &HumanoidMap) -> BTreeMap<Slot, &str> {
    map.iter()
        .map(|(h, b)| (Slot::Bone(h), b))
        .chain(
            map.metacarpals()
                .map(|((s, f), b)| (Slot::Metacarpal(s, f), b)),
        )
        .collect()
}

/// How the bones of an armature-linked model match the main armature's (task 044).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoneMatch {
    /// Bones the main armature has with the same name.
    pub by_name: BTreeSet<String>,
    /// Bone in the file -> the main armature's bone, both mapped to the same humanoid bone.
    pub by_humanoid: BTreeMap<String, String>,
    /// Bones of the file that map to a humanoid bone but have no match: the main armature has no bone there, or
    /// its bone there is taken by a bone of the same name. In the file's order.
    pub unmatched_humanoid: Vec<String>,
}

/// Matches the bones of `piece` (an additional model's armature) to `main` (the main model's): first by name,
/// then each bone left over through the humanoid mapping of both armatures ([`humanoid_bones`]: the bones that
/// map even when a rig doesn't map as a whole, so a partial rig counts): a bone of the piece and a bone of the
/// main armature not matched by name that map to the same human bone (or finger metacarpal) are matched
/// (`J_Bip_C_Hips` / `Hips` / `pelvis`). Each main bone is matched at most once. The rest is unmatched (added).
pub fn match_bones(main: &Armature, piece: &Armature) -> BoneMatch {
    let main_names: BTreeSet<&str> = main.bones.iter().map(|b| b.name.as_str()).collect();
    let by_name: BTreeSet<String> = piece
        .bones
        .iter()
        .filter(|b| main_names.contains(b.name.as_str()))
        .map(|b| b.name.clone())
        .collect();
    let main_map = humanoid_bones(main);
    let main_slots = slots(&main_map);
    let piece_map = humanoid_bones(piece);
    let mut by_humanoid = BTreeMap::new();
    let mut slot_of = BTreeMap::new();
    for (slot, bone) in slots(&piece_map) {
        if by_name.contains(bone) {
            continue;
        }
        slot_of.insert(bone, slot);
        match main_slots.get(&slot) {
            Some(target) if !by_name.contains(*target) => {
                by_humanoid.insert(bone.to_owned(), (*target).to_owned());
            }
            _ => {}
        }
    }
    let unmatched_humanoid = piece
        .bones
        .iter()
        .filter(|b| slot_of.contains_key(b.name.as_str()) && !by_humanoid.contains_key(&b.name))
        .map(|b| b.name.clone())
        .collect();
    BoneMatch {
        by_name,
        by_humanoid,
        unmatched_humanoid,
    }
}

fn warning(
    severity: Severity,
    code: &str,
    subject: Option<Subject>,
    args: &[(&str, String)],
) -> Warning {
    Warning {
        severity,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
        subject,
    }
}

fn listed(names: &[String]) -> String {
    let mut out = names
        .iter()
        .take(LISTED)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > LISTED {
        out.push_str(", …");
    }
    out
}

/// Merges `additional` into `main`: fills each model's name mapping (and [`AdditionalModel::attached_to`]) and
/// returns the merged model with the merge's warnings. The main model's names and order come first and never
/// change; each additional model's meshes, materials and added bones follow in input order.
pub fn merge(main: &ModelData, additional: &mut [AdditionalModel]) -> (ModelData, Vec<Warning>) {
    let mut merged = main.clone();
    let mut warnings = Vec::new();
    // Blender object names are shared by meshes and armatures.
    let mut mesh_names: HashSet<String> = main.meshes.iter().map(|m| m.name.clone()).collect();
    if let Some(a) = &main.armature {
        mesh_names.insert(a.name.clone());
    }
    let mut material_names: HashSet<String> =
        main.materials.iter().map(|m| m.name.clone()).collect();
    let main_bones: BTreeSet<String> = main
        .armature
        .iter()
        .flat_map(|a| a.bones.iter().map(|b| b.name.clone()))
        .collect();
    let mut bone_names: HashSet<String> = main_bones.iter().cloned().collect();
    let first_root = main
        .armature
        .as_ref()
        .and_then(|a| a.bones.iter().find(|b| b.parent.is_none()))
        .map(|b| b.name.clone());
    let automatic = main.armature.as_ref().and_then(default_bone);

    for model in additional.iter_mut() {
        let name = label(&model.path);
        let sfx = suffix(&model.path);
        model.meshes.clear();
        model.materials.clear();
        model.bones.clear();
        model.added_bones.clear();
        model.humanoid_bones.clear();
        model.attached_to = None;
        let renamed = |kind: &str, from: &str, to: &str, subject: Subject| {
            warning(
                Severity::Info,
                WARN_RENAMED,
                Some(subject),
                &[
                    ("model", name.clone()),
                    ("kind", kind.to_owned()),
                    ("from", from.to_owned()),
                    ("to", to.to_owned()),
                ],
            )
        };

        // where it goes
        let own = model.data.armature.clone();
        let mut mode = model.mode;
        if merged.armature.is_none() {
            warnings.push(warning(
                Severity::Warning,
                WARN_MAIN_NO_ARMATURE,
                None,
                &[("model", name.clone())],
            ));
        } else {
            if mode == AttachMode::ArmatureLinked && own.is_none() {
                mode = AttachMode::Parented;
                warnings.push(warning(
                    Severity::Info,
                    WARN_NO_ARMATURE,
                    None,
                    &[
                        ("model", name.clone()),
                        ("bone", automatic.clone().unwrap_or_default()),
                    ],
                ));
            }
            if mode == AttachMode::Parented {
                let chosen = model.bone.clone().filter(|b| !b.is_empty());
                model.attached_to = match chosen {
                    Some(b) if main_bones.contains(&b) => Some(b),
                    Some(b) => {
                        warnings.push(warning(
                            Severity::Warning,
                            WARN_BONE_UNKNOWN,
                            Some(Subject::Bone { name: b.clone() }),
                            &[
                                ("model", name.clone()),
                                ("bone", b),
                                ("used", automatic.clone().unwrap_or_default()),
                            ],
                        ));
                        automatic.clone()
                    }
                    None => automatic.clone(),
                };
            }
        }

        // bones
        if let (Some(arm), Some(target)) = (&own, merged.armature.as_mut()) {
            let matched = match (mode, &main.armature) {
                (AttachMode::ArmatureLinked, Some(main_arm)) => match_bones(main_arm, arm),
                _ => BoneMatch::default(),
            };
            let mut offset = Vec::new();
            let mut added = Vec::new();
            for bone in &arm.bones {
                let shared = if matched.by_name.contains(&bone.name) {
                    Some(bone.name.clone())
                } else {
                    matched.by_humanoid.get(&bone.name).cloned()
                };
                // where the bone is once the user's offset moved the model (task 050)
                let head = [0, 1, 2].map(|i| bone.head[i] + model.offset[i]);
                if let Some(shared) = shared {
                    if let Some(m) = target.bones.iter().find(|b| b.name == shared) {
                        let d: f32 = (0..3)
                            .map(|i| (m.head[i] - head[i]).powi(2))
                            .sum::<f32>()
                            .sqrt();
                        if d > OFFSET_TOLERANCE {
                            offset.push(shared.clone());
                        }
                    }
                    if shared != bone.name {
                        model
                            .humanoid_bones
                            .insert(bone.name.clone(), shared.clone());
                    }
                    model.bones.insert(bone.name.clone(), shared);
                    continue;
                }
                let new = unique(&bone.name, &sfx, &mut bone_names);
                if new != bone.name {
                    warnings.push(renamed(
                        "bone",
                        &bone.name,
                        &new,
                        Subject::Bone { name: new.clone() },
                    ));
                }
                let parent = match &bone.parent {
                    Some(p) => model.bones.get(p).cloned(),
                    None => match mode {
                        AttachMode::ArmatureLinked => first_root.clone(),
                        AttachMode::Parented => model.attached_to.clone(),
                    },
                };
                target.bones.push(Bone {
                    name: new.clone(),
                    parent,
                    head,
                });
                target.added_bones.insert(new.clone(), model.path.clone());
                model.bones.insert(bone.name.clone(), new.clone());
                model.added_bones.push(bone.name.clone());
                added.push(new);
            }
            if !model.humanoid_bones.is_empty() {
                let pairs: Vec<String> = model
                    .humanoid_bones
                    .iter()
                    .map(|(a, b)| format!("{a} → {b}"))
                    .collect();
                warnings.push(warning(
                    Severity::Info,
                    WARN_BONES_HUMANOID,
                    None,
                    &[
                        ("model", name.clone()),
                        ("count", pairs.len().to_string()),
                        ("bones", listed(&pairs)),
                    ],
                ));
            }
            if !matched.unmatched_humanoid.is_empty() {
                warnings.push(warning(
                    Severity::Warning,
                    WARN_BONES_UNMATCHED,
                    None,
                    &[
                        ("model", name.clone()),
                        ("count", matched.unmatched_humanoid.len().to_string()),
                        ("bones", listed(&matched.unmatched_humanoid)),
                    ],
                ));
            }
            if !added.is_empty() {
                warnings.push(warning(
                    Severity::Info,
                    WARN_BONES_ADDED,
                    None,
                    &[
                        ("model", name.clone()),
                        ("count", added.len().to_string()),
                        ("bones", listed(&added)),
                    ],
                ));
            }
            if !offset.is_empty() {
                warnings.push(warning(
                    Severity::Warning,
                    WARN_BONES_OFFSET,
                    None,
                    &[
                        ("model", name.clone()),
                        ("count", offset.len().to_string()),
                        ("bones", listed(&offset)),
                    ],
                ));
            }
        }

        // materials
        for mat in &model.data.materials {
            let new = unique(&mat.name, &sfx, &mut material_names);
            if new != mat.name {
                warnings.push(renamed(
                    "material",
                    &mat.name,
                    &new,
                    Subject::Material { name: new.clone() },
                ));
            }
            let mut m = mat.clone();
            m.name = new.clone();
            merged.materials.push(m);
            model.materials.insert(mat.name.clone(), new);
        }

        // meshes
        let parent = merged.armature.as_ref().map(|a| a.name.clone());
        for mesh in &model.data.meshes {
            let new = unique(&mesh.name, &sfx, &mut mesh_names);
            if new != mesh.name {
                warnings.push(renamed(
                    "mesh",
                    &mesh.name,
                    &new,
                    Subject::Mesh { name: new.clone() },
                ));
            }
            let slots = mesh
                .material_slots
                .iter()
                .map(|s| {
                    s.as_ref()
                        .map(|m| model.materials.get(m).cloned().unwrap_or_else(|| m.clone()))
                })
                .collect();
            merged.meshes.push(Mesh {
                name: new.clone(),
                parent: parent.clone(),
                material_slots: slots,
                ..mesh.clone()
            });
            model.meshes.insert(mesh.name.clone(), new);
        }
    }
    (merged, warnings)
}

/// The additional model a merged mesh comes from, with its name in that file; none for a mesh of the main model.
pub fn source_of<'a>(
    additional: &'a [AdditionalModel],
    mesh: &str,
) -> Option<(&'a AdditionalModel, &'a str)> {
    additional.iter().find_map(|m| {
        m.meshes
            .iter()
            .find(|(_, merged)| merged.as_str() == mesh)
            .map(|(file, _)| (m, file.as_str()))
    })
}

/// Per additional model: the mesh names in the file -> merged names, for the meshes the export keeps.
pub fn export_meshes<'a>(
    model: &'a AdditionalModel,
    exported: &[&str],
) -> BTreeMap<&'a str, &'a str> {
    model
        .meshes
        .iter()
        .filter(|(_, merged)| exported.contains(&merged.as_str()))
        .map(|(file, merged)| (file.as_str(), merged.as_str()))
        .collect()
}

#[cfg(test)]
mod tests;
