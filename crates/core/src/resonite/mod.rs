//! Writing `.resonitepackage` files (task 022; format in doc/resonite_package.md, mapping in doc/mapping.md).
//!
//! [`plan`] lists the packages a config gets: the base avatar and one per variant built for Resonite, none when
//! Resonite is not a target. [`build`] makes one package's tree and assets from the export's GLB ([`glb::Model`]):
//!
//! ```text
//! <avatar>                      root
//!   Assets
//!     Textures                  StaticTexture2D per texture (PackageBuilder::texture)
//!     Materials                 one material per glTF material ([`Materials`]; a placeholder until task 023)
//!   Model
//!     <armature>                bone slots, the glTF joint hierarchy with its rest transforms
//!     <mesh> ...                StaticMesh (MeshX asset) + SkinnedMeshRenderer
//! ```
//!
//! Task 023 adds its components (menus, toggles, dynamic bones, real materials) on top through [`Built`], which
//! holds every slot and the renderers' member IDs.

pub mod bson;
pub mod glb;
pub mod meshx;
pub mod package;
pub mod record;

use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::config::{AvatarConfig, Platform, Variant};
use bson::{Doc, Value};
use package::{Assets, RecordInfo};
use record::{ComponentIds, SlotId, Tree};

/// The package file extension.
pub const EXTENSION: &str = "resonitepackage";

#[derive(Debug, thiserror::Error)]
pub enum ResoniteError {
    #[error(transparent)]
    Glb(#[from] glb::GlbError),
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("cannot write the package: {0}")]
    Zip(#[from] zip::result::ZipError),
}

/// One package to write.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned<'a> {
    /// The variant, none for the base avatar.
    pub variant: Option<&'a Variant>,
    /// The root slot's and the record's name.
    pub name: String,
    /// The file name (`<avatar>.resonitepackage`, `<avatar>-<variant>.resonitepackage`).
    pub file_name: String,
}

/// The packages `config` gets: the base avatar, then each variant built for Resonite. None when Resonite is not
/// a target (doc/config.md, targets).
pub fn plan(config: &AvatarConfig) -> Vec<Planned<'_>> {
    if !config.targets.has(Platform::Resonite) {
        return Vec::new();
    }
    let avatar = if config.name.trim().is_empty() {
        "Avatar"
    } else {
        config.name.trim()
    };
    let file = |s: &str| {
        let f = crate::storage::fsutil::safe_file_name(s);
        if f.is_empty() { "avatar".to_owned() } else { f }
    };
    let mut out = vec![Planned {
        variant: None,
        name: avatar.to_owned(),
        file_name: format!("{}.{EXTENSION}", file(avatar)),
    }];
    for v in config.variants_for(Platform::Resonite) {
        out.push(Planned {
            variant: Some(v),
            name: format!("{avatar} ({})", v.name),
            file_name: format!("{}-{}.{EXTENSION}", file(avatar), file(&v.name)),
        });
    }
    out
}

/// A texture's colour handling (doc/mapping.md, materials).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorProfile {
    Srgb,
    Linear,
}

/// The tree being built and its assets; task 023 adds to it.
pub struct PackageBuilder {
    pub tree: Tree,
    pub assets: Assets,
    /// `Assets` slot of the root.
    pub assets_slot: SlotId,
    textures_slot: Option<SlotId>,
    materials_slot: Option<SlotId>,
}

impl PackageBuilder {
    pub fn new(root_name: &str) -> Self {
        let mut tree = Tree::new(root_name);
        let assets_slot = tree.add_slot(tree.root(), "Assets");
        PackageBuilder {
            tree,
            assets: Assets::default(),
            assets_slot,
            textures_slot: None,
            materials_slot: None,
        }
    }

    /// The `Assets/Materials` slot (made on first use).
    pub fn materials_slot(&mut self) -> SlotId {
        if let Some(s) = self.materials_slot {
            return s;
        }
        // Textures before Materials, as in the reference
        self.textures_slot();
        let s = self.tree.add_slot(self.assets_slot, "Materials");
        self.materials_slot = Some(s);
        s
    }

    fn textures_slot(&mut self) -> SlotId {
        if let Some(s) = self.textures_slot {
            return s;
        }
        let s = self.tree.add_slot(self.assets_slot, "Textures");
        self.textures_slot = Some(s);
        s
    }

    /// A PNG packed byte for byte, as a `StaticTexture2D` on its own slot under `Assets/Textures`. Returns the
    /// texture component's ID (what a material's texture member refers to).
    pub fn texture(
        &mut self,
        name: &str,
        png: Vec<u8>,
        profile: ColorProfile,
        normal_map: bool,
    ) -> String {
        let url = self.assets.add(png);
        let parent = self.textures_slot();
        let slot = self.tree.add_slot(parent, name);
        let mut c = self.tree.component(slot, "StaticTexture2D");
        c.value("URL", url)
            .value("FilterMode", Value::Null)
            .value("AnisotropicLevel", Value::Null)
            .value("Uncompressed", false)
            .value("DirectLoad", false)
            .value("ForceExactVariant", false)
            .value("PreferredFormat", Value::Null)
            .value(
                "PreferredProfile",
                match profile {
                    ColorProfile::Srgb => "sRGB",
                    ColorProfile::Linear => "Linear",
                },
            )
            .value("MipMapBias", 0.0f32)
            .value("IsNormalMap", normal_map)
            .value("WrapModeU", "Repeat")
            .value("WrapModeV", "Repeat")
            .value("PowerOfTwoAlignThreshold", 0.05f32)
            .value("CrunchCompressed", true)
            .value("MinSize", Value::Null)
            .value("MaxSize", Value::Null)
            .value("MipMaps", true)
            .value("KeepOriginalMipMaps", false)
            .value("MipMapFilter", "Box")
            .value("Readable", false);
        c.finish().id
    }

    /// The finished package.
    pub fn write<W: Write + std::io::Seek>(
        &self,
        out: W,
        info: &RecordInfo,
    ) -> zip::result::ZipResult<W> {
        package::write(out, &self.tree, &self.assets, info)
    }
}

/// Makes the material components the renderers use, one per material name. Task 023 replaces the placeholder.
pub trait Materials {
    /// Adds the material `name` (`None`: a submesh without material) to `slot` and returns its component ID.
    fn material(&mut self, b: &mut PackageBuilder, slot: SlotId, name: Option<&str>) -> String;
}

/// A plain white `PBS_Metallic` per material (task 022's placeholder).
pub struct PlaceholderMaterials;

impl Materials for PlaceholderMaterials {
    fn material(&mut self, b: &mut PackageBuilder, slot: SlotId, _name: Option<&str>) -> String {
        let mut c = b.tree.component(slot, "PBS_Metallic");
        c.value("HighPriorityIntegration", false)
            .non_persistent("_shader")
            .value("TextureScale", Value::floats(&[1.0, 1.0]))
            .value("TextureOffset", Value::floats(&[0.0, 0.0]))
            .value("DetailTextureScale", Value::floats(&[1.0, 1.0]))
            .value("DetailTextureOffset", Value::floats(&[0.0, 0.0]))
            .value("AlbedoColor", color([1.0, 1.0, 1.0, 1.0]))
            .reference("AlbedoTexture", None)
            .value("EmissiveColor", color([0.0, 0.0, 0.0, 1.0]))
            .reference("EmissiveMap", None)
            .value("NormalScale", 1.0f32)
            .reference("NormalMap", None)
            .reference("HeightMap", None)
            .value("HeightScale", 0.02f32)
            .reference("OcclusionMap", None)
            .reference("DetailAlbedoTexture", None)
            .reference("DetailNormalMap", None)
            .value("DetailNormalScale", 1.0f32)
            .value("BlendMode", "Opaque")
            .value("AlphaCutoff", 0.5f32)
            .value("OffsetFactor", 0.0f32)
            .value("OffsetUnits", 0.0f32)
            .value("RenderQueue", -1)
            .value("Metallic", 0.0f32)
            .value("Smoothness", 0.25f32)
            .reference("MetallicMap", None);
        c.finish().id
    }
}

/// `colorX` in sRGB.
pub fn color(c: [f32; 4]) -> Value {
    let mut v: Vec<Value> = c.iter().map(|f| Value::float(*f)).collect();
    v.push(Value::str("sRGB"));
    Value::Array(v)
}

/// One mesh in a built package.
#[derive(Debug, Clone)]
pub struct BuiltMesh {
    pub name: String,
    pub slot: SlotId,
    pub static_mesh: ComponentIds,
    /// `BlendShapeWeights` elements are in MeshX blendshape order (`blendshapes`).
    pub renderer: ComponentIds,
    pub blendshapes: Vec<String>,
    /// The material names of the submeshes, in `Materials` order.
    pub materials: Vec<Option<String>>,
}

/// What [`build`] made, for task 023 to add to.
pub struct Built {
    pub builder: PackageBuilder,
    /// `Model` slot.
    pub model: SlotId,
    /// Bone name -> slot.
    pub bones: BTreeMap<String, SlotId>,
    pub meshes: Vec<BuiltMesh>,
    /// Material name (`None` for a submesh without one) -> material component ID.
    pub materials: BTreeMap<Option<String>, String>,
}

/// Builds one package: every mesh of `model` that the variant keeps (doc/config.md, variants), the bones, the
/// renderers. A clone is active when it is shown at start ([`AvatarConfig::clone_shown`]); shape key values a
/// left-out toggle bakes in are the renderer's start weights.
pub fn build(
    model: &glb::Model,
    config: &AvatarConfig,
    planned: &Planned<'_>,
    materials: &mut dyn Materials,
) -> Built {
    let variant = planned.variant;
    let removed = config.removed_for(Platform::Resonite, variant);
    let baked = config.baked(Platform::Resonite, variant);
    let mut b = PackageBuilder::new(&planned.name);
    let root = b.tree.root();
    let model_slot = b.tree.add_slot(root, "Model");

    // skeleton: the joints and their ancestors below the scene root, as slots
    let joints = model.joints();
    let mut node_slot: BTreeMap<usize, SlotId> = BTreeMap::new();
    let mut bones = BTreeMap::new();
    let mut in_skeleton = vec![false; model.nodes.len()];
    for &j in &joints {
        let mut n = Some(j);
        while let Some(i) = n {
            if in_skeleton[i] {
                break;
            }
            in_skeleton[i] = true;
            n = model.nodes[i].parent;
        }
    }
    // nodes in parent-first order: walk from the roots
    let mut stack: Vec<(usize, SlotId)> = (0..model.nodes.len())
        .rev()
        .filter(|i| model.nodes[*i].parent.is_none() && in_skeleton[*i])
        .map(|i| (i, model_slot))
        .collect();
    while let Some((i, parent)) = stack.pop() {
        let node = &model.nodes[i];
        let slot = b.tree.add_slot(parent, &node.name);
        b.tree
            .set_transform(slot, node.translation, node.rotation, node.scale);
        node_slot.insert(i, slot);
        if joints.contains(&i) {
            bones.insert(node.name.clone(), slot);
        }
        for c in node.children.iter().rev() {
            if in_skeleton[*c] {
                stack.push((*c, slot));
            }
        }
    }

    let mut built_meshes = Vec::new();
    let mut material_ids: BTreeMap<Option<String>, String> = BTreeMap::new();
    for m in &model.meshes {
        if removed.contains(&m.name) {
            continue;
        }
        for name in &m.materials {
            if !material_ids.contains_key(name) {
                let parent = b.materials_slot();
                let slot = b
                    .tree
                    .add_slot(parent, name.as_deref().unwrap_or("Default"));
                let id = materials.material(&mut b, slot, name.as_deref());
                material_ids.insert(name.clone(), id);
            }
        }
        let slot = b.tree.add_slot(model_slot, &m.name);
        if let Some(clone) = config.clones.iter().find(|c| c.name == m.name) {
            b.tree.set_active(slot, config.clone_shown(clone, variant));
        }
        let url = b.assets.add(meshx::encode(&m.mesh));
        let static_mesh = {
            let mut c = b.tree.component(slot, "StaticMesh");
            c.value("URL", url).value("Readable", false);
            c.finish()
        };
        let weights: Vec<Value> = m
            .mesh
            .blendshapes
            .iter()
            .map(|s| {
                let v = baked
                    .shape_keys
                    .get(&(m.name.clone(), s.name.clone()))
                    .copied()
                    .unwrap_or(0.0);
                Value::float(v)
            })
            .collect();
        let bone_ids: Vec<Value> = m
            .joints
            .iter()
            .map(|j| Value::str(b.tree.fields(node_slot[j]).id.as_str()))
            .collect();
        let renderer = {
            let mut c = b.tree.component(slot, "SkinnedMeshRenderer");
            c.reference("Mesh", Some(&static_mesh.id))
                .list(
                    "Materials",
                    m.materials
                        .iter()
                        .map(|n| Value::str(material_ids[n].as_str()))
                        .collect(),
                )
                .list("MaterialPropertyBlocks", Vec::new())
                .value("ShadowCastMode", "On")
                .value("MotionVectorMode", "Object")
                .value("SortingOrder", 0)
                .value("BoundsComputeMethod", "Static")
                .value("ProxyBoundsSource", Value::Null)
                .value(
                    "ExplicitLocalBounds",
                    Doc::new()
                        .with("Min", Value::floats(&[f32::MAX; 3]))
                        .with("Max", Value::floats(&[-f32::MAX; 3])),
                )
                .list("Bones", bone_ids)
                .list("BlendShapeWeights", weights);
            c.finish()
        };
        built_meshes.push(BuiltMesh {
            name: m.name.clone(),
            slot,
            static_mesh,
            renderer,
            blendshapes: m.mesh.blendshapes.iter().map(|s| s.name.clone()).collect(),
            materials: m.materials.clone(),
        });
    }
    Built {
        builder: b,
        model: model_slot,
        bones,
        meshes: built_meshes,
        materials: material_ids,
    }
}

/// Writes every planned package of `config` from the GLB into `out_dir` (through a temp file and a rename) and
/// returns the written paths. Nothing when Resonite is not a target.
pub fn write_all(
    glb_path: &Path,
    config: &AvatarConfig,
    out_dir: &Path,
    time: &str,
) -> Result<Vec<PathBuf>, ResoniteError> {
    let planned = plan(config);
    if planned.is_empty() {
        return Ok(Vec::new());
    }
    let model = glb::Model::read(glb_path)?;
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| ResoniteError::Write { path, source }
    };
    std::fs::create_dir_all(out_dir).map_err(io(out_dir))?;
    let mut written = Vec::new();
    for p in &planned {
        let built = build(&model, config, p, &mut PlaceholderMaterials);
        let path = out_dir.join(&p.file_name);
        let tmp = path.with_extension(format!("{EXTENSION}.tmp"));
        let file = std::fs::File::create(&tmp).map_err(io(&tmp))?;
        let info = RecordInfo {
            name: p.name.clone(),
            time: time.to_owned(),
        };
        let mut w = built.builder.write(BufWriter::new(file), &info)?;
        w.flush().map_err(io(&tmp))?;
        drop(w);
        std::fs::rename(&tmp, &path).map_err(io(&path))?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod tests;
