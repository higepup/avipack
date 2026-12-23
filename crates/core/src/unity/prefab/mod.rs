//! The avatar's prefabs: the Base prefab and one prefab variant per variant built for Unity (task 019;
//! doc/app_control.md, prefab variants; doc/unity_formats.md, prefabs and components).
//!
//! Both are finished Unity text YAML; no script runs in Unity.
//! - **Base** (`<avatar>.prefab`): a prefab variant of the FBX. It adds the Avatar Descriptor (visemes and
//!   eyelids from the config's shape key purposes, eye look and view position from `rules::avatar_setup`), one
//!   PhysBone per chain, one collider per collider, and one VRCFury component per toggle or slider built for
//!   Unity (`targets`) plus VRCFury menu features for the menu's look (task 056: a top menu every toggle goes in,
//!   icons, colours, submenu order; doc/mapping.md, menus). The descriptor, PhysBones and colliders are added
//!   components on stand-ins of the FBX's objects; the toggles are on objects of their own, one each, under an
//!   added `Toggles` object that follows the menu ([`MenuObjects`]). Its modifications set the
//!   Poiyomi material of every renderer slot, the rest state of the meshes and the blendshape rest weights.
//! - **Variants** (`<avatar> <variant>.prefab`): prefab variants of the Base. What the variant removes (and what
//!   left-out toggles remove there) is in `m_RemovedGameObjects`; a kept clone whose source is removed takes the
//!   source's place (its rest state, `AvatarConfig::clone_shown`), and the toggles act on it. Every component
//!   whose content differs from the Base's (toggle start states, actions moved to a clone, the descriptor's face
//!   mesh) is removed and added again with the variant's content, on the same object; the object of a toggle with
//!   nothing left to act on is removed.
//! - **Quest variants** (task 032): the same kind of prefab variant, with every renderer slot set to its material's
//!   Quest version (`unity::quest`, VRChat's mobile Toon Standard); toggles that swap materials swap in the Quest
//!   versions, and UV tile discard (Poiyomi only) is left out of their actions.
//!
//! Rest state: every toggle off (VRCFury applies a toggle's on state through its actions, also for one that
//! starts on). So a mesh a built toggle turns on is inactive in the prefab, one it turns off is active, and a
//! shape key a built toggle or slider drives rests at the toggle's off value (a slider at 0); the UV tile discard
//! of 018 matches (`poiyomi`, tiles hidden at rest). What a toggle left out of Unity leaves behind is baked in
//! (`AvatarConfig::baked`). A mesh hidden in Blender that no toggle drives stays inactive.
//!
//! File ids: the FBX's objects by Unity's generation 1 rule (`model_ids`), stand-ins by
//! `fileid::prefab_instance_object_id`, the app's own objects (PrefabInstances, components, VRCFury `rid`s) by a
//! hash of what they are ([`stable_id`]), so every export writes the same ids and a reimport keeps references to
//! them.

mod components;
mod takeover;
#[cfg(test)]
mod tests;

pub use takeover::{TAKEOVERS_FOLDER, TakeoverClip, clip_meta};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::config::{AvatarConfig, MeshClone, Platform, ShapeKeyPurpose, ToggleAction, Variant};
use crate::derived::{DerivedData, Mesh, ModelData, Severity, Subject, Warning};
use crate::model::export::Contents;
use crate::model::{decimate, uv_discard};
use crate::rules;
use crate::storage::fsutil;
use crate::targets::{CyclerField, ToggleRef};
use crate::unity::fileid::{prefab_instance_object_id, xxh64};
use crate::unity::meta::{MODEL_PREFAB_FILE_ID, yaml_str};
use crate::unity::model_ids::{FbxObjects, class, unity_names};
use crate::unity::poiyomi::MATERIAL_FILE_ID;
use crate::unity::{AvatarPackage, Meta, PackageError, UnityGuid};

use components::{Action, Collider, Component, Data, Descriptor, MenuFeature, PhysBone, VrcToggle};
pub use components::{
    COLLIDER_SCRIPT, DESCRIPTOR_SCRIPT, PHYSBONE_SCRIPT, SCRIPT_UNITY_VERSION, Script,
    VRCFURY_SCRIPT, VRCFURY_VERSION,
};

/// The prefab of the base avatar, or of a variant ([`Prefabs`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Prefab {
    /// The variant's name; `None` for the Base.
    pub variant: Option<String>,
    /// Path relative to the avatar folder (`<name>.prefab`); its file name is also the root's name.
    pub path: String,
    /// The prefab file.
    pub yaml: String,
}

/// The Base prefab and the variants built for Unity.
#[derive(Debug, Clone, PartialEq)]
pub struct Prefabs {
    pub base: Prefab,
    pub variants: Vec<Prefab>,
    /// The takeovers' clips (task 128): one per takeover and prefab, a variant's only where it differs from the
    /// Base's.
    pub clips: Vec<TakeoverClip>,
    pub warnings: Vec<Warning>,
}

/// What the prefabs are made from.
pub struct Input<'a> {
    pub derived: &'a DerivedData,
    pub config: &'a AvatarConfig,
    /// The exported scene (`export::Outcome::exported`): which meshes are in the FBX, skinned or not.
    pub exported: &'a Contents,
    /// GUID of the avatar FBX in the package.
    pub fbx_guid: UnityGuid,
    /// Material name -> its `.mat` GUID (`poiyomi::UnityMaterials::guids`).
    pub materials: &'a BTreeMap<String, UnityGuid>,
    /// Material name -> its Quest version's GUID (`quest::QuestMaterials::guids`); empty without Quest variants.
    pub quest_materials: &'a BTreeMap<String, UnityGuid>,
    /// Menu icon file (as `menu` names it) -> its texture's GUID ([`add_menu_icons`]); an icon not in it is left
    /// out.
    pub menu_icons: &'a BTreeMap<String, UnityGuid>,
    /// A takeover clip's path -> its GUID ([`add_to_package`] fills it from the package); a path not in it gets
    /// [`UnityGuid::for_avatar_asset`] of the avatar's name.
    pub clip_guids: &'a BTreeMap<String, UnityGuid>,
}

/// Warning codes (`locales/en/unity.ftl`).
pub mod codes {
    /// A toggle built for Unity acts on nothing that is in the avatar (`$toggle`): left out.
    pub const TOGGLE_EMPTY: &str = "warn-unity-toggle-empty";
    /// A PhysBone chain or collider sits on a bone the model does not have (`$bone`): left out.
    pub const BONE_MISSING: &str = "warn-unity-physbone-bone-missing";
    /// Every code.
    pub const ALL: &[&str] = &[TOGGLE_EMPTY, BONE_MISSING];
}

/// File name of the Base prefab (without `.prefab`): the avatar name made file-system safe.
pub fn base_name(config: &AvatarConfig) -> String {
    let n = fsutil::safe_file_name(&config.name);
    if config.name.trim().is_empty() || n.is_empty() {
        "Avatar".to_owned()
    } else {
        n
    }
}

/// The `.meta` of a prefab.
pub fn prefab_meta() -> Meta {
    Meta::Importer(
        "PrefabImporter:\n  externalObjects: {}\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n"
            .to_owned(),
    )
}

/// Path of the Base prefab relative to the avatar folder.
pub fn base_path(config: &AvatarConfig) -> String {
    format!("{}.prefab", base_name(config))
}

/// The prefabs of `input`; `base_guid` is the GUID of the Base prefab (at [`base_path`]), which the variants
/// reference. `None` when Unity is not a target or there is no model.
pub fn prefabs(input: &Input<'_>, base_guid: UnityGuid) -> Option<Prefabs> {
    let model = input.derived.model.as_ref()?;
    if !input.config.targets.has(Platform::Unity) {
        return None;
    }
    let cx = Cx::new(input, model);
    let mut warnings = Vec::new();
    let base_name = base_name(input.config);
    let clip_guid = |path: &str| {
        input
            .clip_guids
            .get(path)
            .copied()
            .unwrap_or_else(|| UnityGuid::for_avatar_asset(&input.config.name, path))
    };
    let mut clips: Vec<TakeoverClip> = Vec::new();
    let base_state = cx.state(None, &mut warnings, &base_name, &clip_guid, &mut clips);
    let base_path = base_path(input.config);
    let base = Prefab {
        variant: None,
        path: base_path,
        yaml: cx.base_yaml(&base_name, &base_state),
    };
    let mut taken = BTreeSet::from([base_name.to_lowercase()]);
    let mut variants = Vec::new();
    for v in input.config.variants_for(Platform::Unity) {
        if v.quest && !cx.tiles.is_empty() {
            warnings.push(Warning {
                severity: Severity::Info,
                code: crate::unity::quest::codes::UV_DISCARD.into(),
                args: BTreeMap::from([("variant".to_owned(), v.name.clone())]),
                subject: None,
            });
        }
        let mut ignored = Vec::new();
        let name = unique_name(
            &format!("{base_name} {}", fsutil::safe_file_name(&v.name)),
            &mut taken,
        );
        let state = cx.state(Some(v), &mut ignored, &name, &clip_guid, &mut clips);
        variants.push(Prefab {
            variant: Some(v.name.clone()),
            path: format!("{name}.prefab"),
            yaml: cx.variant_yaml(&name, v, &state, &base_state, base_guid),
        });
    }
    Some(Prefabs {
        base,
        variants,
        clips,
        warnings,
    })
}

/// The folder of the menu icons in the avatar folder.
pub const MENU_ICONS_FOLDER: &str = "Menu icons";

/// Adds the menu icons `menu` names to `pkg` as textures (`Menu icons/<file name>.png`, read and scaled by
/// [`crate::menu::read_icons`]; one that can't be read is left out, `menu::check` warns about it) and returns
/// icon file -> texture GUID, for [`Input::menu_icons`]. Only when Unity is a target.
pub fn add_menu_icons(
    pkg: &mut AvatarPackage,
    config: &AvatarConfig,
) -> Result<BTreeMap<String, UnityGuid>, PackageError> {
    let mut out = BTreeMap::new();
    if !config.targets.has(Platform::Unity) {
        return Ok(out);
    }
    let mut taken = BTreeSet::new();
    for (file, icon) in crate::menu::read_icons(&config.menu) {
        let stem = std::path::Path::new(&file)
            .file_stem()
            .map(|s| fsutil::safe_file_name(&s.to_string_lossy()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Icon".to_owned());
        let name = unique_name(&stem, &mut taken);
        let guid = pkg.add_asset(
            &format!("{MENU_ICONS_FOLDER}/{name}.png"),
            icon.png,
            crate::unity::meta::menu_icon_meta(config),
        )?;
        out.insert(file, guid);
    }
    Ok(out)
}

/// Adds the prefabs to `pkg` (next to the FBX and materials the input names). `None` when [`prefabs`] makes none.
pub fn add_to_package(
    pkg: &mut AvatarPackage,
    input: &Input<'_>,
) -> Result<Option<Prefabs>, PackageError> {
    let base_guid = pkg.guid(&base_path(input.config))?;
    // the takeovers' clips get the package's GUIDs (an existing project's, else the avatar's own rule)
    let mut clip_guids = BTreeMap::new();
    if let Some(made) = prefabs(input, base_guid) {
        for c in &made.clips {
            clip_guids.insert(c.path.clone(), pkg.guid(&c.path)?);
        }
    }
    let input = Input {
        clip_guids: &clip_guids,
        ..*input
    };
    let Some(made) = prefabs(&input, base_guid) else {
        return Ok(None);
    };
    for p in std::iter::once(&made.base).chain(&made.variants) {
        pkg.add_asset(&p.path, p.yaml.clone(), prefab_meta())?;
    }
    for c in &made.clips {
        pkg.add_asset(&c.path, c.yaml.clone(), clip_meta())?;
    }
    Ok(Some(made))
}

fn unique_name(base: &str, taken: &mut BTreeSet<String>) -> String {
    let mut n = 1;
    loop {
        let name = if n == 1 {
            base.to_owned()
        } else {
            format!("{base} {n}")
        };
        if taken.insert(name.to_lowercase()) {
            return name;
        }
        n += 1;
    }
}

/// A 64-bit id for one of the app's own objects in a prefab, from what it is (`key`): positive, never 0, the
/// same on every export.
pub fn stable_id(key: &str) -> i64 {
    let h = (xxh64(key.as_bytes(), 0x6176_6970_6163_6b21) as i64) & i64::MAX;
    if h == 0 { 1 } else { h }
}

// ---------------------------------------------------------------- objects

/// An object of the FBX, by its Blender name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Obj {
    Root,
    Bone(String),
    Mesh(String),
    /// One of the app's own objects that hold the toggles ([`MenuObject`]), by its key.
    Menu(String),
}

/// An empty object the prefab adds for the toggles.
#[derive(Debug, Clone, PartialEq)]
struct MenuObject {
    /// What the object is (its ids are made from it).
    key: String,
    /// The key of the object it is in; `None`: in the avatar's root.
    parent: Option<String>,
    name: String,
}

/// The objects of a prefab's toggles: `Toggles` in the root, one object per submenu in it and one per toggle,
/// nested like the menu (a cycler is a submenu of its options). VRCFury orders a menu by its components' order in
/// the hierarchy; objects are made in the menu's order.
struct MenuObjects {
    root_name: String,
    objects: Vec<MenuObject>,
}

impl MenuObjects {
    const ROOT: &'static str = "toggles";

    fn object(&mut self, key: String, parent: Option<&str>, name: &str) -> String {
        if !self.objects.iter().any(|o| o.key == key) {
            // a slash in an object's name would read as a path in Unity's animations
            let name = name.replace("\\/", "/").replace('/', "-");
            self.objects.push(MenuObject {
                key: key.clone(),
                parent: parent.map(str::to_owned),
                name: if name.trim().is_empty() {
                    "Toggle".to_owned()
                } else {
                    name
                },
            });
        }
        key
    }

    /// The object every other one is in.
    fn root(&mut self) -> Obj {
        let name = self.root_name.clone();
        Obj::Menu(self.object(Self::ROOT.to_owned(), None, &name))
    }

    /// The object of the toggle `component` (its component's key).
    fn toggle(&mut self, toggle: &VrcToggle, component: &str) -> Obj {
        self.root();
        let mut parent = Self::ROOT.to_owned();
        for (i, name) in toggle.menu.iter().enumerate() {
            let key = format!("{}\0menu\0{}", Self::ROOT, toggle.menu[..=i].join("/"));
            parent = self.object(key, Some(&parent), name);
        }
        let key = format!("{}\0item\0{component}", Self::ROOT);
        Obj::Menu(self.object(key, Some(&parent), &toggle.label))
    }
}

/// Something a prefab references or modifies.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Target {
    Go(Obj),
    Transform(Obj),
    Renderer(String),
    /// One of the app's components, by its key.
    Component(String),
}

/// What everything is computed from.
struct Cx<'a> {
    derived: &'a DerivedData,
    model: &'a ModelData,
    config: &'a AvatarConfig,
    objects: FbxObjects,
    fbx_guid: UnityGuid,
    materials: &'a BTreeMap<String, UnityGuid>,
    quest_materials: &'a BTreeMap<String, UnityGuid>,
    menu_icons: &'a BTreeMap<String, UnityGuid>,
    /// Name of the object the toggles are in: `Toggles`, numbered when the model has an object of that name.
    toggles_name: String,
    /// Meshes and clones in the FBX, in export order, with the derived mesh (a clone's source).
    meshes: Vec<(String, &'a Mesh)>,
    /// Per mesh in the FBX: the Blender slot of each submesh Unity makes ([`submesh_slots`]).
    submeshes: BTreeMap<&'a str, Vec<usize>>,
    clones: BTreeMap<&'a str, &'a MeshClone>,
    /// Mesh -> UV tile discard: key -> (row, column). Only meshes whose layer Poiyomi can read.
    tiles: BTreeMap<String, BTreeMap<String, (u32, u32)>>,
    setup: rules::AvatarSetup,
}

/// The rest state and components of one prefab (the Base or a variant).
struct State {
    present: BTreeSet<String>,
    removed: BTreeSet<String>,
    active: BTreeMap<String, bool>,
    /// (mesh, blendshape index) -> weight (0-100).
    weights: BTreeMap<(String, usize), f32>,
    /// (mesh, FBX material slot) -> material name.
    materials: BTreeMap<(String, usize), String>,
    components: Vec<Component>,
    /// The toggles' objects, parents first.
    objects: Vec<MenuObject>,
    /// A Quest variant: its materials are the Quest versions.
    quest: bool,
}

impl<'a> Cx<'a> {
    fn new(input: &Input<'a>, model: &'a ModelData) -> Self {
        let config = input.config;
        let names = unity_names(model, config);
        let objects = FbxObjects::new(input.exported, &names);
        let in_fbx: BTreeSet<&str> = input
            .exported
            .meshes
            .iter()
            .map(|m| m.name.as_str())
            .collect();
        let meshes = decimate::plan(model, config)
            .0
            .exported(model, config)
            .into_iter()
            .filter(|(n, _)| in_fbx.contains(n.as_str()))
            .collect();
        let meshes: Vec<(String, &Mesh)> = meshes;
        let submeshes = input
            .exported
            .meshes
            .iter()
            .filter_map(|e| {
                let (_, mesh) = meshes.iter().find(|(n, _)| *n == e.name)?;
                Some((e.name.as_str(), submesh_slots(mesh, &e.submeshes)))
            })
            .collect();
        let tiles = uv_discard::plan(model, config)
            .0
            .into_iter()
            .filter(|p| p.uv_channel <= uv_discard::MAX_UV_CHANNEL)
            .map(|p| {
                let t = p
                    .tiles
                    .into_iter()
                    .map(|t| (t.key, (t.row, t.column)))
                    .collect();
                (p.mesh, t)
            })
            .collect();
        let mut taken: BTreeSet<String> = input
            .exported
            .meshes
            .iter()
            .filter_map(|m| objects.mesh_name(&m.name))
            .chain(objects.armature_name())
            .map(str::to_lowercase)
            .collect();
        let toggles_name = unique_name("Toggles", &mut taken);
        let face = face_mesh(config);
        let (setup, _) = rules::avatar_setup(model, face);
        Self {
            derived: input.derived,
            model,
            config,
            objects,
            fbx_guid: input.fbx_guid,
            materials: input.materials,
            quest_materials: input.quest_materials,
            menu_icons: input.menu_icons,
            toggles_name,
            meshes,
            submeshes,
            clones: config.clones.iter().map(|c| (c.name.as_str(), c)).collect(),
            tiles,
            setup,
        }
    }

    /// The `.mat` GUID of a material, its Quest version in a Quest variant.
    fn material_guid(&self, name: &str, quest: bool) -> Option<UnityGuid> {
        if quest {
            self.quest_materials.get(name).copied()
        } else {
            self.materials.get(name).copied()
        }
    }

    fn mesh(&self, name: &str) -> Option<&'a Mesh> {
        self.meshes.iter().find(|(n, _)| n == name).map(|(_, m)| *m)
    }

    /// The key's index in the FBX mesh: baked keys (task 086) are not in it. `None` for a baked key too.
    fn key_index(&self, mesh: &str, key: &str) -> Option<usize> {
        let m = self.mesh(mesh)?;
        m.shape_keys
            .iter()
            .filter(|k| !self.config.bakes_key(&m.name, &k.name))
            .position(|k| k.name == key)
    }

    /// Unity's renderer slot (submesh) of a Blender slot; `None` for an empty slot or one no face uses.
    fn fbx_slot(&self, mesh: &str, slot: u32) -> Option<usize> {
        let slots = &self.mesh(mesh)?.material_slots;
        let material = slots.get(slot as usize)?.as_ref()?;
        self.submeshes
            .get(mesh)?
            .iter()
            .position(|s| slots[*s].as_ref() == Some(material))
    }

    /// The meshes present in the prefab an action on `mesh` acts on.
    fn targets(
        &self,
        mesh: &str,
        variant: Option<&Variant>,
        present: &BTreeSet<String>,
    ) -> Vec<String> {
        self.config
            .acted_on(mesh, variant)
            .into_iter()
            .filter(|m| present.contains(m))
            .collect()
    }

    fn state(
        &self,
        variant: Option<&Variant>,
        warnings: &mut Vec<Warning>,
        prefab: &str,
        clip_guid: &dyn Fn(&str) -> UnityGuid,
        clips: &mut Vec<TakeoverClip>,
    ) -> State {
        let config = self.config;
        let removed = config.removed_for(Platform::Unity, variant);
        let present: BTreeSet<String> = self
            .meshes
            .iter()
            .map(|(n, _)| n.clone())
            .filter(|n| !removed.contains(n))
            .collect();
        let built = config.built_toggles(Platform::Unity);

        // active at rest: built toggles' off state, left-out toggles' start state, else the mesh's own
        let mut active = BTreeMap::new();
        for t in &built {
            if let ToggleRef::Toggle(t) = t {
                for a in &t.actions {
                    if let ToggleAction::Mesh { mesh, on } = a {
                        for m in self.targets(mesh, variant, &present) {
                            active.entry(m).or_insert(!on);
                        }
                    }
                }
            }
        }
        // a cycler's meshes rest as its start option shows them (what it doesn't set: the opposite of what the
        // other options set, `CyclerField`; left unset when they don't agree: the mesh's own state, below)
        let mut cycler_meshes = BTreeSet::new();
        for t in &built {
            if let ToggleRef::Cycler(t) = t {
                for f in config.cycler_fields(t, variant) {
                    if let CyclerField::Mesh { mesh, shown } = f
                        && present.contains(&mesh)
                    {
                        if let Some(on) = shown[t.start()] {
                            active.entry(mesh.clone()).or_insert(on);
                        }
                        cycler_meshes.insert(mesh);
                    }
                }
            }
        }
        let mut driven: BTreeSet<String> = active.keys().cloned().collect();
        driven.extend(cycler_meshes);
        for t in config.all_toggles() {
            if config.builds(t, Platform::Unity) {
                continue;
            }
            if let ToggleRef::Toggle(t) = t {
                for a in &t.actions {
                    if let ToggleAction::Mesh { mesh, on } = a {
                        let shown = t.default_on == *on;
                        for m in self.targets(mesh, variant, &present) {
                            if driven.contains(&m) {
                                continue;
                            }
                            if shown {
                                active.insert(m, true);
                            } else {
                                active.entry(m).or_insert(false);
                            }
                        }
                    }
                }
            }
        }
        for name in &present {
            if active.contains_key(name) {
                continue;
            }
            active.insert(name.clone(), self.own_shown(name, variant));
        }

        // blendshape rest weights
        let mut weights = BTreeMap::new();
        let set =
            |weights: &mut BTreeMap<(String, usize), f32>, mesh: &str, key: &str, value: f32| {
                for m in self.targets(mesh, variant, &present) {
                    if let Some(i) = self.key_index(&m, key) {
                        weights.entry((m, i)).or_insert(value * 100.0);
                    }
                }
            };
        for t in &built {
            match t {
                ToggleRef::Slider { mesh, key, .. } => set(&mut weights, mesh, key, 0.0),
                // at rest the start option's values (its toggle starts on)
                ToggleRef::Cycler(t) => {
                    for f in config.cycler_fields(t, variant) {
                        if let CyclerField::Key { mesh, key, values } = f
                            && present.contains(&mesh)
                            && let Some(i) = self.key_index(&mesh, &key)
                        {
                            weights
                                .entry((mesh, i))
                                .or_insert(values[t.start()] * 100.0);
                        }
                    }
                }
                ToggleRef::Toggle(t) => {
                    for a in &t.actions {
                        if let ToggleAction::ShapeKey {
                            mesh,
                            key,
                            off_value,
                            ..
                        } = a
                        {
                            set(&mut weights, mesh, key, *off_value);
                        }
                    }
                }
                // a takeover sets nothing at rest
                ToggleRef::Takeover(_) => {}
            }
        }
        let baked = config.baked(Platform::Unity, variant);
        for ((m, k), value) in &baked.shape_keys {
            if present.contains(m)
                && let Some(i) = self.key_index(m, k)
            {
                weights.entry((m.clone(), i)).or_insert(value * 100.0);
            }
        }

        // materials
        let mut materials = BTreeMap::new();
        for name in &present {
            if let Some(mesh) = self.mesh(name) {
                for i in 0..mesh.material_slots.len() {
                    if let Some(m) = self.own_material(name, i) {
                        materials.insert((name.clone(), i), m.to_owned());
                    }
                }
            }
        }
        for t in &built {
            if let ToggleRef::Cycler(t) = t {
                for f in config.cycler_fields(t, variant) {
                    if let CyclerField::Material {
                        mesh,
                        slot,
                        materials: shown,
                    } = f
                        && present.contains(&mesh)
                        && let Some(material) = &shown[t.start()]
                        && let Some(i) = self.fbx_slot(&mesh, slot)
                    {
                        materials.insert((mesh, i), material.clone());
                    }
                }
            }
        }
        for ((m, slot), material) in &baked.materials {
            if present.contains(m)
                && let Some(i) = self.fbx_slot(m, *slot)
            {
                materials.insert((m.clone(), i), material.clone());
            }
        }

        let mut components = Vec::new();
        components.push(Component {
            key: "descriptor".into(),
            owner: Obj::Root,
            data: Data::Descriptor(Box::new(self.descriptor(variant, &present))),
        });
        let bones: BTreeSet<&str> = self
            .model
            .armature
            .iter()
            .flat_map(|a| a.bones.iter().map(|b| b.name.as_str()))
            .collect();
        let has_bone = |b: &str| bones.contains(b) && self.objects.bone(b).is_some();
        let colliders: Vec<&crate::config::PhysBoneCollider> = config
            .physbones
            .colliders
            .iter()
            .filter(|c| {
                let ok = has_bone(&c.bone);
                if !ok {
                    warnings.push(bone_missing(&c.bone));
                }
                ok
            })
            .collect();
        for chain in config.built_chains(self.derived) {
            if !has_bone(&chain.root_bone) {
                warnings.push(bone_missing(&chain.root_bone));
                continue;
            }
            let ignored: Vec<String> = chain
                .ignored_bones
                .iter()
                .filter(|b| has_bone(b))
                .cloned()
                .collect();
            let has_children = self.model.armature.iter().flat_map(|a| &a.bones).any(|b| {
                b.parent.as_deref() == Some(chain.root_bone.as_str()) && !ignored.contains(&b.name)
            });
            components.push(Component {
                key: format!("physbone\0{}", chain.root_bone),
                owner: Obj::Bone(chain.root_bone.clone()),
                data: Data::PhysBone(Box::new(PhysBone {
                    root: chain.root_bone.clone(),
                    ignored,
                    settings: chain.settings.clone(),
                    colliders: chain
                        .colliders
                        .iter()
                        .filter(|n| colliders.iter().any(|c| &c.name == *n))
                        .map(|n| format!("collider\0{n}"))
                        .collect(),
                    // a chain of one bone needs an end point to move; the bone's length is not known, so a
                    // short one along the bone
                    endpoint: if has_children {
                        [0.0; 3]
                    } else {
                        [0.0, 0.1, 0.0]
                    },
                })),
            });
        }
        for c in &colliders {
            components.push(Component {
                key: format!("collider\0{}", c.name),
                owner: Obj::Bone(c.bone.clone()),
                data: Data::Collider(Collider {
                    shape: c.shape.clone(),
                    offset: c.offset,
                }),
            });
        }
        let mut objects = MenuObjects {
            root_name: self.toggles_name.clone(),
            objects: Vec::new(),
        };
        let places = crate::menu::order::Places::of(config, self.derived);
        // the toggles in the menu's order: VRCFury adds each one's button in turn, and a submenu with its first one
        let mut in_menu = built.clone();
        in_menu.sort_by_key(|t| places.get(t));
        // each button's path with its place in the menu, in the order VRCFury adds them
        let mut buttons: Vec<(String, Vec<usize>)> = Vec::new();
        for t in &in_menu {
            if let ToggleRef::Takeover(_) = t {
                continue;
            }
            if let ToggleRef::Cycler(c) = t {
                for (i, toggle) in self
                    .cycler_toggles(c, variant, &present)
                    .into_iter()
                    .enumerate()
                {
                    let key = format!("cycler\0{}\0{i}", c.label);
                    let mut place = places.get(t);
                    place.push(i);
                    buttons.push((toggle.name.clone(), place));
                    components.push(Component {
                        owner: objects.toggle(&toggle, &key),
                        key,
                        data: Data::Toggle(toggle),
                    });
                }
                continue;
            }
            let toggle = self.toggle(*t, variant, &present);
            if toggle.actions.is_empty() {
                warnings.push(Warning {
                    severity: Severity::Warning,
                    code: codes::TOGGLE_EMPTY.into(),
                    args: BTreeMap::from([("toggle".to_owned(), toggle.name.clone())]),
                    subject: None,
                });
                continue;
            }
            let key = match t {
                ToggleRef::Toggle(t) => format!("toggle\0{}", t.label),
                _ => format!("key\0{}", t.id()),
            };
            buttons.push((toggle.name.clone(), places.get(t)));
            components.push(Component {
                owner: objects.toggle(&toggle, &key),
                key,
                data: Data::Toggle(toggle),
            });
        }
        // the takeovers after every other toggle, the lowest in their order first (doc/mapping.md, takeovers)
        for t in self.unity_takeovers() {
            let Some((toggle, clip)) =
                self.takeover_toggle(t, variant, &present, prefab, clip_guid)
            else {
                warnings.push(Warning {
                    severity: Severity::Warning,
                    code: codes::TOGGLE_EMPTY.into(),
                    args: BTreeMap::from([("toggle".to_owned(), t.label.clone())]),
                    subject: None,
                });
                continue;
            };
            // a clip the same as one made before (the Base's, in a variant) is used again
            let toggle = match clips.iter().find(|c| c.yaml == clip.yaml) {
                Some(same) => VrcToggle {
                    actions: vec![Action::Clip {
                        guid: clip_guid(&same.path),
                    }],
                    ..toggle
                },
                None => {
                    clips.push(clip);
                    toggle
                }
            };
            let key = format!("takeover\0{}", t.label);
            buttons.push((toggle.name.clone(), places.get(&ToggleRef::Takeover(t))));
            components.push(Component {
                owner: objects.takeover(&toggle, &key),
                key,
                data: Data::Toggle(toggle),
            });
        }
        let menus: Vec<Vec<String>> = components
            .iter()
            .filter_map(|c| match &c.data {
                Data::Toggle(t) => Some(t.menu.clone()),
                _ => None,
            })
            .collect();
        if !menus.is_empty() {
            components.extend(self.menu_features(&menus, &buttons, &objects.root()));
        }
        State {
            present,
            removed,
            active,
            weights,
            materials,
            components,
            objects: objects.objects,
            quest: variant.is_some_and(|v| v.quest),
        }
    }

    fn descriptor(&self, variant: Option<&Variant>, present: &BTreeSet<String>) -> Descriptor {
        let face = face_mesh(self.config);
        let visemes = face.as_ref().and_then(|face| {
            let target = self.targets(face, variant, present).into_iter().next()?;
            let names = crate::config::Viseme::ALL.map(|v| {
                self.config
                    .shape_keys
                    .iter()
                    .find(|s| {
                        &s.mesh == face
                            && matches!(s.purpose, ShapeKeyPurpose::Viseme { viseme } if viseme == v)
                    })
                    .map(|s| s.key.clone())
            });
            Some((target, names))
        });
        let blink = self
            .config
            .shape_keys
            .iter()
            .filter(|s| {
                matches!(
                    s.purpose,
                    ShapeKeyPurpose::Eyelid {
                        eyelid: crate::config::Eyelid::Blink
                    }
                )
            })
            .min_by_key(|s| Some(&s.mesh) != face.as_ref());
        let eyelids = blink.and_then(|s| {
            let target = self.targets(&s.mesh, variant, present).into_iter().next()?;
            let index = self.key_index(&target, &s.key)?;
            Some((target, [index as i32, -1, -1]))
        });
        let eyes = match (&self.setup.eye_left, &self.setup.eye_right) {
            (Some(l), Some(r))
                if self.objects.bone(l).is_some() && self.objects.bone(r).is_some() =>
            {
                Some((l.clone(), r.clone()))
            }
            _ => None,
        };
        // armature space, Blender axes (Z up, -Y forward) -> the avatar root in Unity (Y up, +Z forward, X
        // mirrored by the FBX axis conversion)
        let view = self
            .setup
            .view_position
            .map_or([0.0, 1.6, 0.2], |[x, y, z]| [-x, z, -y]);
        Descriptor {
            view,
            visemes,
            eyes,
            eyelids,
        }
    }

    fn toggle(
        &self,
        t: ToggleRef<'_>,
        variant: Option<&Variant>,
        present: &BTreeSet<String>,
    ) -> VrcToggle {
        let mut actions = Vec::new();
        let quest = variant.is_some_and(|v| v.quest);
        let shape_key =
            |actions: &mut Vec<Action>, mesh: &str, key: &str, off: f32, on: f32, discard: bool| {
                for m in self.targets(mesh, variant, present) {
                    if self.key_index(&m, key).is_none() {
                        continue;
                    }
                    actions.push(Action::BlendShape {
                        mesh: m.clone(),
                        key: key.to_owned(),
                        value: on * 100.0,
                    });
                    if discard
                        && !quest
                        && (on > 0.0) != (off > 0.0)
                        && let Some((row, column)) = self.tiles.get(&m).and_then(|t| t.get(key))
                    {
                        actions.push(Action::Property {
                            mesh: m.clone(),
                            property: format!("_UDIMDiscardRow{row}_{column}"),
                            value: if on > 0.0 { 1.0 } else { 0.0 },
                        });
                    }
                }
            };
        let (label, menu, saved, slider, default_on, default_slider, exclusive) = match t {
            // built by `cycler_toggles`
            ToggleRef::Cycler(_) => unreachable!("a cycler is built as one toggle per option"),
            // built by `takeover_toggle`
            ToggleRef::Takeover(_) => unreachable!("a takeover is built by takeover_toggle"),
            ToggleRef::Toggle(toggle) => {
                for a in &toggle.actions {
                    match a {
                        ToggleAction::Mesh { mesh, on } => {
                            for m in self.targets(mesh, variant, present) {
                                actions.push(Action::Object { mesh: m, on: *on });
                            }
                        }
                        ToggleAction::ShapeKey {
                            mesh,
                            key,
                            off_value,
                            on_value,
                            uv_discard,
                        } => shape_key(&mut actions, mesh, key, *off_value, *on_value, *uv_discard),
                        ToggleAction::Material {
                            mesh,
                            slot,
                            material,
                        } => {
                            let Some(guid) = self.material_guid(material, quest) else {
                                continue;
                            };
                            for m in self.targets(mesh, variant, present) {
                                if let Some(index) = self.fbx_slot(&m, *slot) {
                                    actions.push(Action::Material {
                                        mesh: m,
                                        index,
                                        guid,
                                    });
                                }
                            }
                        }
                    }
                }
                // VRCFury takes the names between commas as one tag each
                let tags = toggle.exclusive_groups().join(", ");
                (
                    toggle.label.clone(),
                    toggle.menu.clone(),
                    toggle.saved,
                    false,
                    toggle.default_on,
                    0.0,
                    (!tags.is_empty()).then_some(tags),
                )
            }
            ToggleRef::Slider { mesh, key, slider } => {
                shape_key(&mut actions, mesh, key, 0.0, 1.0, false);
                let label = if slider.label.is_empty() {
                    key.to_owned()
                } else {
                    slider.label.clone()
                };
                (
                    label,
                    self.menu(&slider.menu, mesh, key),
                    slider.saved,
                    true,
                    false,
                    slider.default_value,
                    None,
                )
            }
        };
        let default_on = if slider {
            default_on
        } else {
            self.config
                .starts_on(t, variant, Platform::Unity)
                .unwrap_or(default_on)
        };
        let menu = crate::menu::split_path(&menu);
        let mut path: Vec<String> = self.top_menu().into_iter().collect();
        path.extend(menu.iter().cloned());
        path.push(label.clone());
        VrcToggle {
            name: path.join("/"),
            menu,
            label,
            saved,
            slider,
            default_on,
            default_slider,
            exclusive,
            exclusive_off_state: false,
            exit_time: false,
            actions,
        }
    }

    /// Whether a mesh or clone of the prefab is shown when no toggle or cycler sets it: not hidden in Blender, and
    /// a clone only where it is shown ([`AvatarConfig::clone_shown`]).
    fn own_shown(&self, name: &str, variant: Option<&Variant>) -> bool {
        let hidden = self.mesh(name).is_some_and(|m| m.hidden);
        match self.clones.get(name) {
            Some(c) => self.config.clone_shown(c, variant) && !hidden,
            None => !hidden,
        }
    }

    /// The material in an FBX slot of a mesh as it is in the model (`index` the FBX slot).
    fn own_material(&self, mesh: &str, index: usize) -> Option<&'a str> {
        let slot = *self.submeshes.get(mesh)?.get(index)?;
        self.mesh(mesh)?.material_slots.get(slot)?.as_deref()
    }

    /// A cycler's VRCFury toggles (doc/mapping.md, cyclers): a submenu named after it with one toggle per option,
    /// all with one exclusive tag; the start option starts on and is the tag's off state, so turning the current
    /// option off goes back to it. Every option sets every field the cycler drives (what it doesn't set: the
    /// opposite of what the other options set, see `CyclerField`; when they don't agree the key's default value
    /// and the mesh's own state; the slot's own material). An option with nothing left in the
    /// variant still gets its toggle, which does nothing.
    fn cycler_toggles(
        &self,
        t: &crate::config::Toggle,
        variant: Option<&Variant>,
        present: &BTreeSet<String>,
    ) -> Vec<VrcToggle> {
        let quest = variant.is_some_and(|v| v.quest);
        let fields = self.config.cycler_fields(t, variant);
        let mut menu = crate::menu::split_path(&t.menu);
        menu.push(t.label.clone());
        let mut base: Vec<String> = self.top_menu().into_iter().collect();
        base.extend(menu.iter().cloned());
        let start = t.start();
        t.options
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let mut actions = Vec::new();
                for f in &fields {
                    match f {
                        CyclerField::Mesh { mesh, shown } if present.contains(mesh) => {
                            let on = shown[i].unwrap_or_else(|| self.own_shown(mesh, variant));
                            actions.push(Action::Object {
                                mesh: mesh.clone(),
                                on,
                            });
                        }
                        CyclerField::Key { mesh, key, values } if present.contains(mesh) => {
                            if self.key_index(mesh, key).is_some() {
                                actions.push(Action::BlendShape {
                                    mesh: mesh.clone(),
                                    key: key.clone(),
                                    value: values[i] * 100.0,
                                });
                            }
                        }
                        CyclerField::Material {
                            mesh,
                            slot,
                            materials,
                        } if present.contains(mesh) => {
                            let Some(index) = self.fbx_slot(mesh, *slot) else {
                                continue;
                            };
                            let name = materials[i]
                                .as_deref()
                                .or_else(|| self.own_material(mesh, index));
                            if let Some(guid) = name.and_then(|n| self.material_guid(n, quest)) {
                                actions.push(Action::Material {
                                    mesh: mesh.clone(),
                                    index,
                                    guid,
                                });
                            }
                        }
                        _ => {}
                    }
                }
                let mut path = base.clone();
                path.push(o.name.clone());
                VrcToggle {
                    name: path.join("/"),
                    menu: menu.clone(),
                    label: o.name.clone(),
                    saved: t.saved,
                    slider: false,
                    default_on: i == start,
                    default_slider: 0.0,
                    exclusive: Some(format!("cycler {}", t.label.replace(',', " "))),
                    exclusive_off_state: i == start,
                    exit_time: false,
                    actions,
                }
            })
            .collect()
    }

    /// The submenu every toggle goes in when the top menu has a look (VRChat's root menu has no name, icon or
    /// colour of its own): the top menu's name, `/` escaped for VRCFury. `None` without a look.
    fn top_menu(&self) -> Option<String> {
        (!self.config.menu.top.is_empty())
            .then(|| crate::menu::top_label(self.config).replace('/', "\\/"))
    }

    /// The VRCFury menu features for the menus the toggles of a prefab use (`menus`: each toggle's submenu path,
    /// in component order): the icons (`SetIcon`), the colours as a rich text rename (`MoveMenuItem` to
    /// `<color=#rrggbb>name<\/color>`, innermost first) and the order where VRCFury's own is another
    /// (`ReorderMenuItem`, [`reorders`]). A submenu no toggle uses gets nothing. All are on `owner`
    /// (the `Toggles` object), not on their submenus' objects: the renames have to go innermost first, and the
    /// hierarchy's order is outermost first.
    fn menu_features(
        &self,
        menus: &[Vec<String>],
        buttons: &[(String, Vec<usize>)],
        owner: &Obj,
    ) -> Vec<Component> {
        let menu = &self.config.menu;
        let top = self.top_menu();
        let mut out = Vec::new();
        let full = |p: &[String]| -> String {
            top.iter()
                .cloned()
                .chain(p.iter().cloned())
                .collect::<Vec<_>>()
                .join("/")
        };
        // every submenu in use, parents first, in first-use order
        let mut used: Vec<Vec<String>> = Vec::new();
        for m in menus {
            for n in 1..=m.len() {
                if !used.iter().any(|u| u.as_slice() == &m[..n]) {
                    used.push(m[..n].to_vec());
                }
            }
        }
        let mut push = |key: String, feature: MenuFeature| {
            out.push(Component {
                key: format!("menu\0{key}"),
                owner: owner.clone(),
                data: Data::Menu(feature),
            });
        };
        let colored =
            |name: &str, rgb: [u8; 3]| format!("<color={}>{name}<\\/color>", crate::menu::hex(rgb));
        // icons
        if let Some(top) = &top
            && let Some(guid) = self.menu_icons.get(&menu.top.icon)
        {
            push(
                format!("icon\0{top}"),
                MenuFeature::SetIcon {
                    path: top.clone(),
                    texture: *guid,
                },
            );
        }
        for p in &used {
            if let Some((_, s)) = crate::menu::submenu(menu, p)
                && let Some(guid) = self.menu_icons.get(&s.icon)
            {
                push(
                    format!("icon\0{}", full(p)),
                    MenuFeature::SetIcon {
                        path: full(p),
                        texture: *guid,
                    },
                );
            }
        }
        for (path, position) in reorders(buttons) {
            push(
                format!("order\0{path}"),
                MenuFeature::Reorder { path, position },
            );
        }
        // colours, innermost first, the top menu last
        let mut deepest = used.clone();
        deepest.sort_by_key(|p| std::cmp::Reverse(p.len()));
        for p in &deepest {
            if let Some((_, s)) = crate::menu::submenu(menu, p)
                && let Some(rgb) = s.rgb()
            {
                let name = &p[p.len() - 1];
                let mut to: Vec<String> = top.iter().cloned().collect();
                to.extend(p[..p.len() - 1].iter().cloned());
                to.push(colored(name, rgb));
                push(
                    format!("color\0{}", full(p)),
                    MenuFeature::Move {
                        from: full(p),
                        to: to.join("/"),
                    },
                );
            }
        }
        if let Some(top) = &top
            && let Some(rgb) = menu.top.rgb()
        {
            push(
                format!("color\0{top}"),
                MenuFeature::Move {
                    from: top.clone(),
                    to: colored(top, rgb),
                },
            );
        }
        out
    }

    /// A slider's menu: the one set, else the key's Blender section. `/` (moved to the top level in
    /// the editor) is set, so no section; its empty parts are dropped by `menu::split_path`.
    fn menu(&self, menu: &str, mesh: &str, key: &str) -> String {
        if !menu.is_empty() {
            return menu.to_owned();
        }
        self.model
            .meshes
            .iter()
            .find(|m| m.name == mesh)
            .and_then(|m| m.shape_keys.iter().find(|k| k.name == key))
            .and_then(|k| k.section.clone())
            .unwrap_or_default()
    }

    /// The FBX object (class, file id) of a target.
    fn fbx_id(&self, t: &Target) -> Option<(i32, i64)> {
        let obj_ids = |o: &Obj| -> Option<[i64; 2]> {
            match o {
                Obj::Root => Some([FbxObjects::root_game_object(), FbxObjects::root_transform()]),
                Obj::Bone(b) => self.objects.bone(b),
                Obj::Mesh(m) => self.objects.mesh(m),
                Obj::Menu(_) => None,
            }
        };
        match t {
            Target::Go(o) => Some((class::GAME_OBJECT, obj_ids(o)?[0])),
            Target::Transform(o) => Some((class::TRANSFORM, obj_ids(o)?[1])),
            Target::Renderer(m) => self.objects.renderer(m).map(|r| (r.class, r.file_id)),
            Target::Component(_) => None,
        }
    }

    fn base_yaml(&self, name: &str, state: &State) -> String {
        let mut f = File::new(
            stable_id("PrefabInstance\0base"),
            self.fbx_guid,
            MODEL_PREFAB_FILE_ID,
            "base",
            Box::new(|t: &Target| self.fbx_id(t)),
        );
        f.root_modifications(name);
        for (m, on) in &state.active {
            if !on {
                f.modify(&Target::Go(Obj::Mesh(m.clone())), "m_IsActive", "0", None);
            }
        }
        self.weights_and_materials(&mut f, state, None);
        for m in &state.removed {
            if self.objects.mesh(m).is_some() {
                f.remove_object(&Target::Go(Obj::Mesh(m.clone())));
            }
        }
        for o in &state.objects {
            f.add_object(o);
        }
        for c in &state.components {
            f.declare(&c.key);
        }
        for c in &state.components {
            f.add(c);
        }
        f.yaml()
    }

    fn variant_yaml(
        &self,
        name: &str,
        variant: &Variant,
        state: &State,
        base: &State,
        base_guid: UnityGuid,
    ) -> String {
        let base_instance = stable_id("PrefabInstance\0base");
        let mut f = File::new(
            stable_id(&format!("PrefabInstance\0variant\0{}", variant.name)),
            base_guid,
            MODEL_PREFAB_FILE_ID,
            &format!("variant\0{}", variant.name),
            Box::new(move |t: &Target| match t {
                Target::Component(key) => Some((114, component_id("base", key))),
                Target::Go(Obj::Menu(key)) => {
                    Some((class::GAME_OBJECT, object_ids("base", key)[0]))
                }
                Target::Transform(Obj::Menu(key)) => {
                    Some((class::TRANSFORM, object_ids("base", key)[1]))
                }
                _ => self
                    .fbx_id(t)
                    .map(|(c, id)| (c, prefab_instance_object_id(base_instance, id))),
            }),
        );
        f.root_modifications(name);
        for (m, on) in &state.active {
            if base.present.contains(m) && base.active.get(m) != Some(on) {
                f.modify(
                    &Target::Go(Obj::Mesh(m.clone())),
                    "m_IsActive",
                    if *on { "1" } else { "0" },
                    None,
                );
            }
        }
        self.weights_and_materials(&mut f, state, Some(base));
        for m in state.removed.difference(&base.removed) {
            if base.present.contains(m) {
                f.remove_object(&Target::Go(Obj::Mesh(m.clone())));
            }
        }
        // an object goes with everything in it, so only the topmost of those the variant doesn't have is listed
        let has = |s: &State, key: &str| s.objects.iter().any(|o| o.key == key);
        for o in &base.objects {
            if !has(state, &o.key) && o.parent.as_ref().is_none_or(|p| has(state, p)) {
                f.remove_object(&Target::Go(Obj::Menu(o.key.clone())));
            }
        }
        for o in &state.objects {
            if !has(base, &o.key) {
                f.add_object(o);
            }
        }
        for c in &base.components {
            if let Obj::Menu(key) = &c.owner
                && !has(state, key)
            {
                continue;
            }
            match state.components.iter().find(|v| v.key == c.key) {
                Some(v) if v == c => {}
                Some(v) => {
                    f.remove_component(&c.key);
                    f.add(v);
                }
                None => f.remove_component(&c.key),
            }
        }
        for v in &state.components {
            if !base.components.iter().any(|c| c.key == v.key) {
                f.add(v);
            }
        }
        f.yaml()
    }

    fn weights_and_materials(&self, f: &mut File<'_>, state: &State, base: Option<&State>) {
        for ((m, i), w) in &state.weights {
            if base.is_some_and(|b| {
                !b.present.contains(m) || b.weights.get(&(m.clone(), *i)) == Some(w)
            }) {
                continue;
            }
            f.modify(
                &Target::Renderer(m.clone()),
                &format!("m_BlendShapeWeights.Array.data[{i}]"),
                &num(*w),
                None,
            );
        }
        for ((m, i), material) in &state.materials {
            if base.is_some_and(|b| {
                !b.present.contains(m)
                    || (b.quest == state.quest
                        && b.materials.get(&(m.clone(), *i)) == Some(material))
            }) {
                continue;
            }
            let Some(guid) = self.material_guid(material, state.quest) else {
                continue;
            };
            f.modify(
                &Target::Renderer(m.clone()),
                &format!("m_Materials.Array.data[{i}]"),
                "",
                Some(format!(
                    "{{fileID: {MATERIAL_FILE_ID}, guid: {guid}, type: 2}}"
                )),
            );
        }
    }
}

/// The mesh the config's visemes are on.
fn face_mesh(config: &AvatarConfig) -> Option<String> {
    config
        .shape_keys
        .iter()
        .find(|s| matches!(s.purpose, ShapeKeyPurpose::Viseme { .. }))
        .map(|s| s.mesh.clone())
}

/// The buttons and submenus to move for every menu to have its order: `buttons` are the buttons' paths with their
/// places in the menu, in the order VRCFury adds them. That is the menu's order but for the takeovers, whose
/// components come last. In a menu with another order everything from the first difference on gets its position,
/// first to last, as VRCFury applies them.
fn reorders(buttons: &[(String, Vec<usize>)]) -> Vec<(String, i32)> {
    // what is in each menu, once, in the order it is first named
    let menus = |paths: &mut dyn Iterator<Item = &str>| -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for path in paths {
            // a slash in a name is escaped
            let ends = path.match_indices('/').map(|(i, _)| i);
            let ends = ends.filter(|i| !path[..*i].ends_with('\\'));
            let mut menu = "";
            for end in ends.chain([path.len()]) {
                let child = &path[..end];
                let at = out.iter().position(|(m, _)| m == menu).unwrap_or_else(|| {
                    out.push((menu.to_owned(), Vec::new()));
                    out.len() - 1
                });
                if !out[at].1.iter().any(|c| c == child) {
                    out[at].1.push(child.to_owned());
                }
                menu = child;
            }
        }
        out
    };
    let own = menus(&mut buttons.iter().map(|(p, _)| p.as_str()));
    let mut sorted: Vec<&(String, Vec<usize>)> = buttons.iter().collect();
    sorted.sort_by_key(|(_, place)| place);
    let mut out = Vec::new();
    for (menu, wanted) in menus(&mut sorted.into_iter().map(|(p, _)| p.as_str())) {
        let Some((_, own)) = own.iter().find(|(m, _)| *m == menu) else {
            continue;
        };
        let same = own.iter().zip(&wanted).take_while(|(a, b)| a == b).count();
        let moved = wanted.into_iter().enumerate().skip(same);
        out.extend(moved.map(|(n, path)| (path, n as i32)));
    }
    out
}

fn bone_missing(bone: &str) -> Warning {
    Warning {
        severity: Severity::Warning,
        code: codes::BONE_MISSING.into(),
        args: BTreeMap::from([("bone".to_owned(), bone.to_owned())]),
        subject: Some(Subject::Bone {
            name: bone.to_owned(),
        }),
    }
}

fn component_id(scope: &str, key: &str) -> i64 {
    stable_id(&format!("component\0{scope}\0{key}"))
}

/// The file ids of one of the app's own objects: its GameObject and Transform.
fn object_ids(scope: &str, key: &str) -> [i64; 2] {
    ["GameObject", "Transform"].map(|c| stable_id(&format!("{c}\0{scope}\0{key}")))
}

/// The Blender slot of each submesh Unity makes of a mesh. `reported` is the export's
/// ([`crate::model::export::ExportedMesh::submeshes`]); without one (older reports) the slots in order, empty and
/// repeated ones left out.
fn submesh_slots(mesh: &Mesh, reported: &[u32]) -> Vec<usize> {
    let slots = &mesh.material_slots;
    let filled = |i: &usize| slots.get(*i).is_some_and(Option::is_some);
    if !reported.is_empty() {
        return reported
            .iter()
            .map(|i| *i as usize)
            .filter(filled)
            .collect();
    }
    (0..slots.len())
        .filter(filled)
        .filter(|i| !slots[..*i].contains(&slots[*i]))
        .collect()
}

/// A number as Unity writes it (no `-0`, no exponent).
pub(crate) fn num(x: f32) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    format!("{x}")
}

// ---------------------------------------------------------------- one prefab file

type SourceIds<'s> = Box<dyn Fn(&Target) -> Option<(i32, i64)> + 's>;

/// One of the app's own objects in a prefab file.
struct OwnObject {
    key: String,
    name: String,
    /// `{fileID: ..}` of the parent's Transform.
    father: String,
    /// File ids of the components on it, without its Transform.
    components: Vec<i64>,
    /// File ids of its children's Transforms.
    children: Vec<i64>,
}

/// One prefab file: a PrefabInstance of its source with modifications, removals, added objects and components,
/// plus the stand-ins the added ones reference.
struct File<'s> {
    instance: i64,
    source_guid: UnityGuid,
    source_prefab: i64,
    scope: String,
    /// (class, id in the source) of a target.
    source_ids: SourceIds<'s>,
    stand_ins: BTreeMap<i64, (i32, i64)>,
    own: BTreeMap<String, i64>,
    modifications: Vec<(i64, String, String, Option<String>)>,
    removed_objects: Vec<i64>,
    removed_components: Vec<i64>,
    /// Own objects, parents first.
    objects: Vec<OwnObject>,
    /// Own objects in an object of the source: (the parent Transform's id in the source, own Transform's id).
    added_objects: Vec<(i64, i64)>,
    /// Added components: the owner's id in the source (`None`: on an own object), own id, document.
    added: Vec<(Option<i64>, i64, String)>,
}

impl OwnObject {
    /// The GameObject's and Transform's documents, as Unity 2022.3 writes them.
    fn write(&self, s: &mut String, scope: &str) {
        let [object, transform] = object_ids(scope, &self.key);
        let header = "  m_ObjectHideFlags: 0\n  m_CorrespondingSourceObject: {fileID: 0}\n  \
                      m_PrefabInstance: {fileID: 0}\n  m_PrefabAsset: {fileID: 0}\n";
        let _ = write!(
            s,
            "--- !u!1 &{object}\nGameObject:\n{header}  serializedVersion: 6\n  m_Component:\n"
        );
        for id in std::iter::once(&transform).chain(&self.components) {
            let _ = writeln!(s, "  - component: {{fileID: {id}}}");
        }
        let _ = write!(
            s,
            "  m_Layer: 0\n  m_Name: {}\n  m_TagString: Untagged\n  m_Icon: {{fileID: 0}}\n  \
             m_NavMeshLayer: 0\n  m_StaticEditorFlags: 0\n  m_IsActive: 1\n\
             --- !u!4 &{transform}\nTransform:\n{header}  m_GameObject: {{fileID: {object}}}\n  \
             serializedVersion: 2\n  m_LocalRotation: {{x: 0, y: 0, z: 0, w: 1}}\n  \
             m_LocalPosition: {{x: 0, y: 0, z: 0}}\n  m_LocalScale: {{x: 1, y: 1, z: 1}}\n  \
             m_ConstrainProportionsScale: 0\n",
            yaml_str(&self.name)
        );
        if self.children.is_empty() {
            s.push_str("  m_Children: []\n");
        } else {
            s.push_str("  m_Children:\n");
            for id in &self.children {
                let _ = writeln!(s, "  - {{fileID: {id}}}");
            }
        }
        let _ = write!(
            s,
            "  m_Father: {}\n  m_LocalEulerAnglesHint: {{x: 0, y: 0, z: 0}}\n",
            self.father
        );
    }
}

impl<'s> File<'s> {
    fn new(
        instance: i64,
        source_guid: UnityGuid,
        source_prefab: i64,
        scope: &str,
        source_ids: SourceIds<'s>,
    ) -> Self {
        Self {
            instance,
            source_guid,
            source_prefab,
            scope: scope.to_owned(),
            source_ids,
            stand_ins: BTreeMap::new(),
            own: BTreeMap::new(),
            modifications: Vec::new(),
            removed_objects: Vec::new(),
            removed_components: Vec::new(),
            objects: Vec::new(),
            added_objects: Vec::new(),
            added: Vec::new(),
        }
    }

    fn source(&self, t: &Target) -> Option<(i32, i64)> {
        (self.source_ids)(t)
    }

    /// `{fileID: <id>}` of a target in this file: one of its own components or objects, else a stand-in.
    fn reference(&mut self, t: &Target) -> String {
        if let Target::Component(key) = t
            && let Some(id) = self.own.get(key)
        {
            return format!("{{fileID: {id}}}");
        }
        if let Target::Go(Obj::Menu(key)) | Target::Transform(Obj::Menu(key)) = t
            && self.objects.iter().any(|o| &o.key == key)
        {
            let [object, transform] = object_ids(&self.scope, key);
            let id = if matches!(t, Target::Go(_)) {
                object
            } else {
                transform
            };
            return format!("{{fileID: {id}}}");
        }
        match self.source(t) {
            Some((class, source)) => {
                let id = prefab_instance_object_id(self.instance, source);
                self.stand_ins.insert(id, (class, source));
                format!("{{fileID: {id}}}")
            }
            None => "{fileID: 0}".to_owned(),
        }
    }

    fn modify(&mut self, t: &Target, path: &str, value: &str, object: Option<String>) {
        if let Some((_, source)) = self.source(t) {
            self.modifications
                .push((source, path.to_owned(), value.to_owned(), object));
        }
    }

    fn root_modifications(&mut self, name: &str) {
        let root = Target::Transform(Obj::Root);
        for (p, v) in [
            ("m_LocalPosition.x", "0"),
            ("m_LocalPosition.y", "0"),
            ("m_LocalPosition.z", "0"),
            ("m_LocalRotation.w", "1"),
            ("m_LocalRotation.x", "0"),
            ("m_LocalRotation.y", "0"),
            ("m_LocalRotation.z", "0"),
            ("m_LocalEulerAnglesHint.x", "0"),
            ("m_LocalEulerAnglesHint.y", "0"),
            ("m_LocalEulerAnglesHint.z", "0"),
        ] {
            self.modify(&root, p, v, None);
        }
        self.modify(&Target::Go(Obj::Root), "m_Name", &yaml_str(name), None);
    }

    fn remove_object(&mut self, t: &Target) {
        if let Some((_, id)) = self.source(t) {
            self.removed_objects.push(id);
        }
    }

    fn remove_component(&mut self, key: &str) {
        if let Some((_, id)) = self.source(&Target::Component(key.to_owned())) {
            self.removed_components.push(id);
        }
    }

    /// Makes references to the component `key` point at this file's own copy (also before it is added).
    fn declare(&mut self, key: &str) {
        self.own
            .insert(key.to_owned(), component_id(&self.scope, key));
    }

    /// Adds an object of the app's own; its parent (an own object or one of the source) has to be there.
    fn add_object(&mut self, o: &MenuObject) {
        let [_, id] = object_ids(&self.scope, &o.key);
        let parent = Target::Transform(o.parent.clone().map_or(Obj::Root, Obj::Menu));
        let father = self.reference(&parent);
        match self
            .objects
            .iter_mut()
            .find(|p| Some(&p.key) == o.parent.as_ref())
        {
            Some(p) => p.children.push(id),
            None => {
                if let Some((_, source)) = self.source(&parent) {
                    self.added_objects.push((source, id));
                }
            }
        }
        self.objects.push(OwnObject {
            key: o.key.clone(),
            name: o.name.clone(),
            father,
            components: Vec::new(),
            children: Vec::new(),
        });
    }

    fn add(&mut self, c: &Component) {
        self.declare(&c.key);
        let id = self.own[&c.key];
        let own = match &c.owner {
            Obj::Menu(key) => self.objects.iter_mut().find(|o| &o.key == key),
            _ => None,
        };
        let owner_source = if let Some(o) = own {
            o.components.push(id);
            None
        } else if let Some((_, source)) = self.source(&Target::Go(c.owner.clone())) {
            Some(source)
        } else {
            return;
        };
        let owner = self.reference(&Target::Go(c.owner.clone()));
        let rid = stable_id(&format!("rid\0{}\0{}", self.scope, c.key)) >> 16;
        let body = c.yaml(&mut |t: &Target| self.reference(t), rid);
        let doc = format!(
            "--- !u!114 &{id}\nMonoBehaviour:\n  m_ObjectHideFlags: 0\n  m_CorrespondingSourceObject: {{fileID: 0}}\n  \
             m_PrefabInstance: {{fileID: 0}}\n  m_PrefabAsset: {{fileID: 0}}\n  m_GameObject: {owner}\n  m_Enabled: 1\n  \
             m_EditorHideFlags: 0\n  m_Script: {}\n  m_Name: \n  m_EditorClassIdentifier: \n{body}",
            c.script().reference()
        );
        self.added.push((owner_source, id, doc));
    }

    fn yaml(&self) -> String {
        let g = self.source_guid;
        let mut s = format!(
            "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!1001 &{}\nPrefabInstance:\n  m_ObjectHideFlags: 0\n  \
             serializedVersion: 2\n  m_Modification:\n    serializedVersion: 3\n    m_TransformParent: {{fileID: 0}}\n",
            self.instance
        );
        if self.modifications.is_empty() {
            s.push_str("    m_Modifications: []\n");
        } else {
            s.push_str("    m_Modifications:\n");
            for (target, path, value, object) in &self.modifications {
                let _ = write!(
                    s,
                    "    - target: {{fileID: {target}, guid: {g}, type: 3}}\n      propertyPath: {path}\n      \
                     value: {value}\n      objectReference: {}\n",
                    object.as_deref().unwrap_or("{fileID: 0}")
                );
            }
        }
        let list = |s: &mut String, key: &str, ids: &[i64]| {
            if ids.is_empty() {
                let _ = writeln!(s, "    {key}: []");
            } else {
                let _ = writeln!(s, "    {key}:");
                for id in ids {
                    let _ = writeln!(s, "    - {{fileID: {id}, guid: {g}, type: 3}}");
                }
            }
        };
        list(&mut s, "m_RemovedComponents", &self.removed_components);
        list(&mut s, "m_RemovedGameObjects", &self.removed_objects);
        let added_list = |s: &mut String, key: &str, added: &[(i64, i64)]| {
            if added.is_empty() {
                let _ = writeln!(s, "    {key}: []");
            } else {
                let _ = writeln!(s, "    {key}:");
                for (owner, id) in added {
                    let _ = write!(
                        s,
                        "    - targetCorrespondingSourceObject: {{fileID: {owner}, guid: {g}, type: 3}}\n      \
                         insertIndex: -1\n      addedObject: {{fileID: {id}}}\n"
                    );
                }
            }
        };
        added_list(&mut s, "m_AddedGameObjects", &self.added_objects);
        let components: Vec<(i64, i64)> = self
            .added
            .iter()
            .filter_map(|(owner, id, _)| Some(((*owner)?, *id)))
            .collect();
        added_list(&mut s, "m_AddedComponents", &components);
        let _ = writeln!(
            s,
            "  m_SourcePrefab: {{fileID: {}, guid: {g}, type: 3}}",
            self.source_prefab
        );
        for (id, (class, source)) in &self.stand_ins {
            let type_name = match *class {
                class::GAME_OBJECT => "GameObject",
                class::TRANSFORM => "Transform",
                class::SKINNED_MESH_RENDERER => "SkinnedMeshRenderer",
                class::MESH_RENDERER => "MeshRenderer",
                _ => "MonoBehaviour",
            };
            let class_id = if *class == 114 || type_name == "MonoBehaviour" {
                114
            } else {
                *class
            };
            let _ = write!(
                s,
                "--- !u!{class_id} &{id} stripped\n{type_name}:\n  m_CorrespondingSourceObject: {{fileID: {source}, \
                 guid: {g}, type: 3}}\n  m_PrefabInstance: {{fileID: {}}}\n  m_PrefabAsset: {{fileID: 0}}\n",
                self.instance
            );
        }
        for o in &self.objects {
            o.write(&mut s, &self.scope);
        }
        for (_, _, doc) in &self.added {
            s.push_str(doc);
        }
        s
    }
}
