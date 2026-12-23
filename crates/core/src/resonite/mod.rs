//! Writing `.resonitepackage` files (task 022; format in doc/resonite_package.md, mapping in doc/mapping.md).
//!
//! [`plan`] lists the packages a config gets: the base avatar and one per variant built for Resonite, none when
//! Resonite is not a target. [`build`] makes one package's tree and assets from the export's GLB ([`glb::Model`]):
//!
//! ```text
//! <avatar>                      root
//!   Assets
//!     Textures                  StaticTexture2D per texture (PackageBuilder::texture)
//!     Materials                 one material per glTF material ([`materials`])
//!   Model
//!     <armature>                bone slots, the glTF joint hierarchy with its rest transforms;
//!                               DynamicBoneChain / DynamicBoneSphereCollider ([`bones`])
//!     <mesh> ...                StaticMesh (MeshX asset) + SkinnedMeshRenderer (+ DynamicBlendShapeDriver)
//!   Context menu                the toggles and sliders ([`toggles`])
//!   Toggles                     their states and drivers, a slot per item in the folders of its menu
//!   Proxies                     the avatar setup's proxies ([`avatar`])
//! ```
//!
//! `Assets/Textures`, `Assets/Materials`, `Toggles` and `Proxies` are the defaults: where they go is the project's choice
//! (`resonite.assets`, [`assets`], task 147).
//!
//! [`build_avatar`] makes the whole package: [`build`] (task 022) with the real materials, then the toggles and
//! the dynamic bones (task 023) on top through [`Built`], which holds every slot and the renderers' member IDs,
//! then the avatar setup that makes it wearable ([`avatar`], task 038), and last the avatar standard's dynamic
//! variables and material drivers ([`standard`], task 087).

pub mod assets;
pub mod avatar;
pub mod bones;
pub mod bson;
pub mod custom;
pub mod expected;
pub mod glb;
pub mod materials;
pub mod meshx;
pub mod package;
pub mod record;
pub mod stand_in;
pub mod standard;
pub mod toggles;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::config::{AssetSlots, AvatarConfig, Platform, SlotRef, Variant};
use crate::derived::{DerivedData, Severity, Subject, Warning};
use crate::textures::repack::Repack;
use bson::{Doc, Value};
use package::{Assets, RecordInfo};
use record::{ComponentIds, SlotId, Tree};

/// The package file extension.
pub const EXTENSION: &str = "resonitepackage";

/// Fluent keys of the writer's warnings (`locales/en/resonite.ftl`); all Resonite-only
/// ([`crate::targets::RESONITE_WARNINGS`]).
pub mod codes {
    /// Every Resonite warning starts with this.
    pub const PREFIX: &str = "warn-resonite-";
    /// A repacked texture file can't be read; the material slot stays empty. Args: `material`, `file`, `detail`.
    pub const TEXTURE_UNREADABLE: &str = "warn-resonite-texture-unreadable";
    /// A toggle's material swap names a slot the mesh doesn't have or a material that isn't in the model; it is
    /// left out. Args: `toggle`, `mesh`, `slot`, `material`.
    pub const MATERIAL_SWAP: &str = "warn-resonite-material-swap";
    /// Two toggles drive the same mesh, shape key or material slot: only the first is built for it. Args:
    /// `toggle`, `mesh`, `target` (the key or slot number; empty for the mesh itself), `kind` (`mesh` / `key` /
    /// `material`).
    pub const DRIVEN_TWICE: &str = "warn-resonite-driven-twice";
    /// A toggle's shape key is not on the mesh. Args: `toggle`, `mesh`, `key`.
    pub const KEY_MISSING: &str = "warn-resonite-key-missing";
    /// A chain or collider bone is not in the model. Args: `bone`.
    pub const BONE_MISSING: &str = "warn-resonite-bone-missing";
    /// A chain whose root bone has neither bones below it nor a parent bone. Args: `bone`.
    pub const CHAIN_EMPTY: &str = "warn-resonite-chain-empty";
    /// A chain names a collider that is not set up. Args: `collider`.
    pub const COLLIDER_MISSING: &str = "warn-resonite-collider-missing";
    /// A plane collider: Resonite has none, it is left out. Args: `collider`.
    pub const COLLIDER_PLANE: &str = "warn-resonite-collider-plane";
    /// The rig doesn't map to a humanoid (or a mapped bone is not in the export): the package gets no avatar
    /// setup and is not wearable as it is. No args.
    pub const NO_HUMANOID: &str = "warn-resonite-no-humanoid";
    /// The menu has icons (the top menu's or a submenu's in use), which the package leaves out: Resonite's sprite
    /// types are not in the reference package yet. Args: `menus` (their names, comma separated).
    pub const MENU_ICON: &str = "warn-resonite-menu-icon";
    /// The slot picked for materials, textures, proxies or toggle logic can't be used; the default is
    /// ([`super::assets`]). Args: `target` (`materials` / `textures` / `proxies` / `toggles`).
    pub const ASSET_SLOT: &str = "warn-resonite-asset-slot";

    /// Every key, for the translation test.
    pub const ALL: &[&str] = &[
        MENU_ICON,
        TEXTURE_UNREADABLE,
        MATERIAL_SWAP,
        DRIVEN_TWICE,
        KEY_MISSING,
        BONE_MISSING,
        CHAIN_EMPTY,
        COLLIDER_MISSING,
        COLLIDER_PLANE,
        NO_HUMANOID,
        ASSET_SLOT,
    ];
}

fn warning(
    severity: Severity,
    code: &str,
    args: &[(&str, &str)],
    subject: Option<Subject>,
) -> Warning {
    Warning {
        severity,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        subject,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ResoniteError {
    #[error("cancelled")]
    Cancelled,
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
/// a target (doc/config/targets_variants.md, targets).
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

/// How a texture is imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureOptions {
    pub profile: ColorProfile,
    pub normal_map: bool,
    /// Clamp instead of repeat (a ramp).
    pub clamp: bool,
    /// Keep it uncompressed (a ramp, or the user's choice).
    pub uncompressed: bool,
    /// `PreferredFormat` (a `TextureCompression` name); `None`: Resonite's automatic choice.
    pub preferred_format: Option<&'static str>,
    /// `CrunchCompressed`.
    pub crunch: bool,
}

/// The tree being built and its assets; task 023 adds to it.
pub struct PackageBuilder {
    pub tree: Tree,
    pub assets: Assets,
    /// The slots textures and materials go under: [`build`] sets the project's picks, else the defaults are made
    /// on first use.
    textures_slot: Option<SlotId>,
    materials_slot: Option<SlotId>,
}

impl PackageBuilder {
    pub fn new(root_name: &str) -> Self {
        PackageBuilder {
            tree: Tree::new(root_name),
            assets: Assets::default(),
            textures_slot: None,
            materials_slot: None,
        }
    }

    /// The slot every material gets its own slot under.
    pub fn materials_slot(&mut self) -> SlotId {
        if let Some(s) = self.materials_slot {
            return s;
        }
        // Textures before Materials, as in the reference
        self.textures_slot();
        let pick = AssetSlots::default().materials;
        let (s, _) = assets::slot(
            &mut self.tree,
            &BTreeMap::new(),
            assets::Kind::Materials,
            &pick,
        );
        self.materials_slot = Some(s);
        s
    }

    /// The slot every texture gets its own slot under.
    fn textures_slot(&mut self) -> SlotId {
        if let Some(s) = self.textures_slot {
            return s;
        }
        let pick = AssetSlots::default().textures;
        let (s, _) = assets::slot(
            &mut self.tree,
            &BTreeMap::new(),
            assets::Kind::Textures,
            &pick,
        );
        self.textures_slot = Some(s);
        s
    }

    /// Makes the textures' and materials' slots from the project's picks (textures first): those on a bone
    /// (`on_bone`, once `bones` is filled), or the others.
    fn pick_slots(
        &mut self,
        slots: &AssetSlots,
        bones: &BTreeMap<String, SlotId>,
        on_bone: bool,
        warnings: &mut Vec<Warning>,
    ) {
        for (kind, at) in [
            (assets::Kind::Textures, &mut self.textures_slot),
            (assets::Kind::Materials, &mut self.materials_slot),
        ] {
            let pick = kind.pick(slots);
            if matches!(pick.slot, SlotRef::Bone { .. }) == on_bone {
                let (s, w) = assets::slot(&mut self.tree, bones, kind, pick);
                *at = Some(s);
                warnings.extend(w);
            }
        }
    }

    /// A PNG packed byte for byte, as a `StaticTexture2D` on its own slot under the textures' slot. Returns the
    /// texture component's ID (what a material's texture member refers to).
    pub fn texture(
        &mut self,
        name: &str,
        png: Vec<u8>,
        profile: ColorProfile,
        normal_map: bool,
    ) -> String {
        self.texture_with(
            name,
            png,
            &TextureOptions {
                profile,
                normal_map,
                clamp: false,
                uncompressed: false,
                preferred_format: None,
                crunch: true,
            },
        )
    }

    /// [`Self::texture`] with every option.
    pub fn texture_with(&mut self, name: &str, png: Vec<u8>, o: &TextureOptions) -> String {
        let (profile, normal_map) = (o.profile, o.normal_map);
        let wrap = if o.clamp { "Clamp" } else { "Repeat" };
        let url = self.assets.add(png);
        let parent = self.textures_slot();
        let slot = self.tree.add_item(parent, name);
        let mut c = self.tree.component(slot, "StaticTexture2D");
        c.value("URL", url)
            .value("FilterMode", Value::Null)
            .value("AnisotropicLevel", Value::Null)
            .value("Uncompressed", o.uncompressed)
            .value("DirectLoad", false)
            .value("ForceExactVariant", false)
            .value(
                "PreferredFormat",
                o.preferred_format.map_or(Value::Null, Value::from),
            )
            .value(
                "PreferredProfile",
                match profile {
                    ColorProfile::Srgb => "sRGB",
                    ColorProfile::Linear => "Linear",
                },
            )
            .value("MipMapBias", 0.0f32)
            .value("IsNormalMap", normal_map)
            .value("WrapModeU", wrap)
            .value("WrapModeV", wrap)
            .value("PowerOfTwoAlignThreshold", 0.05f32)
            .value("CrunchCompressed", o.crunch)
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

/// Makes the material components the renderers use, one per material name ([`materials::RepackMaterials`]).
pub trait Materials {
    /// Adds the material `name` (`None`: a submesh without material) to `slot` and returns its component ID.
    fn material(&mut self, b: &mut PackageBuilder, slot: SlotId, name: Option<&str>) -> String;
}

/// A plain white `PBS_Metallic` per material (task 022's placeholder; also a submesh without material).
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
    /// The bone slots of the renderer's `Bones`, in order.
    pub bones: Vec<SlotId>,
}

/// What [`build`] made, for task 023 to add to.
pub struct Built {
    pub builder: PackageBuilder,
    /// `Model` slot.
    pub model: SlotId,
    /// Bone name -> slot.
    pub bones: BTreeMap<String, SlotId>,
    /// Every dynamic bone collider sphere [`bones::add`] wrote.
    pub colliders: Vec<bones::BuiltSphere>,
    pub meshes: Vec<BuiltMesh>,
    /// Material name (`None` for a submesh without one) -> material component ID.
    pub materials: BTreeMap<Option<String>, String>,
    /// Material name -> its slot under the materials' one.
    pub material_slots: BTreeMap<Option<String>, SlotId>,
    /// What [`build_avatar`] left out or could not do (`warn-resonite-*`).
    pub warnings: Vec<Warning>,
    /// The menu items (toggles and sliders) [`build_avatar`] added.
    pub menu_items: usize,
    /// The top menu button's `ContextMenuItemSource.Color` member, when the package has a menu (the standard's
    /// `Avatar/Menu` colour).
    pub menu_color: Option<String>,
    /// The context menu's slot, when the package has a menu. Found by this, not by its name: a toggle can be called
    /// the same.
    pub menu: Option<SlotId>,
    /// The avatar setup's parts the standard points at; none without the avatar setup.
    pub avatar: Option<AvatarParts>,
}

/// The avatar setup's parts the avatar standard names (doc/resonite_avatar.md, the standard page).
#[derive(Debug, Clone, Default)]
pub struct AvatarParts {
    /// The proxies by their `BodyNode` name (`Head`, `LeftHand`, ...), in the order written.
    pub proxies: Vec<(String, SlotId)>,
    /// The tool anchors: point (`Tool`, `GrabArea`, `Toolshelf`), side (`Left` / `Right`), slot.
    pub anchors: Vec<(String, String, SlotId)>,
    /// The simplified collider's `Enabled` (driven by `VRIKAvatar`).
    pub simplified_collider: String,
    /// The first body collider's `Enabled` (`VRIKAvatar` drives them all alike).
    pub rig_collider: Option<String>,
    /// The Head Proxy's slot.
    pub head_proxy: SlotId,
    /// The Head Proxy's `AudioOutput` and `VisemeAnalyzer`.
    pub audio_output: String,
    pub analyzer: ComponentIds,
    /// Every `DirectVisemeDriver`'s `StrengthMultiplier`.
    pub viseme_strengths: Vec<String>,
}

/// Builds one package: every mesh of `model` that the variant keeps (doc/config/targets_variants.md, variants), the bones, the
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
    let mut warnings = Vec::new();
    let mut bones = BTreeMap::new();
    let slots = &config.resonite.assets;
    let has_materials = model
        .meshes
        .iter()
        .any(|m| !removed.contains(&m.name) && !m.materials.is_empty());
    if has_materials {
        b.pick_slots(slots, &bones, false, &mut warnings);
    }
    let root = b.tree.root();
    let model_slot = b.tree.add_slot(root, assets::MODEL_SLOT);

    // skeleton: the joints and their ancestors below the scene root, as slots
    let joints = model.joints();
    let mut node_slot: BTreeMap<usize, SlotId> = BTreeMap::new();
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

    if has_materials {
        b.pick_slots(slots, &bones, true, &mut warnings);
    }

    let mut built_meshes = Vec::new();
    let mut material_ids: BTreeMap<Option<String>, String> = BTreeMap::new();
    let mut material_slots: BTreeMap<Option<String>, SlotId> = BTreeMap::new();
    for m in &model.meshes {
        if removed.contains(&m.name) {
            continue;
        }
        for name in &m.materials {
            if !material_ids.contains_key(name) {
                let parent = b.materials_slot();
                let slot = b
                    .tree
                    .add_item(parent, name.as_deref().unwrap_or("Default"));
                let id = materials.material(&mut b, slot, name.as_deref());
                material_ids.insert(name.clone(), id);
                material_slots.insert(name.clone(), slot);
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
            bones: m.joints.iter().map(|j| node_slot[j]).collect(),
        });
    }
    Built {
        builder: b,
        model: model_slot,
        bones,
        colliders: Vec::new(),
        meshes: built_meshes,
        materials: material_ids,
        material_slots,
        warnings,
        menu_items: 0,
        menu_color: None,
        menu: None,
        avatar: None,
    }
}

/// What a package is made from besides the GLB: the derived data (materials' sides and blend, shape key sections)
/// and the repacked textures (`Repack::default()` for none).
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub derived: &'a DerivedData,
    pub repack: &'a Repack,
}

/// The whole package: meshes and bones ([`build`]), materials with their textures, toggles and sliders, dynamic
/// bones.
pub fn build_avatar(
    model: &glb::Model,
    config: &AvatarConfig,
    planned: &Planned<'_>,
    sources: Sources<'_>,
) -> Built {
    let mut mats = materials::RepackMaterials::new(config, sources.derived, sources.repack);
    let mut built = build(model, config, planned, &mut mats);
    let (items, mut w) = toggles::resolve(config, sources.derived, planned.variant, &built);
    // a material only a swap shows is made here
    for it in &items {
        for t in &it.targets {
            if let toggles::Target::Material { material, .. }
            | toggles::Target::TakeMaterial { material, .. } = t
                && !built.materials.contains_key(&Some(material.clone()))
            {
                let parent = built.builder.materials_slot();
                let slot = built.builder.tree.add_item(parent, material);
                let id = mats.material(&mut built.builder, slot, Some(material));
                built.materials.insert(Some(material.clone()), id);
                built.material_slots.insert(Some(material.clone()), slot);
            }
        }
    }
    built.warnings.append(&mut mats.warnings);
    built.warnings.append(&mut w);
    let style = toggles::MenuStyle::of(config);
    built.warnings.extend(toggles::icon_warning(&items, &style));
    toggles::add(&mut built, &items, &style);
    built.menu_items = items.len();
    let mut w = bones::add(&mut built, config, sources.derived);
    built.warnings.append(&mut w);
    // shape keys a toggle or slider drives: the face leaves them alone
    let driven: BTreeSet<(String, String)> = items
        .iter()
        .flat_map(|it| &it.targets)
        .filter_map(|t| match t {
            toggles::Target::Key { mesh, key, .. }
            | toggles::Target::SliderKey { mesh, key }
            | toggles::Target::TakeKey { mesh, key, .. } => Some((mesh.clone(), key.clone())),
            _ => None,
        })
        .collect();
    let mut w = avatar::add(
        &mut built,
        config,
        planned.variant,
        sources.derived,
        &driven,
    );
    built.warnings.append(&mut w);
    // material slots a toggle or cycler swaps: the standard's drivers leave them alone
    let swapped: BTreeSet<(String, usize)> = items
        .iter()
        .flat_map(|it| &it.targets)
        .filter_map(|t| match t {
            toggles::Target::Material { mesh, slot, .. }
            | toggles::Target::CyclerMaterial { mesh, slot, .. }
            | toggles::Target::TakeMaterial { mesh, slot, .. } => Some((mesh.clone(), *slot)),
            _ => None,
        })
        .collect();
    standard::add(&mut built, config, sources.derived, &swapped);
    custom::add(&mut built, config, sources.derived);
    built
}

/// The planned package of `variant` (its name; `None` for the base avatar). None when Resonite is not a target or
/// no variant of that name is built for Resonite.
pub fn planned_for<'a>(config: &'a AvatarConfig, variant: Option<&str>) -> Option<Planned<'a>> {
    plan(config)
        .into_iter()
        .find(|p| p.variant.map(|v| v.name.as_str()) == variant)
}

/// The slot tree the package of `variant` would contain, as a value: built exactly as [`write_all`] builds the
/// package (the same [`build_avatar`]), with nothing written. None as [`planned_for`]. The tree's assets (MeshX,
/// textures) are made too, since their `@packdb:///<sha256>` URLs are part of the tree.
pub fn package_tree(
    model: &glb::Model,
    config: &AvatarConfig,
    variant: Option<&str>,
    sources: Sources<'_>,
) -> Option<Built> {
    let planned = planned_for(config, variant)?;
    Some(build_avatar(model, config, &planned, sources))
}

/// The written packages and the writer's warnings (each once, in order).
#[derive(Debug, Default)]
pub struct Written {
    pub paths: Vec<PathBuf>,
    pub warnings: Vec<Warning>,
}

/// Writes every planned package of `config` from the GLB into `out_dir` (through a temp file and a rename) and
/// returns the written paths and warnings. Nothing when Resonite is not a target. `cancel` is checked between
/// packages.
pub fn write_all(
    glb_path: &Path,
    config: &AvatarConfig,
    sources: Sources<'_>,
    out_dir: &Path,
    time: &str,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<Written, ResoniteError> {
    let planned = plan(config);
    let mut out = Written::default();
    if planned.is_empty() {
        return Ok(out);
    }
    let model = glb::Model::read(glb_path)?;
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| ResoniteError::Write { path, source }
    };
    std::fs::create_dir_all(out_dir).map_err(io(out_dir))?;
    for p in &planned {
        if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
            return Err(ResoniteError::Cancelled);
        }
        let built = build_avatar(&model, config, p, sources);
        for w in &built.warnings {
            if !out.warnings.contains(w) {
                out.warnings.push(w.clone());
            }
        }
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
        out.paths.push(path);
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
