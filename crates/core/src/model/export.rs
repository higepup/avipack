//! Writing the output model files through headless Blender (doc/generation.md "blender -> model file").
//!
//! [`export`] runs `scripts/blender/export.py` on the model input with the meshes derive picked
//! ([`ModelData::meshes`]) minus the config's excluded meshes. The script applies the modifiers (shape keys kept),
//! normalises the scene (transforms baked, metres, armature at the origin) and writes:
//! - the Unity FBX (Y up, -Z forward, scale applied so Unity imports at scale 1)
//! - the Resonite GLB: the same prepared meshes, the mesh data the `.resonitepackage` is built from (task 022)
//!
//! Before writing, the meshes are decimated and the clones made ([`super::decimate`]); the clones are exported as
//! separate meshes and checked against their source mesh's derived data.
//!
//! Each file is re-imported on an empty scene and [`check`] compares what came back with the derived data:
//! meshes, shape keys (names and order), UV layers, material slots and bones, plus the geometry against the
//! prepared scene (bounds, triangles) and identity transforms. Any difference is an error warning (`warn-export-*`).
//!
//! Nothing is saved in Blender and nothing is written next to the input: the files go to the folder the caller
//! gives (the project's cache, see [`export_dir`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::decimate::{self, DECIMATE_MODULE, MeshDecimation};
use super::uv_discard::{self, MeshStats, TileCount};
use super::{ModelError, SCENE_MODULE, kind_name, kind_of};
use crate::config::{AvatarConfig, Platform};
use crate::derived::{AdditionalModel, Bone, ModelData, ModelKind, Severity, Subject, Warning};
use crate::tools::blender::Blender;
use crate::tools::{RunOptions, Script};

/// The export script (GPL-2.0-or-later, see `scripts/blender/README.md`).
pub const EXPORT_SCRIPT: Script<'static> = Script {
    name: "export.py",
    code: include_str!("../../../../scripts/blender/export.py"),
};

/// Every export warning code starts with this.
pub const WARNING_PREFIX: &str = "warn-export-";

/// The script's warnings.
pub const WARN_MESH_NOT_FOUND: &str = "warn-export-mesh-not-found";
pub const WARN_MODIFIER_TOPOLOGY: &str = "warn-export-modifier-topology";
pub const WARN_MODIFIER_DISABLED: &str = "warn-export-modifier-disabled";
pub const WARN_BONE_PARENT: &str = "warn-export-bone-parent";
/// A baked shape key of a mesh with absolute (not relative) shape keys stays a key (task 086).
pub const WARN_BAKE_ABSOLUTE: &str = "warn-export-bake-absolute";
pub const WARN_TURNED_AROUND: &str = "warn-export-turned-around";
/// The re-import check's warnings ([`check`]).
pub const WARN_MESHES: &str = "warn-export-meshes";
pub const WARN_SHAPE_KEYS: &str = "warn-export-shape-keys";
pub const WARN_UV_LAYERS: &str = "warn-export-uv-layers";
pub const WARN_MATERIALS: &str = "warn-export-materials";
pub const WARN_BONES: &str = "warn-export-bones";

/// The bone Blender's glTF exporter adds for vertices without weights.
const GLTF_NEUTRAL_BONE: &str = "neutral_bone";
pub const WARN_GEOMETRY: &str = "warn-export-geometry";
pub const WARN_TRANSFORMS: &str = "warn-export-transforms";
pub const WARN_UV_DISCARD: &str = "warn-export-uv-discard";

/// Every warning code the export produces (keys in `locales/en/model.ftl`).
pub const WARNING_CODES: &[&str] = &[
    WARN_MESH_NOT_FOUND,
    WARN_MODIFIER_TOPOLOGY,
    WARN_MODIFIER_DISABLED,
    WARN_BONE_PARENT,
    WARN_BAKE_ABSOLUTE,
    WARN_TURNED_AROUND,
    WARN_MESHES,
    WARN_SHAPE_KEYS,
    WARN_UV_LAYERS,
    WARN_MATERIALS,
    WARN_BONES,
    WARN_GEOMETRY,
    WARN_TRANSFORMS,
    decimate::WARN_DECIMATION_RATIO,
    decimate::WARN_DECIMATION_MESH,
    decimate::WARN_CLONE_SOURCE,
    decimate::WARN_CLONE_NAME,
    WARN_UV_DISCARD,
];

/// Bounds may differ by this much (metres) after a round trip (FBX stores floats in cm-scaled doubles, glTF in
/// floats).
const BOUNDS_TOLERANCE: f32 = 1e-3;

/// Where the export files go inside a project's cache folder.
pub fn export_dir(cache_dir: &Path) -> PathBuf {
    cache_dir.join("export")
}

/// Which file a target gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Target {
    /// The FBX for the `.unitypackage`.
    Unity,
    /// The GLB the `.resonitepackage` meshes are built from.
    Resonite,
}

impl Target {
    pub fn extension(self) -> &'static str {
        match self {
            Target::Unity => "fbx",
            Target::Resonite => "glb",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Target::Unity => "unity",
            Target::Resonite => "resonite",
        }
    }

    /// The file `platform` is built from.
    pub fn of(platform: Platform) -> Self {
        match platform {
            Platform::Unity => Target::Unity,
            Platform::Resonite => Target::Resonite,
        }
    }

    /// The files the project's targets need (a target that is off gets none, doc/config/targets_variants.md, targets).
    pub fn for_config(config: &AvatarConfig) -> Vec<Self> {
        config.targets.platforms().map(Self::of).collect()
    }
}

/// What to export.
#[derive(Debug, Clone)]
pub struct Request<'a> {
    /// The model input.
    pub model: &'a Path,
    /// What derive read from it (its picked armature and meshes are exported).
    pub derived: &'a ModelData,
    /// The user's config (excluded meshes, decimation, clones).
    pub config: &'a AvatarConfig,
    /// The folder the files are written to ([`export_dir`] of the project cache).
    pub out_dir: &'a Path,
    /// Which files to write.
    pub targets: &'a [Target],
    /// The additional models merged into `derived` (task 043; `DerivedData::additional_models`).
    pub additional: &'a [AdditionalModel],
}

/// One mesh as exported or re-imported.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedMesh {
    pub name: String,
    #[serde(default)]
    pub material_slots: Vec<Option<String>>,
    /// The submeshes Unity makes of the mesh's FBX, as indices into `material_slots`: in the order the faces first
    /// use them, without the ones no face uses. Empty from older reports.
    #[serde(default)]
    pub submeshes: Vec<u32>,
    /// Shape key names in order, without the basis.
    #[serde(default)]
    pub shape_keys: Vec<String>,
    /// Per shape key (same order): how many vertices it moves.
    #[serde(default)]
    pub moved_vertices: Vec<u32>,
    /// Per shape key: how many vertices of faces it moves. glTF only writes the vertices of faces, so a key that
    /// moves only loose vertices moves nothing in the Resonite file. Empty from older reports.
    #[serde(default)]
    pub moved_face_vertices: Vec<u32>,
    #[serde(default)]
    pub uv_layers: Vec<String>,
    /// Vertex count after the modifiers (glTF splits vertices at seams).
    #[serde(default)]
    pub vertices: u32,
    /// Triangle count after the modifiers.
    #[serde(default)]
    pub triangles: u32,
    /// World-space bounds in metres, Blender axes (min, max).
    #[serde(default)]
    pub bounds: [[f32; 3]; 2],
    /// Has an armature modifier (skinned to the armature).
    #[serde(default)]
    pub skinned: bool,
    /// Faces per tile of the `UVDiscard` layer (task 008), sorted by column, then row; empty without the layer.
    #[serde(default)]
    pub discard_tiles: Vec<TileCount>,
    /// The bones that weigh at least one vertex (vertex groups named like a bone of the armature), sorted.
    #[serde(default)]
    pub weighted_bones: Vec<String>,
}

/// The armature as exported or re-imported.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedArmature {
    pub name: String,
    pub bones: Vec<Bone>,
    /// The armature object's world matrix (rows; identity after normalising), Blender axes.
    #[serde(default)]
    pub object: Option<[[f32; 4]; 4]>,
    /// Every bone's rest matrix in armature space (Blender's `matrix_local`), in `bones` order; for Unity's
    /// humanoid skeleton ([`crate::unity::meta::rest_pose`]).
    #[serde(default)]
    pub rest: Vec<BoneRest>,
}

/// A bone's rest matrix (rows), armature space, Blender axes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoneRest {
    pub name: String,
    pub matrix: [[f32; 4]; 4],
}

/// What a scene (the prepared one or a re-imported file) holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contents {
    #[serde(default)]
    pub meshes: Vec<ExportedMesh>,
    #[serde(default)]
    pub armature: Option<ExportedArmature>,
    /// Every object has an identity transform.
    #[serde(default)]
    pub transforms_applied: bool,
}

impl Contents {
    pub fn mesh(&self, name: &str) -> Option<&ExportedMesh> {
        self.meshes.iter().find(|m| m.name == name)
    }
}

/// One written file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedFile {
    pub target: Target,
    pub path: PathBuf,
    pub size: u64,
    /// What the file holds when imported again.
    pub reimport: Contents,
}

/// The export's result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// The prepared scene (modifiers applied, normalised) the files were written from.
    pub exported: Contents,
    pub files: Vec<ExportedFile>,
    /// The decimation plan's warnings, the script's, the UV discard layer's ([`uv_discard`]), then the re-import
    /// check's.
    #[serde(default)]
    pub warnings: Vec<Warning>,
    /// Triangle counts of every decimated mesh and every clone (for `derived.json`'s `decimation`).
    #[serde(default)]
    pub decimation: Vec<MeshDecimation>,
    /// The UV discard layer per mesh (Unity FBX only); the tiles are [`uv_discard::plan`]'s.
    #[serde(default)]
    pub uv_discard: Vec<MeshStats>,
}

impl Outcome {
    pub fn file(&self, target: Target) -> Option<&ExportedFile> {
        self.files.iter().find(|f| f.target == target)
    }
}

/// The meshes to export: derive's pick without the excluded ones, in the model's order.
pub fn meshes_to_export<'a>(derived: &'a ModelData, config: &AvatarConfig) -> Vec<&'a str> {
    derived
        .meshes
        .iter()
        .map(|m| m.name.as_str())
        .filter(|n| !config.excluded_meshes.iter().any(|e| e == n))
        .collect()
}

/// The file a target gets in `out_dir`: the avatar name made file-system safe.
pub fn file_path(out_dir: &Path, config: &AvatarConfig, target: Target) -> PathBuf {
    let name = crate::storage::fsutil::safe_file_name(&config.name);
    let name = if name.is_empty() {
        "avatar".into()
    } else {
        name
    };
    out_dir.join(format!("{name}.{}", target.extension()))
}

/// Writes the files in headless Blender and checks them. `work_dir` must be a fresh folder for this run.
pub fn export(
    blender: &Blender,
    req: &Request<'_>,
    work_dir: &Path,
    options: &RunOptions,
) -> Result<Outcome, ModelError> {
    let kind = kind_of(req.model).ok_or_else(|| ModelError::UnknownKind(req.model.to_owned()))?;
    let model = std::path::absolute(req.model).unwrap_or_else(|_| req.model.to_owned());
    let out_dir = std::path::absolute(req.out_dir).unwrap_or_else(|_| req.out_dir.to_owned());
    let mut args = serde_json::json!({
        "model": model,
        "kind": kind_name(kind),
        "armature": req.derived.armature.as_ref().map(|a| &a.name),
        "meshes": meshes_to_export(req.derived, req.config),
    });
    for t in req.targets {
        args[t.name()] = serde_json::json!(file_path(&out_dir, req.config, *t));
    }
    let (plan, decimation_warnings) = decimate::plan(req.derived, req.config);
    args["decimation"] = serde_json::json!(plan);
    // shape keys baked into their meshes (task 086), before decimation so clones get them too
    args["bakeKeys"] = serde_json::json!(req.config.baked_keys());
    // The discard layer is only for the Unity FBX (Resonite has no tile discard).
    let (plans, discard_warnings) = if req.targets.contains(&Target::Unity) {
        uv_discard::plan(req.derived, req.config)
    } else {
        Default::default()
    };
    args["uvDiscard"] = serde_json::json!(plans);
    // names unique per Unity class in the FBX (doc/unity_formats.md, file ids)
    let unity_names = if req.targets.contains(&Target::Unity) {
        crate::unity::model_ids::unity_names(req.derived, req.config)
    } else {
        Default::default()
    };
    args["unityNames"] = serde_json::json!(unity_names);
    args["additional"] = additional_specs(req)?;
    let blend = (kind == ModelKind::Blend).then_some(model.as_path());
    let out = blender.run_with_modules::<_, Outcome>(
        &EXPORT_SCRIPT,
        &[
            SCENE_MODULE,
            DECIMATE_MODULE,
            uv_discard::MODULE,
            super::additional::MODULE,
        ],
        blend,
        &args,
        work_dir,
        options,
    )?;
    let mut outcome = out.result;
    // the FBX holds the renamed objects under their FBX names; the check compares Blender names
    let back: BTreeMap<&str, &str> = unity_names
        .iter()
        .map(|(k, v)| (v.as_str(), k.as_str()))
        .collect();
    for f in outcome
        .files
        .iter_mut()
        .filter(|f| f.target == Target::Unity)
    {
        for m in &mut f.reimport.meshes {
            if let Some(n) = back.get(m.name.as_str()) {
                m.name = (*n).to_owned();
            }
        }
        if let Some(a) = &mut f.reimport.armature
            && let Some(n) = back.get(a.name.as_str())
        {
            a.name = (*n).to_owned();
        }
    }
    outcome.warnings.splice(0..0, decimation_warnings);
    outcome.warnings.extend(discard_warnings);
    let stats = uv_discard::warnings(&plans, &outcome.uv_discard);
    outcome.warnings.extend(stats);
    let checked = check(req.derived, req.config, &outcome);
    outcome.warnings.extend(checked);
    Ok(outcome)
}

/// The export script's spec of each additional model (see `scripts/blender/avipack_additional.py`): only the meshes
/// the export keeps, the added bones with their merged parents.
fn additional_specs(req: &Request<'_>) -> Result<serde_json::Value, ModelError> {
    let exported = meshes_to_export(req.derived, req.config);
    let parent = |bone: &str| {
        req.derived
            .armature
            .as_ref()
            .and_then(|a| a.bones.iter().find(|b| b.name == bone))
            .and_then(|b| b.parent.clone())
    };
    let mut specs = Vec::new();
    for m in req.additional {
        let path = Path::new(&m.path);
        let kind = kind_of(path).ok_or_else(|| ModelError::UnknownKind(path.to_owned()))?;
        let added: Vec<serde_json::Value> = m
            .added_bones
            .iter()
            .filter_map(|b| m.bones.get(b).map(|merged| (b, merged)))
            .map(|(b, merged)| serde_json::json!([b, merged, parent(merged)]))
            .collect();
        specs.push(serde_json::json!({
            "path": m.path,
            "kind": kind_name(kind),
            "scene": m.scene,
            "mode": m.mode,
            "armature": m.data.armature.as_ref().map(|a| &a.name),
            "attachedTo": m.attached_to,
            "offset": m.offset,
            "meshes": super::additional::export_meshes(m, &exported),
            "materials": m.materials,
            "bones": m.bones,
            "addedBones": added,
        }));
    }
    Ok(serde_json::Value::Array(specs))
}

fn warning(code: &str, subject: Option<Subject>, args: &[(&str, String)]) -> Warning {
    Warning {
        severity: Severity::Error,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
        subject,
    }
}

fn list<S: AsRef<str>>(items: &[S]) -> String {
    items
        .iter()
        .map(|s| s.as_ref())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Compares every re-imported file with the derived data and the prepared scene; one error warning per difference.
///
/// - meshes: the same names (derive's pick minus the excluded meshes, then the clones); a clone is compared with
///   its source's derived data
/// - shape keys: the same names in the same order, each moving as many vertices as in the prepared scene (glTF:
///   whether it moves any, since vertices are split at seams)
/// - UV layers: the same names for FBX (plus `UVDiscard` where the export added it); the same count for glTF,
///   which stores no names and never gets the discard layer
/// - UV discard: the FBX has the prepared scene's faces per tile
/// - material slots: the same materials in order, empty slots left out (neither format keeps an empty slot)
/// - bones: the same names and parents
/// - geometry: the same triangle count and bounds as the prepared scene, and identity transforms
pub fn check(derived: &ModelData, config: &AvatarConfig, outcome: &Outcome) -> Vec<Warning> {
    let mut out = Vec::new();
    let exported = decimate::plan(derived, config).0.exported(derived, config);
    let wanted: Vec<&str> = exported.iter().map(|(n, _)| n.as_str()).collect();
    for file in &outcome.files {
        let target = file.target.name().to_owned();
        let got = &file.reimport;
        let mut names: Vec<&str> = got.meshes.iter().map(|m| m.name.as_str()).collect();
        names.sort_unstable();
        let mut expected = wanted.clone();
        expected.sort_unstable();
        if names != expected {
            out.push(warning(
                WARN_MESHES,
                None,
                &[
                    ("target", target.clone()),
                    ("expected", list(&expected)),
                    ("found", list(&names)),
                ],
            ));
        }
        for (name, mesh) in &exported {
            let Some(back) = got.mesh(name) else {
                continue;
            };
            let subject = Some(Subject::Mesh { name: name.clone() });
            let mesh_args = |expected: String, found: String| {
                vec![
                    ("target", target.clone()),
                    ("mesh", name.clone()),
                    ("expected", expected),
                    ("found", found),
                ]
            };
            // a baked key is left out of the files (task 086)
            let keys: Vec<&str> = mesh
                .shape_keys
                .iter()
                .map(|k| k.name.as_str())
                .filter(|k| !config.bakes_key(&mesh.name, k))
                .collect();
            if back.shape_keys != keys {
                out.push(warning(
                    WARN_SHAPE_KEYS,
                    subject.clone(),
                    &mesh_args(list(&keys), list(&back.shape_keys)),
                ));
            }
            let mut want_uv = mesh.uv_layers.clone();
            if file.target == Target::Unity
                && outcome
                    .uv_discard
                    .iter()
                    .any(|s| s.mesh == *name && s.created)
            {
                want_uv.push(uv_discard::LAYER.to_owned());
            }
            let uv_ok = match file.target {
                Target::Unity => back.uv_layers == want_uv,
                Target::Resonite => back.uv_layers.len() == mesh.uv_layers.len(),
            };
            if !uv_ok {
                out.push(warning(
                    WARN_UV_LAYERS,
                    subject.clone(),
                    &mesh_args(list(&want_uv), list(&back.uv_layers)),
                ));
            }
            if file.target == Target::Unity
                && let Some(prepared) = outcome.exported.mesh(name)
                && prepared.discard_tiles != back.discard_tiles
            {
                let show = |t: &[TileCount]| {
                    list(
                        &t.iter()
                            .map(|t| format!("({}, {}): {}", t.row, t.column, t.faces))
                            .collect::<Vec<_>>(),
                    )
                };
                out.push(warning(
                    WARN_UV_DISCARD,
                    subject.clone(),
                    &mesh_args(show(&prepared.discard_tiles), show(&back.discard_tiles)),
                ));
            }
            let slots =
                |s: &[Option<String>]| -> Vec<String> { s.iter().flatten().cloned().collect() };
            let (want, found) = (slots(&mesh.material_slots), slots(&back.material_slots));
            if want != found {
                out.push(warning(
                    WARN_MATERIALS,
                    subject.clone(),
                    &mesh_args(list(&want), list(&found)),
                ));
            }
            // The keys still move the same vertices (glTF splits vertices: only whether a key moves any).
            if let Some(prepared) = outcome.exported.mesh(name)
                && back.shape_keys == keys
            {
                let moves = |m: &ExportedMesh| -> Vec<u32> {
                    match file.target {
                        Target::Unity => m.moved_vertices.clone(),
                        Target::Resonite => {
                            let moved = if m.moved_face_vertices.len() == m.shape_keys.len() {
                                &m.moved_face_vertices
                            } else {
                                &m.moved_vertices
                            };
                            moved.iter().map(|n| u32::from(*n > 0)).collect()
                        }
                    }
                };
                if moves(prepared) != moves(back) {
                    let show = |m: &ExportedMesh| {
                        list(
                            &m.shape_keys
                                .iter()
                                .zip(&m.moved_vertices)
                                .map(|(k, n)| format!("{k} ({n})"))
                                .collect::<Vec<_>>(),
                        )
                    };
                    out.push(warning(
                        WARN_SHAPE_KEYS,
                        subject.clone(),
                        &mesh_args(show(prepared), show(back)),
                    ));
                }
            }
            if let Some(prepared) = outcome.exported.mesh(name)
                && (prepared.triangles != back.triangles
                    || !bounds_match(&prepared.bounds, &back.bounds))
            {
                out.push(warning(
                    WARN_GEOMETRY,
                    subject.clone(),
                    &mesh_args(
                        geometry(prepared.triangles, &prepared.bounds),
                        geometry(back.triangles, &back.bounds),
                    ),
                ));
            }
        }
        let bones = |a: Option<&[Bone]>| -> BTreeMap<String, Option<String>> {
            a.unwrap_or_default()
                .iter()
                .map(|b| (b.name.clone(), b.parent.clone()))
                .collect()
        };
        let want = bones(derived.armature.as_ref().map(|a| a.bones.as_slice()));
        let mut found = bones(got.armature.as_ref().map(|a| a.bones.as_slice()));
        // Blender's glTF exporter adds this root bone for vertices without weights (often loose ones); it
        // carries nothing and isn't a difference from the model
        if file.target == Target::Resonite && !want.contains_key(GLTF_NEUTRAL_BONE) {
            found.remove(GLTF_NEUTRAL_BONE);
        }
        if want != found {
            let names = |m: &BTreeMap<String, Option<String>>| list(&m.keys().collect::<Vec<_>>());
            out.push(warning(
                WARN_BONES,
                None,
                &[
                    ("target", target.clone()),
                    ("expected", names(&want)),
                    ("found", names(&found)),
                ],
            ));
        }
        if !got.transforms_applied {
            out.push(warning(
                WARN_TRANSFORMS,
                None,
                &[("target", target.clone())],
            ));
        }
    }
    out
}

fn bounds_match(a: &[[f32; 3]; 2], b: &[[f32; 3]; 2]) -> bool {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(x, y)| (x - y).abs() <= BOUNDS_TOLERANCE)
}

fn geometry(triangles: u32, b: &[[f32; 3]; 2]) -> String {
    format!(
        "{triangles} triangles, ({:.3}, {:.3}, {:.3}) - ({:.3}, {:.3}, {:.3})",
        b[0][0], b[0][1], b[0][2], b[1][0], b[1][1], b[1][2]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derived::{Armature, Mesh, ShapeKey};

    fn derived() -> ModelData {
        let key = |n: &str| ShapeKey {
            name: n.into(),
            separator: false,
            section: None,
            moves_vertices: true,
        };
        let mesh = |n: &str, keys: Vec<ShapeKey>| Mesh {
            name: n.into(),
            parent: None,
            hidden: false,
            material_slots: vec![Some("Skin".into()), None],
            shape_keys: keys,
            uv_layers: vec!["UVMap".into(), "Second".into()],
            vertices: 8,
            triangles: 12,
        };
        ModelData {
            glb: None,
            kind: ModelKind::Blend,
            armature: Some(Armature {
                added_bones: Default::default(),
                name: "Armature".into(),
                bones: vec![
                    Bone {
                        name: "Hips".into(),
                        parent: None,
                        head: [0.0; 3],
                        axes: None,
                    },
                    Bone {
                        name: "Head".into(),
                        parent: Some("Hips".into()),
                        head: [0.0; 3],
                        axes: None,
                    },
                ],
            }),
            meshes: vec![mesh("Body", vec![key("a"), key("b")]), mesh("Gone", vec![])],
            materials: vec![],
            skipped_objects: vec![],
            collections: Vec::new(),
        }
    }

    fn contents(d: &ModelData, only: &[&str]) -> Contents {
        Contents {
            meshes: d
                .meshes
                .iter()
                .filter(|m| only.contains(&m.name.as_str()))
                .map(|m| ExportedMesh {
                    name: m.name.clone(),
                    material_slots: m
                        .material_slots
                        .iter()
                        .flatten()
                        .cloned()
                        .map(Some)
                        .collect(),
                    submeshes: vec![],
                    shape_keys: m.shape_keys.iter().map(|k| k.name.clone()).collect(),
                    moved_vertices: vec![1; m.shape_keys.len()],
                    moved_face_vertices: vec![],
                    uv_layers: m.uv_layers.clone(),
                    vertices: 16,
                    triangles: 24,
                    bounds: [[0.0; 3], [1.0; 3]],
                    skinned: true,
                    discard_tiles: vec![],
                    weighted_bones: vec![],
                })
                .collect(),
            armature: d.armature.as_ref().map(|a| ExportedArmature {
                name: a.name.clone(),
                bones: a.bones.clone(),
                object: None,
                rest: vec![],
            }),
            transforms_applied: true,
        }
    }

    fn config() -> AvatarConfig {
        AvatarConfig {
            name: "My Avatar".into(),
            excluded_meshes: vec!["Gone".into()],
            ..AvatarConfig::default()
        }
    }

    fn outcome(d: &ModelData, reimport: Contents) -> Outcome {
        Outcome {
            exported: contents(d, &["Body"]),
            files: vec![ExportedFile {
                target: Target::Unity,
                path: "x.fbx".into(),
                size: 1,
                reimport,
            }],
            warnings: vec![],
            decimation: vec![],
            uv_discard: vec![],
        }
    }

    fn codes(w: &[Warning]) -> Vec<&str> {
        w.iter().map(|w| w.code.as_str()).collect()
    }

    #[test]
    fn excluded_meshes_are_left_out() {
        assert_eq!(meshes_to_export(&derived(), &config()), ["Body"]);
        assert_eq!(
            meshes_to_export(&derived(), &AvatarConfig::default()),
            ["Body", "Gone"]
        );
    }

    #[test]
    fn file_names_come_from_the_avatar_name() {
        let dir = Path::new("cache/export");
        let p = file_path(dir, &config(), Target::Unity);
        assert_eq!(p.parent(), Some(dir));
        assert_eq!(p.extension().unwrap(), "fbx");
        let unnamed = file_path(dir, &AvatarConfig::default(), Target::Resonite);
        assert_eq!(unnamed.file_name().unwrap(), "avatar.glb");
        assert_eq!(export_dir(Path::new("c")), Path::new("c").join("export"));
    }

    #[test]
    fn a_faithful_round_trip_has_no_warnings() {
        let d = derived();
        let o = outcome(&d, contents(&d, &["Body"]));
        assert!(check(&d, &config(), &o).is_empty());
    }

    #[test]
    fn differences_are_reported() {
        let d = derived();
        let mut back = contents(&d, &["Body", "Gone"]);
        let body = &mut back.meshes[0];
        body.shape_keys.reverse();
        body.uv_layers.pop();
        body.material_slots.clear();
        body.bounds[1][2] = 1.5;
        back.armature.as_mut().unwrap().bones.pop();
        back.transforms_applied = false;
        let w = check(&d, &config(), &outcome(&d, back));
        assert_eq!(
            codes(&w),
            [
                WARN_MESHES,
                WARN_SHAPE_KEYS,
                WARN_UV_LAYERS,
                WARN_MATERIALS,
                WARN_GEOMETRY,
                WARN_BONES,
                WARN_TRANSFORMS
            ]
        );
        assert!(w.iter().all(|w| w.severity == Severity::Error));
        assert_eq!(w[1].args["expected"], "a, b");
        assert_eq!(w[1].args["found"], "b, a");
        assert_eq!(w[1].args["target"], "unity");
    }

    #[test]
    fn clones_are_expected_and_compared_with_their_source() {
        let d = derived();
        let mut c = config();
        c.clones = vec![crate::config::MeshClone {
            name: "Body_LOD".into(),
            source: "Body".into(),
            decimation: Some(crate::config::Decimation { ratio: 0.5 }),
            enabled: false,
        }];
        let mut back = contents(&d, &["Body"]);
        let mut lod = back.meshes[0].clone();
        lod.name = "Body_LOD".into();
        back.meshes.push(lod.clone());
        let mut o = outcome(&d, back.clone());
        o.exported.meshes.push(lod);
        assert!(check(&d, &c, &o).is_empty());
        // without the clone in the file
        o.files[0].reimport.meshes.pop();
        assert_eq!(codes(&check(&d, &c, &o)), [WARN_MESHES]);
        // the clone lost a shape key
        o.files[0].reimport = back;
        o.files[0].reimport.meshes[1].shape_keys.pop();
        let w = check(&d, &c, &o);
        assert_eq!(codes(&w), [WARN_SHAPE_KEYS]);
        assert_eq!(w[0].args["mesh"], "Body_LOD");
    }

    /// glTF drops loose vertices, so a key that moves only those moves nothing in the GLB, and Blender's exporter
    /// adds `neutral_bone` for vertices without weights; neither is a difference (live: Dergal's
    /// `bod.Head_large` moved 2 loose vertices).
    #[test]
    fn gltf_drops_loose_vertices_and_adds_a_neutral_bone() {
        let d = derived();
        let mut o = outcome(&d, contents(&d, &["Body"]));
        o.files[0].target = Target::Resonite;
        // key b moves 2 vertices, both loose: 0 of faces
        o.exported.meshes[0].moved_vertices = vec![40, 2];
        o.exported.meshes[0].moved_face_vertices = vec![40, 0];
        let back = &mut o.files[0].reimport;
        back.meshes[0].moved_vertices = vec![52, 0];
        back.armature.as_mut().unwrap().bones.push(Bone {
            name: GLTF_NEUTRAL_BONE.into(),
            parent: None,
            head: [0.0; 3],
            axes: None,
        });
        assert!(check(&d, &config(), &o).is_empty());
        // a key that moves vertices of faces still has to move some in the GLB
        o.exported.meshes[0].moved_face_vertices = vec![40, 2];
        assert_eq!(codes(&check(&d, &config(), &o)), [WARN_SHAPE_KEYS]);
        // the FBX keeps loose vertices and every bone
        o.exported.meshes[0].moved_face_vertices = vec![40, 0];
        o.files[0].target = Target::Unity;
        assert_eq!(
            codes(&check(&d, &config(), &o)),
            [WARN_SHAPE_KEYS, WARN_BONES]
        );
    }

    #[test]
    fn gltf_uv_layers_are_matched_by_count() {
        let d = derived();
        let mut back = contents(&d, &["Body"]);
        back.meshes[0].uv_layers = vec!["UVMap".into(), "UVMap.001".into()];
        let mut o = outcome(&d, back);
        o.files[0].target = Target::Resonite;
        assert!(check(&d, &config(), &o).is_empty());
        o.files[0].target = Target::Unity;
        assert_eq!(codes(&check(&d, &config(), &o)), [WARN_UV_LAYERS]);
    }

    #[test]
    fn the_discard_layer_is_expected_in_the_fbx_only() {
        let d = derived();
        let tiles = vec![
            TileCount {
                row: 0,
                column: 0,
                faces: 20,
            },
            TileCount {
                row: 0,
                column: 1,
                faces: 4,
            },
        ];
        let mut back = contents(&d, &["Body"]);
        back.meshes[0].uv_layers.push(uv_discard::LAYER.into());
        back.meshes[0].discard_tiles = tiles.clone();
        let mut o = outcome(&d, back);
        o.exported.meshes[0].discard_tiles = tiles;
        o.uv_discard = vec![MeshStats {
            mesh: "Body".into(),
            created: true,
            ..MeshStats::default()
        }];
        assert!(check(&d, &config(), &o).is_empty());
        // Tiles lost on the way: an error.
        o.files[0].reimport.meshes[0].discard_tiles[1].faces = 3;
        let w = check(&d, &config(), &o);
        assert_eq!(codes(&w), [WARN_UV_DISCARD]);
        assert_eq!(w[0].args["expected"], "(0, 0): 20, (0, 1): 4");
        // A layer the source already had is not expected twice.
        o.uv_discard[0].created = false;
        assert!(codes(&check(&d, &config(), &o)).contains(&WARN_UV_LAYERS));
    }

    #[test]
    fn every_warning_code_is_prefixed_and_used() {
        for code in WARNING_CODES {
            assert!(code.starts_with(WARNING_PREFIX), "{code}");
        }
        let script = EXPORT_SCRIPT.code;
        for code in [
            WARN_MESH_NOT_FOUND,
            WARN_MODIFIER_TOPOLOGY,
            WARN_MODIFIER_DISABLED,
            WARN_BONE_PARENT,
            WARN_BAKE_ABSOLUTE,
        ] {
            assert!(script.contains(&format!("\"{code}\"")), "{code}");
        }
        for part in script.split('"').filter(|p| p.starts_with(WARNING_PREFIX)) {
            assert!(WARNING_CODES.contains(&part), "{part} missing");
        }
    }
}
