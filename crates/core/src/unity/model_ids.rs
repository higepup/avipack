//! The objects inside the avatar FBX as Unity imports it, and their file ids (doc/unity_formats.md, file ids).
//!
//! The model `.meta` uses `fileIdsGeneration: 1`, where every object's id is
//! [`model_file_id`]`(class, name, n)`, and lists every object but the root in its `internalIDToNameTable` with
//! exactly that id ([`FbxObjects::name_table`]). The prefabs (task 019) reference the FBX's objects by these ids.
//!
//! `n` counts objects of the same class and name, in an order that was not checked, so the names must be unique
//! per class. Bones of one armature and Blender objects are unique among themselves, but a mesh object can share
//! a bone's name (a `Hair` mesh and a `Hair` bone) and the armature object can share one too. [`unity_names`]
//! renames those objects for the FBX only (the export renames them while it writes the Unity FBX); everything
//! else keeps addressing them by their Blender name.
//!
//! What Unity makes of the FBX (task 036, the reference model): the root GameObject (named after the file) with a
//! Transform and the Animator, the armature object and every bone as GameObject + Transform, every mesh object as
//! GameObject + Transform + renderer, and one Mesh per mesh object (the export names each mesh's data after its
//! object). A mesh skinned to the armature or with shape keys gets a SkinnedMeshRenderer; any other mesh a
//! MeshFilter and a MeshRenderer.

use std::collections::{BTreeMap, BTreeSet};

use crate::config::AvatarConfig;
use crate::derived::ModelData;
use crate::model::decimate;
use crate::model::export::Contents;
use crate::unity::fileid::{MODEL_ROOT_NAME, model_file_id};

/// Unity class ids of the objects inside a model.
pub mod class {
    pub const GAME_OBJECT: i32 = 1;
    pub const TRANSFORM: i32 = 4;
    pub const MESH_RENDERER: i32 = 23;
    pub const MESH_FILTER: i32 = 33;
    pub const MESH: i32 = 43;
    pub const ANIMATOR: i32 = 95;
    pub const SKINNED_MESH_RENDERER: i32 = 137;

    /// Unity's class name, as [`super::model_file_id`] hashes it.
    pub fn name(id: i32) -> &'static str {
        match id {
            GAME_OBJECT => "GameObject",
            TRANSFORM => "Transform",
            MESH_RENDERER => "MeshRenderer",
            MESH_FILTER => "MeshFilter",
            MESH => "Mesh",
            ANIMATOR => "Animator",
            SKINNED_MESH_RENDERER => "SkinnedMeshRenderer",
            _ => "Object",
        }
    }
}

/// Suffix a renamed mesh object gets in the FBX (`Hair` -> `Hair_mesh`, then `Hair_mesh2`, ...).
pub const RENAME_SUFFIX: &str = "_mesh";

/// The FBX names of the exported objects whose Blender name is not unique per Unity class: Blender name -> name
/// in the FBX. A mesh (or clone) named like a bone or the armature is renamed (`<name>_mesh`); so is the armature
/// object when a bone has its name (`<name>_armature`). Bones are never renamed (the humanoid mapping and the
/// PhysBones address them). Empty when every name is unique, which is the usual case.
pub fn unity_names(model: &ModelData, config: &AvatarConfig) -> BTreeMap<String, String> {
    let meshes: Vec<String> = decimate::plan(model, config)
        .0
        .exported(model, config)
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    let armature = model.armature.as_ref();
    let bones: Vec<&str> = armature
        .map(|a| a.bones.iter().map(|b| b.name.as_str()).collect())
        .unwrap_or_default();
    names_for(armature.map(|a| a.name.as_str()), &bones, &meshes)
}

fn names_for(
    armature: Option<&str>,
    bones: &[&str],
    meshes: &[String],
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    // every name in use by an object that keeps it
    let mut taken: BTreeSet<String> = bones.iter().map(|b| (*b).to_owned()).collect();
    let originals: BTreeSet<&str> = meshes.iter().map(String::as_str).chain(armature).collect();
    let pick = |name: &str, suffix: &str, taken: &BTreeSet<String>| -> String {
        let mut n = 1;
        loop {
            let candidate = if n == 1 {
                format!("{name}{suffix}")
            } else {
                format!("{name}{suffix}{n}")
            };
            if !taken.contains(&candidate) && !originals.contains(candidate.as_str()) {
                return candidate;
            }
            n += 1;
        }
    };
    if let Some(a) = armature {
        let name = if taken.contains(a) {
            let new = pick(a, "_armature", &taken);
            out.insert(a.to_owned(), new.clone());
            new
        } else {
            a.to_owned()
        };
        taken.insert(name);
    }
    for m in meshes {
        let name = if taken.contains(m) {
            let new = pick(m, RENAME_SUFFIX, &taken);
            out.insert(m.clone(), new.clone());
            new
        } else {
            m.clone()
        };
        taken.insert(name);
    }
    out
}

/// One object inside the FBX.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FbxObject {
    /// Unity class id ([`class`]).
    pub class: i32,
    /// The object's name in the FBX.
    pub name: String,
    pub file_id: i64,
}

/// A mesh object's renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Renderer {
    /// [`class::SKINNED_MESH_RENDERER`] or [`class::MESH_RENDERER`].
    pub class: i32,
    pub file_id: i64,
}

/// The objects of the avatar FBX by their Blender names, with their generation 1 file ids.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FbxObjects {
    armature: Option<(String, [i64; 2])>,
    bones: BTreeMap<String, [i64; 2]>,
    meshes: BTreeMap<String, MeshIds>,
    /// The name table in FBX node order: armature, bones, meshes (each object's GameObject, Transform and
    /// components), then the Mesh assets.
    table: Vec<FbxObject>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MeshIds {
    fbx_name: String,
    game_object: i64,
    transform: i64,
    renderer: Renderer,
}

impl FbxObjects {
    /// The objects of the exported scene (`export::Outcome::exported`, Blender names) with the FBX names of
    /// [`unity_names`].
    pub fn new(exported: &Contents, names: &BTreeMap<String, String>) -> Self {
        let fbx = |n: &str| names.get(n).cloned().unwrap_or_else(|| n.to_owned());
        let mut out = Self::default();
        let push = |table: &mut Vec<FbxObject>, class: i32, name: &str| -> i64 {
            let file_id = model_file_id(class::name(class), name, 0);
            table.push(FbxObject {
                class,
                name: name.to_owned(),
                file_id,
            });
            file_id
        };
        if let Some(a) = &exported.armature {
            let name = fbx(&a.name);
            let ids = [
                push(&mut out.table, class::GAME_OBJECT, &name),
                push(&mut out.table, class::TRANSFORM, &name),
            ];
            out.armature = Some((name, ids));
            for b in &a.bones {
                let ids = [
                    push(&mut out.table, class::GAME_OBJECT, &b.name),
                    push(&mut out.table, class::TRANSFORM, &b.name),
                ];
                out.bones.insert(b.name.clone(), ids);
            }
        }
        for m in &exported.meshes {
            let name = fbx(&m.name);
            let game_object = push(&mut out.table, class::GAME_OBJECT, &name);
            let transform = push(&mut out.table, class::TRANSFORM, &name);
            let renderer = if m.skinned || !m.shape_keys.is_empty() {
                Renderer {
                    class: class::SKINNED_MESH_RENDERER,
                    file_id: push(&mut out.table, class::SKINNED_MESH_RENDERER, &name),
                }
            } else {
                push(&mut out.table, class::MESH_FILTER, &name);
                Renderer {
                    class: class::MESH_RENDERER,
                    file_id: push(&mut out.table, class::MESH_RENDERER, &name),
                }
            };
            out.meshes.insert(
                m.name.clone(),
                MeshIds {
                    fbx_name: name,
                    game_object,
                    transform,
                    renderer,
                },
            );
        }
        for m in &exported.meshes {
            push(&mut out.table, class::MESH, &fbx(&m.name));
        }
        out
    }

    /// The root GameObject (named after the file; [`MODEL_ROOT_NAME`] in the id).
    pub fn root_game_object() -> i64 {
        model_file_id("GameObject", MODEL_ROOT_NAME, 0)
    }

    /// The root's Transform.
    pub fn root_transform() -> i64 {
        model_file_id("Transform", MODEL_ROOT_NAME, 0)
    }

    /// The armature object's GameObject and Transform.
    pub fn armature(&self) -> Option<[i64; 2]> {
        self.armature.as_ref().map(|(_, ids)| *ids)
    }

    /// The armature object's name in the FBX (the humanoid skeleton lists it).
    pub fn armature_name(&self) -> Option<&str> {
        self.armature.as_ref().map(|(n, _)| n.as_str())
    }

    /// A bone's GameObject and Transform.
    pub fn bone(&self, name: &str) -> Option<[i64; 2]> {
        self.bones.get(name).copied()
    }

    /// A mesh object's GameObject and Transform, by its Blender name.
    pub fn mesh(&self, name: &str) -> Option<[i64; 2]> {
        self.meshes.get(name).map(|m| [m.game_object, m.transform])
    }

    /// A mesh object's renderer, by its Blender name.
    pub fn renderer(&self, name: &str) -> Option<Renderer> {
        self.meshes.get(name).map(|m| m.renderer)
    }

    /// A mesh object's name in the FBX (and in Unity's hierarchy).
    pub fn mesh_name(&self, name: &str) -> Option<&str> {
        self.meshes.get(name).map(|m| m.fbx_name.as_str())
    }

    /// The `internalIDToNameTable` entries: every object but the root, each with its generation 1 id.
    pub fn name_table(&self) -> &[FbxObject] {
        &self.table
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_owned()).collect()
    }

    #[test]
    fn unique_names_are_kept() {
        assert!(names_for(Some("Armature"), &["Hips", "Hair"], &s(&["Body", "Hat"])).is_empty());
    }

    #[test]
    fn a_mesh_named_like_a_bone_is_renamed() {
        let n = names_for(
            Some("Armature"),
            &["Hips", "Hair", "Hair_mesh"],
            &s(&["Body", "Hair", "Tail"]),
        );
        assert_eq!(n, BTreeMap::from([("Hair".into(), "Hair_mesh2".into())]));
    }

    #[test]
    fn a_renamed_mesh_never_takes_another_mesh_name() {
        let n = names_for(None, &["Hair"], &s(&["Hair", "Hair_mesh"]));
        assert_eq!(n, BTreeMap::from([("Hair".into(), "Hair_mesh2".into())]));
    }

    #[test]
    fn the_armature_named_like_a_bone_is_renamed() {
        let n = names_for(Some("Hips"), &["Hips"], &s(&["Hips_armature"]));
        assert_eq!(
            n,
            BTreeMap::from([("Hips".into(), "Hips_armature2".into())])
        );
        let n = names_for(Some("Body"), &["Hips"], &s(&["Body"]));
        assert_eq!(n, BTreeMap::from([("Body".into(), "Body_mesh".into())]));
    }
}
