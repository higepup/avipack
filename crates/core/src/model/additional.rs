//! Additional models (task 043, doc/generation/additional_models.md, additional models): more model files merged into the main one,
//! so their meshes are ordinary meshes everywhere (config, rules, writers).
//!
//! Each additional model is read by Blender like the main model (`derive.py`, its own names). [`merge`] then
//! builds the merged [`ModelData`] the rest of the app sees, pure Rust:
//! - **armature-linked** (clothing): its meshes are bound to the main armature, one skeleton ([`match_bones`],
//!   parents first, tasks 044 and 055): a bone the main armature has by name (below the bone its parent matched) is
//!   that bone; else one mapping to the same humanoid bone (`warn-additional-bones-humanoid`, info; a humanoid bone
//!   without a counterpart gets `warn-additional-bones-unmatched`); else a child of the matched parent in the same
//!   place (`warn-additional-bones-placed`, info). Any other bone is added to the main armature under the bone its
//!   parent became, so it follows it, a root bone under the main armature's first root bone
//!   (`warn-additional-bones-added`, info). Shared bones whose heads are more than 1 cm apart get
//!   `warn-additional-bones-offset` (the piece was modelled on another body). Without an armature of its own it
//!   is attached like a parented model to the automatic bone (`warn-additional-no-armature`, info)
//! - **parented** (hair): attached to one bone of the main armature, the user's choice or automatically the
//!   humanoid head (else a bone named `head`, else the first root bone). It keeps its place: nothing is moved.
//!   Its own armature's bones, if any, are added below that bone (so they can be PhysBone chains), except a root
//!   named like that bone or mapping to the same humanoid bone, which is that bone (task 055); meshes it does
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
    AdditionalModel, Armature, AttachMode, Bone, GlbMesh, GlbShape, Mesh, ModelData, Severity,
    Subject, Warning,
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
pub const WARN_BONES_PLACED: &str = "warn-additional-bones-placed";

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
    WARN_BONES_PLACED,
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

/// How the bones of an armature-linked model match the main armature's (tasks 044, 055).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoneMatch {
    /// Bones the main armature has with the same name (below the bone their parent matched).
    pub by_name: BTreeSet<String>,
    /// Bone in the file -> the main armature's bone, both mapped to the same humanoid bone.
    pub by_humanoid: BTreeMap<String, String>,
    /// Bone in the file -> the main armature's bone in its place: a child of the bone the file bone's parent
    /// matched, with its head within [`OFFSET_TOLERANCE`] (task 055: `Hip_R` / `Hip.R<NoIK>`, or a toe named for
    /// the other side).
    pub by_place: BTreeMap<String, String>,
    /// Bones of the file that map to a humanoid bone but have no match: the main armature has no bone there, or
    /// its bone there is taken. In the file's order.
    pub unmatched_humanoid: Vec<String>,
}

impl BoneMatch {
    /// The main bone a bone of the file was matched to, if any.
    pub fn target<'a>(&'a self, bone: &'a str) -> Option<&'a str> {
        if self.by_name.contains(bone) {
            return Some(bone);
        }
        self.by_humanoid
            .get(bone)
            .or_else(|| self.by_place.get(bone))
            .map(String::as_str)
    }
}

/// The bones of an armature, parents first (a bone whose parent is missing counts as a root); the file's order
/// otherwise.
fn parents_first(arm: &Armature) -> Vec<&Bone> {
    let names: HashSet<&str> = arm.bones.iter().map(|b| b.name.as_str()).collect();
    let mut done: HashSet<&str> = HashSet::new();
    let mut out = Vec::with_capacity(arm.bones.len());
    while out.len() < arm.bones.len() {
        let before = out.len();
        for b in &arm.bones {
            if done.contains(b.name.as_str()) {
                continue;
            }
            let ready = b
                .parent
                .as_deref()
                .is_none_or(|p| !names.contains(p) || done.contains(p));
            if ready {
                done.insert(&b.name);
                out.push(b);
            }
        }
        if out.len() == before {
            // a parent cycle in hand-edited data: the rest in file order
            out.extend(arm.bones.iter().filter(|b| !done.contains(b.name.as_str())));
            break;
        }
    }
    out
}

/// Matches the bones of `piece` (an additional model's armature, heads already moved by the user's offset) to
/// `main` (the main model's), parents first, each main bone at most once:
/// 1. **name**: the main armature has a bone of the same name, and it lies below the main bone the bone's parent
///    was matched to (a root bone, or one below an unmatched bone, takes the name anywhere). A `Toe_C.L` under the
///    piece's right foot is not the main left toe
/// 2. **humanoid**: both armatures are mapped to the common humanoid bone set ([`humanoid_bones`]: the bones that
///    map even when a rig doesn't map as a whole, so a partial rig counts; a leg the names don't give whole is
///    taken from the rig's shape) and a bone is matched to the main bone of the same human bone (or finger
///    metacarpal): `J_Bip_C_Hips` / `Hips` / `pelvis`, `Right_leg` > `Left_knee` > `Left_Foot` / `UpperLeg.R` >
///    `LowerLeg.R` > `Foot.R`. A main bone some bone of the piece has by name is left to that bone
/// 3. **place**: a child of the main bone the bone's parent matched, with its head within [`OFFSET_TOLERANCE`]
///
/// The rest is unmatched: added to the main armature below the bone its parent became, so it follows it.
pub fn match_bones(main: &Armature, piece: &Armature) -> BoneMatch {
    let main_bones: BTreeMap<&str, &Bone> =
        main.bones.iter().map(|b| (b.name.as_str(), b)).collect();
    let main_names: BTreeSet<&str> = main_bones.keys().copied().collect();
    let piece_names: BTreeSet<&str> = piece.bones.iter().map(|b| b.name.as_str()).collect();
    // `anc` is a strict ancestor of `bone` in the main armature
    let below = |anc: &str, bone: &str| {
        let mut b = bone;
        for _ in 0..main.bones.len() {
            match main_bones.get(b).and_then(|x| x.parent.as_deref()) {
                Some(p) if p == anc => return true,
                Some(p) => b = p,
                None => return false,
            }
        }
        false
    };
    let (main_map, piece_map) = (humanoid_bones(main), humanoid_bones(piece));
    let main_slots = slots(&main_map);
    let piece_slot: BTreeMap<&str, Slot> =
        slots(&piece_map).into_iter().map(|(s, b)| (b, s)).collect();

    let mut m = BoneMatch::default();
    let mut matched: BTreeMap<&str, String> = BTreeMap::new();
    let mut taken: HashSet<String> = HashSet::new();
    for bone in parents_first(piece) {
        // the main bone the parent became: None for a root, Some(None) below an unmatched bone
        let parent = bone
            .parent
            .as_deref()
            .filter(|p| piece_names.contains(p))
            .map(|p| matched.get(p).map(String::as_str));
        let fits = |target: &str| match parent {
            Some(Some(p)) => below(p, target),
            _ => true,
        };
        let name = bone.name.as_str();
        let target = if main_names.contains(name) && !taken.contains(name) && fits(name) {
            m.by_name.insert(name.to_owned());
            Some(name.to_owned())
        } else if let Some(t) = piece_slot
            .get(name)
            .and_then(|s| main_slots.get(s))
            .filter(|t| !taken.contains(**t) && fits(t))
            .filter(|t| **t == name || !piece_names.contains(**t))
        {
            m.by_humanoid.insert(name.to_owned(), (*t).to_owned());
            Some((*t).to_owned())
        } else if let Some(Some(p)) = parent {
            let near = main
                .bones
                .iter()
                .filter(|b| b.parent.as_deref() == Some(p) && !taken.contains(&b.name))
                .map(|b| (distance(b.head, bone.head), b))
                .filter(|(d, _)| *d <= OFFSET_TOLERANCE)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, b)| b.name.clone());
            if let Some(t) = &near {
                m.by_place.insert(name.to_owned(), t.clone());
            }
            near
        } else {
            None
        };
        match target {
            Some(t) => {
                taken.insert(t.clone());
                matched.insert(name, t);
            }
            None if piece_slot.contains_key(name) => m.unmatched_humanoid.push(name.to_owned()),
            None => {}
        }
    }
    // in the file's order
    let order: BTreeMap<&str, usize> = piece
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| (b.name.as_str(), i))
        .collect();
    m.unmatched_humanoid.sort_by_key(|b| order[b.as_str()]);
    m
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// The bone a parented model's own root bone becomes (task 055): the bone it is attached to, when the root is
/// named like it or maps to the same humanoid bone (a tail rigged from its own `Hips`, attached to the hips), so
/// the piece adds no second hips. Only the first such root.
fn parented_root(main: &Armature, piece: &Armature, attached: &str) -> Option<String> {
    let main_map = humanoid_bones(main);
    let main_slot = slots(&main_map)
        .into_iter()
        .find(|(_, b)| *b == attached)
        .map(|(s, _)| s);
    let piece_map = humanoid_bones(piece);
    let piece_slots = slots(&piece_map);
    piece
        .bones
        .iter()
        .filter(|b| b.parent.is_none())
        .find(|b| {
            b.name == attached
                || main_slot.is_some_and(|s| piece_slots.get(&s) == Some(&b.name.as_str()))
        })
        .map(|b| b.name.clone())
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
        model.placed_bones.clear();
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
            // where the bones are once the user's offset moved the model (task 050)
            let moved = Armature {
                bones: arm
                    .bones
                    .iter()
                    .map(|b| Bone {
                        head: [0, 1, 2].map(|i| b.head[i] + model.offset[i]),
                        ..b.clone()
                    })
                    .collect(),
                ..arm.clone()
            };
            let mut matched = BoneMatch::default();
            let mut root = None;
            if let Some(main_arm) = &main.armature {
                match mode {
                    AttachMode::ArmatureLinked => matched = match_bones(main_arm, &moved),
                    AttachMode::Parented => {
                        root = model
                            .attached_to
                            .as_deref()
                            .and_then(|a| parented_root(main_arm, arm, a));
                    }
                }
            }
            let mut offset = Vec::new();
            let mut added = Vec::new();
            for (bone, moved) in arm.bones.iter().zip(&moved.bones) {
                let head = moved.head;
                if root.as_deref() == Some(bone.name.as_str()) {
                    // a parented piece's own root named like the bone it is attached to is that bone
                    let a = model.attached_to.clone().unwrap_or_default();
                    model.bones.insert(bone.name.clone(), a);
                    continue;
                }
                if let Some(shared) = matched.target(&bone.name).map(str::to_owned) {
                    if let Some(m) = target.bones.iter().find(|b| b.name == shared)
                        && distance(m.head, head) > OFFSET_TOLERANCE
                    {
                        offset.push(shared.clone());
                    }
                    if matched.by_humanoid.contains_key(&bone.name) && shared != bone.name {
                        model
                            .humanoid_bones
                            .insert(bone.name.clone(), shared.clone());
                    }
                    if matched.by_place.contains_key(&bone.name) && shared != bone.name {
                        model.placed_bones.insert(bone.name.clone(), shared.clone());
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
                    axes: bone.axes,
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
            if !model.placed_bones.is_empty() {
                let pairs: Vec<String> = model
                    .placed_bones
                    .iter()
                    .map(|(a, b)| format!("{a} → {b}"))
                    .collect();
                warnings.push(warning(
                    Severity::Info,
                    WARN_BONES_PLACED,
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
    merged.glb = merged_glb(main, &merged, additional);
    (merged, warnings)
}

/// The merged model's [`GlbShape`] (task 134), as the export binds the additional models: their meshes take the
/// merged names, an added bone keeps the piece's rest rotation, and a mesh is skinned when its own armature
/// deforms it or a bone holds it (full weight), else when the piece is attached to a bone (full weight); with full
/// weight no vertex is left without one. Without the main armature nothing is skinned. None when a model was read
/// before task 134.
fn merged_glb(
    main: &ModelData,
    merged: &ModelData,
    additional: &[AdditionalModel],
) -> Option<GlbShape> {
    let mut glb = main.glb.clone()?;
    let rigged = merged.armature.is_some();
    for model in additional {
        let own = model.data.glb.as_ref()?;
        for (bone, new) in &model.bones {
            if model.added_bones.contains(bone)
                && let Some(rest) = own.rest.get(bone)
            {
                glb.rest.insert(new.clone(), *rest);
            }
        }
        for (mesh, new) in &model.meshes {
            let Some(g) = own.meshes.get(mesh) else {
                continue;
            };
            let full_weight = !g.skinned && model.attached_to.is_some();
            glb.meshes.insert(
                new.clone(),
                GlbMesh {
                    skinned: rigged && (g.skinned || full_weight),
                    unweighted: rigged && g.unweighted && !full_weight,
                    ..g.clone()
                },
            );
        }
    }
    Some(glb)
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

pub mod changes;

#[cfg(test)]
mod tests;
