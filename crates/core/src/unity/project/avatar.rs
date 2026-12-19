//! Avatars in a Unity project's prefabs and scenes: the Avatar Descriptor, PhysBones, PhysBone colliders and the
//! materials on the avatar's renderers.
//!
//! Components are MonoBehaviours (class 114). VRChat's live in DLLs, so their `m_Script` is a DLL GUID plus a
//! hashed file id; they are recognised by their serialized fields instead, and the references found are reported
//! ([`ScriptRef`]) so the shipped GUIDs can be checked against them.
//!
//! An avatar is read from the file that holds its descriptor document, plus the source prefabs of every prefab
//! instance under the avatar's root (recursively). Objects of a prefab instance appear as `stripped` stand-ins
//! whose names come from their source file. Limits (to revisit against real projects):
//! - names of objects inside a model file (FBX) are only known from the `.meta` name tables
//!   (`internalIDToNameTable`, which the app writes for its own models, and the older `fileIDToRecycleName`), plus
//!   the root of a `fileIdsGeneration: 1` model; with `fileIdsGeneration: 2` (Unity's default) the hashed ids stay
//!   unresolved (doc/unity_formats.md, file ids), so PhysBones on such a model's bones are left out
//! - property overrides of a prefab instance are only read for names and materials, not for PhysBone values
//! - an avatar whose descriptor only sits in a prefab variant's source is read from that source

use std::collections::{HashMap, HashSet};
use std::fs;
use std::rc::Rc;

use yaml_rust2::{Yaml, YamlLoader};

use super::index::{GuidIndex, extension};
use super::yaml::{Doc, ObjRef, UnityFile, has_keys, num, refs, text};
use crate::config::{
    ChainKind, ChainOrigin, ColliderShape, CurveKey, PbCurve, PbCurveField, PbCurves, PbImmobile,
    PbIntegration, PbLimit, PbMultiChild, PhysBoneChain, PhysBoneCollider, PhysBoneConfig,
    PhysBoneSettings, TangentMode,
};
use crate::derived::{
    ScriptRef, Severity, Subject, UnityAvatar, UnityAvatarRef, UnityMaterial, UnityMaterialRemap,
    UnityRendererSlot, UnityTexture, Warning,
};
use crate::unity::fileid;

/// GUID of Unity's built-in resources (built-in shaders).
const BUILTIN_GUID: &str = "0000000000000000f000000000000000";
const MAX_DEPTH: u32 = 16;

/// What a MonoBehaviour is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Component {
    Descriptor,
    PhysBone,
    Collider,
}

impl Component {
    fn name(self) -> &'static str {
        match self {
            Component::Descriptor => "VRCAvatarDescriptor",
            Component::PhysBone => "VRCPhysBone",
            Component::Collider => "VRCPhysBoneCollider",
        }
    }

    fn of(body: &Yaml) -> Option<Self> {
        if has_keys(body, &["ViewPosition", "lipSync"]) {
            Some(Component::Descriptor)
        } else if has_keys(body, &["rootTransform", "pull", "integrationType"]) {
            Some(Component::PhysBone)
        } else if has_keys(body, &["rootTransform", "shapeType", "insideBounds"]) {
            Some(Component::Collider)
        } else {
            None
        }
    }
}

/// Reads prefabs, scenes and materials through the GUID index; parsed files are cached.
pub(crate) struct Reader<'a> {
    index: &'a GuidIndex,
    files: HashMap<String, Option<Rc<UnityFile>>>,
    shaders: HashMap<String, String>,
    pub warnings: Vec<Warning>,
    pub scripts: Vec<ScriptRef>,
    /// Models already warned about for hashed file ids.
    hashed_models: HashSet<String>,
}

/// An object in a file: (project path, local file id).
type Loc = (Rc<str>, i64);

fn warning(
    severity: Severity,
    code: &str,
    args: &[(&str, &str)],
    subject: Option<Subject>,
) -> Warning {
    Warning {
        severity,
        code: code.into(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        subject,
    }
}

impl<'a> Reader<'a> {
    pub fn new(index: &'a GuidIndex) -> Self {
        Self {
            index,
            files: HashMap::new(),
            shaders: HashMap::new(),
            warnings: Vec::new(),
            scripts: Vec::new(),
            hashed_models: HashSet::new(),
        }
    }

    /// A Unity YAML file by project path; none (with one warning) if it can't be read or isn't text YAML.
    fn load(&mut self, path: &str) -> Option<Rc<UnityFile>> {
        if let Some(f) = self.files.get(path) {
            return f.clone();
        }
        let parsed = self.index.get(path).and_then(|a| {
            let result = fs::read(&a.disk)
                .map_err(|e| e.to_string())
                .and_then(|b| UnityFile::parse(&String::from_utf8_lossy(&b)).map_err(|e| e.0));
            match result {
                Ok(f) => Some(Rc::new(f)),
                Err(e) => {
                    self.warnings.push(warning(
                        Severity::Warning,
                        "warn-unity-file-unreadable",
                        &[("file", path), ("error", &e)],
                        None,
                    ));
                    None
                }
            }
        });
        self.files.insert(path.to_owned(), parsed.clone());
        parsed
    }

    fn path_of(&self, guid: Option<&str>) -> Option<Rc<str>> {
        self.index.find(guid?).map(|(p, _)| Rc::from(p))
    }

    /// Whether a project path is a Unity YAML asset (prefab, scene) rather than a model file.
    fn is_yaml_asset(path: &str) -> bool {
        matches!(extension(path).as_str(), "prefab" | "unity" | "asset")
    }

    // ------------------------------------------------------------ avatars

    /// Every avatar in the project's prefabs and scenes (under `Assets/`), in path order.
    pub fn find_avatars(&mut self) -> Vec<UnityAvatarRef> {
        let candidates: Vec<String> = self
            .index
            .with_extension(&["prefab", "unity"])
            .filter(|(p, _)| p.starts_with("Assets/"))
            .filter(|(_, a)| {
                fs::read(&a.disk)
                    .is_ok_and(|b| contains(&b, b"ViewPosition:") && contains(&b, b"lipSync:"))
            })
            .map(|(p, _)| p.to_owned())
            .collect();
        let mut out = Vec::new();
        for path in candidates {
            let Some(file) = self.load(&path) else {
                continue;
            };
            let path: Rc<str> = Rc::from(path.as_str());
            for doc in file
                .docs
                .iter()
                .filter(|d| d.class_id == 114 && !d.stripped)
            {
                if Component::of(&doc.body) == Some(Component::Descriptor) {
                    self.note_script(Component::Descriptor, doc);
                    let root = self.name_of(&path, go_id(doc), 0).unwrap_or_default();
                    out.push(UnityAvatarRef {
                        file: path.to_string(),
                        root,
                    });
                }
            }
        }
        out
    }

    /// Reads one avatar found by [`Reader::find_avatars`].
    pub fn read_avatar(&mut self, avatar: &UnityAvatarRef) -> Option<UnityAvatar> {
        let file = self.load(&avatar.file)?;
        let path: Rc<str> = Rc::from(avatar.file.as_str());
        let descriptor = file.docs.iter().find(|d| {
            d.class_id == 114
                && !d.stripped
                && Component::of(&d.body) == Some(Component::Descriptor)
                && self.name_of(&path, go_id(d), 0).unwrap_or_default() == avatar.root
        })?;
        let root = root_of(&file, descriptor.file_id, 0)?;

        let mut c = Collected::default();
        let mut visited = HashSet::new();
        self.collect(&path, Some(root), &mut c, &mut visited, 0);

        // Chains refer to colliders by their (canonical) location.
        let mut chains = Vec::new();
        for pb in &c.physbones {
            let names: Vec<String> = pb
                .colliders
                .iter()
                .filter_map(|loc| c.collider_names.get(loc).cloned())
                .collect();
            let mut chain = pb.chain.clone();
            chain.colliders = names;
            chains.push(chain);
        }

        let mut materials = Vec::new();
        let mut seen = HashSet::new();
        let used = c
            .slots
            .iter()
            .map(|s| s.material.clone())
            .chain(c.remaps.iter().map(|r| r.material.clone()));
        for guid in used.collect::<Vec<_>>() {
            if seen.insert(guid.clone()) {
                materials.push(self.read_material(&guid));
            }
        }

        Some(UnityAvatar {
            file: avatar.file.clone(),
            root: avatar.root.clone(),
            models: c.models,
            physbones: PhysBoneConfig {
                chains,
                colliders: c.colliders,
            },
            materials,
            renderer_slots: c.slots,
            model_remaps: c.remaps,
        })
    }

    fn note_script(&mut self, component: Component, doc: &Doc) {
        if let Some(r) = ObjRef::from_yaml(&doc.body["m_Script"])
            && let Some(guid) = r.guid
            && !self.scripts.iter().any(|s| {
                s.component == component.name() && s.guid == guid && s.file_id == r.file_id
            })
        {
            self.scripts.push(ScriptRef {
                component: component.name().into(),
                guid,
                file_id: r.file_id,
            });
        }
    }

    /// Collects the components of `path` (only those under `root` when given) and of the source prefabs of its
    /// prefab instances.
    fn collect(
        &mut self,
        path: &Rc<str>,
        root: Option<i64>,
        c: &mut Collected,
        visited: &mut HashSet<Rc<str>>,
        depth: u32,
    ) {
        if depth > MAX_DEPTH || (root.is_none() && !visited.insert(path.clone())) {
            return;
        }
        let Some(file) = self.load(path) else { return };
        for doc in file.docs.iter().filter(|d| !d.stripped) {
            if root.is_some() && root_of(&file, doc.file_id, 0) != root {
                continue;
            }
            match doc.class_id {
                114 => match Component::of(&doc.body) {
                    Some(Component::PhysBone) => {
                        self.note_script(Component::PhysBone, doc);
                        self.physbone(path, doc, c);
                    }
                    Some(Component::Collider) => {
                        self.note_script(Component::Collider, doc);
                        self.collider(path, doc, c);
                    }
                    _ => {}
                },
                // MeshRenderer, SkinnedMeshRenderer
                23 | 137 => {
                    let renderer = self.name_of(path, go_id(doc), 0);
                    for (slot, m) in refs(&doc.body["m_Materials"]).into_iter().enumerate() {
                        if let Some(guid) = m.guid {
                            c.slots.push(UnityRendererSlot {
                                renderer: renderer.clone(),
                                slot: slot as u32,
                                material: guid,
                            });
                        }
                    }
                }
                1001 => self.instance(doc, c, visited, depth),
                _ => {}
            }
        }
    }

    /// A prefab instance: its material overrides, and its source (a prefab is collected, a model's material
    /// remaps are read).
    fn instance(
        &mut self,
        doc: &Doc,
        c: &mut Collected,
        visited: &mut HashSet<Rc<str>>,
        depth: u32,
    ) {
        let source = ObjRef::from_yaml(&doc.body["m_SourcePrefab"]);
        let Some(src) = self.path_of(source.as_ref().and_then(|s| s.guid.as_deref())) else {
            return;
        };
        if let Some(mods) = doc.body["m_Modification"]["m_Modifications"].as_vec() {
            for m in mods {
                let prop = text(&m["propertyPath"]).unwrap_or_default();
                let Some(slot) = prop
                    .strip_prefix("m_Materials.Array.data[")
                    .and_then(|s| s.strip_suffix(']'))
                else {
                    continue;
                };
                let (Ok(slot), Some(mat)) = (
                    slot.parse::<u32>(),
                    ObjRef::from_yaml(&m["objectReference"]),
                ) else {
                    continue;
                };
                let Some(guid) = mat.guid else { continue };
                let renderer = ObjRef::from_yaml(&m["target"])
                    .and_then(|t| self.name_in_source(&src, t.file_id));
                c.slots
                    .retain(|s| !(s.renderer == renderer && s.slot == slot && renderer.is_some()));
                c.slots.push(UnityRendererSlot {
                    renderer,
                    slot,
                    material: guid,
                });
            }
        }
        if Self::is_yaml_asset(&src) {
            self.collect(&src, None, c, visited, depth + 1);
        } else if !c.models.iter().any(|m| m.as_str() == &*src) {
            c.models.push(src.to_string());
            c.remaps.extend(self.model_remaps(&src));
        }
    }

    fn physbone(&mut self, path: &Rc<str>, doc: &Doc, c: &mut Collected) {
        let b = &doc.body;
        let Some(root_bone) = self.bone(path, doc, &b["rootTransform"]) else {
            return;
        };
        let ignored = refs(&b["ignoreTransforms"])
            .iter()
            .filter_map(|r| self.name_of(path, r.file_id, 0))
            .collect();
        let d = PhysBoneSettings::default();
        let f = |key: &str, default: f32| num(&b[key]).map_or(default, |v| v as f32);
        let allow_self = match num(&b["allowCollision"]).unwrap_or(0.0) as i64 {
            1 => true,
            2 => num(&b["collisionFilter"]["allowSelf"]).unwrap_or(0.0) != 0.0,
            _ => false,
        };
        let flag = |key: &str, default: bool| num(&b[key]).map_or(default, |v| v != 0.0);
        let int = |key: &str| num(&b[key]).map_or(0, |v| v as i64);
        // allowCollision: 0 off, 1 on, 2 by its filter
        let allow_others = match int("allowCollision") {
            0 => false,
            2 => num(&b["collisionFilter"]["allowOthers"]).unwrap_or(1.0) != 0.0,
            _ => true,
        };
        let rot = &b["limitRotation"];
        let settings = PhysBoneSettings {
            pull: f("pull", d.pull),
            spring: f("spring", d.spring),
            stiffness: f("stiffness", d.stiffness),
            gravity: f("gravity", d.gravity),
            radius: f("radius", d.radius),
            max_stretch: f("maxStretch", d.max_stretch),
            allow_grabbing: flag("allowGrabbing", d.allow_grabbing),
            allow_self_collision: allow_self,
            integration: match int("integrationType") {
                1 => PbIntegration::Advanced,
                _ => PbIntegration::Simplified,
            },
            gravity_falloff: f("gravityFalloff", d.gravity_falloff),
            immobile_type: match int("immobileType") {
                1 => PbImmobile::World,
                _ => PbImmobile::AllMotion,
            },
            immobile: f("immobile", d.immobile),
            allow_others_collision: allow_others,
            limit: match int("limitType") {
                1 => PbLimit::Angle,
                2 => PbLimit::Hinge,
                3 => PbLimit::Polar,
                _ => PbLimit::None,
            },
            max_angle_x: f("maxAngleX", d.max_angle_x),
            max_angle_z: f("maxAngleZ", d.max_angle_z),
            limit_rotation: [&rot["x"], &rot["y"], &rot["z"]].map(|v| num(v).unwrap_or(0.0) as f32),
            max_squish: f("maxSquish", d.max_squish),
            stretch_motion: f("stretchMotion", d.stretch_motion),
            allow_posing: flag("allowPosing", d.allow_posing),
            grab_movement: f("grabMovement", d.grab_movement),
            snap_to_hand: flag("snapToHand", d.snap_to_hand),
            multi_child: match int("multiChildType") {
                1 => PbMultiChild::First,
                2 => PbMultiChild::Average,
                _ => PbMultiChild::Ignore,
            },
            is_animated: flag("isAnimated", d.is_animated),
            reset_when_disabled: flag("resetWhenDisabled", d.reset_when_disabled),
            parameter: b["parameter"].as_str().unwrap_or_default().to_owned(),
            curves: read_curves(b),
        };
        let colliders = refs(&b["colliders"])
            .into_iter()
            .filter(|r| !r.is_none())
            .map(|r| self.canonical(path, r.file_id, 0))
            .collect();
        c.physbones.push(CollectedChain {
            chain: PhysBoneChain {
                root_bone,
                ignored_bones: ignored,
                kind: ChainKind::Custom,
                origin: ChainOrigin::UnityProject,
                settings,
                colliders: Vec::new(),
                resonite_per_child: false,
                dynamic_bone: None,
                dynamic_bone_off: false,
            },
            colliders,
        });
    }

    fn collider(&mut self, path: &Rc<str>, doc: &Doc, c: &mut Collected) {
        let b = &doc.body;
        let Some(bone) = self.bone(path, doc, &b["rootTransform"]) else {
            return;
        };
        let f = |key: &str| num(&b[key]).unwrap_or(0.0) as f32;
        let shape = match num(&b["shapeType"]).unwrap_or(0.0) as i64 {
            1 => ColliderShape::Capsule {
                radius: f("radius"),
                height: f("height"),
            },
            2 => ColliderShape::Plane,
            _ => ColliderShape::Sphere {
                radius: f("radius"),
            },
        };
        let p = &b["position"];
        let offset = [&p["x"], &p["y"], &p["z"]].map(|v| num(v).unwrap_or(0.0) as f32);
        let mut name = bone.clone();
        let mut n = 1;
        while c.colliders.iter().any(|x| x.name == name) {
            n += 1;
            name = format!("{bone} {n}");
        }
        c.collider_names
            .insert((path.clone(), doc.file_id), name.clone());
        c.colliders.push(PhysBoneCollider {
            name,
            bone,
            shape,
            offset,
            resonite_spheres: None,
            resonite_spheres_off: false,
        });
    }

    /// The bone a component works on: its `rootTransform`, or its own GameObject when that is empty.
    fn bone(&mut self, path: &Rc<str>, doc: &Doc, root_transform: &Yaml) -> Option<String> {
        let id = ObjRef::from_yaml(root_transform)
            .filter(|r| !r.is_none())
            .map_or_else(|| go_id(doc), |r| r.file_id);
        let name = self.name_of(path, id, 0);
        if name.is_none() {
            let id = doc.file_id.to_string();
            self.warnings.push(warning(
                Severity::Warning,
                "warn-unity-bone-unresolved",
                &[("file", path), ("component", &id)],
                None,
            ));
        }
        name
    }

    // ------------------------------------------------------------ names

    /// Name of the GameObject of any object (GameObject, Transform, component) in `path`.
    fn name_of(&mut self, path: &Rc<str>, id: i64, depth: u32) -> Option<String> {
        if depth > MAX_DEPTH || id == 0 {
            return None;
        }
        let file = self.load(path)?;
        let doc = file.get(id)?;
        if doc.stripped {
            let src = ObjRef::from_yaml(&doc.body["m_CorrespondingSourceObject"])?;
            let src_path = self.path_of(src.guid.as_deref())?;
            // A rename of the source GameObject in this file's prefab instance wins.
            let instance = ObjRef::from_yaml(&doc.body["m_PrefabInstance"]).map(|r| r.file_id);
            let src_go = self.go_in(&src_path, src.file_id);
            if let (Some(inst), Some(go)) = (instance, src_go)
                && let Some(name) = renamed(&file, inst, go)
            {
                return Some(name);
            }
            return if Self::is_yaml_asset(&src_path) {
                self.name_of(&src_path, src.file_id, depth + 1)
            } else {
                self.model_name(&src_path, src.file_id)
            };
        }
        match doc.class_id {
            1 => text(&doc.body["m_Name"]),
            _ => self.name_of(path, go_id(doc), depth + 1),
        }
    }

    /// Name of an object of a prefab instance's source, by its file id there.
    fn name_in_source(&mut self, src: &Rc<str>, id: i64) -> Option<String> {
        if Self::is_yaml_asset(src) {
            self.name_of(src, id, 0)
        } else {
            self.model_name(src, id)
        }
    }

    /// File id of the GameObject of object `id` in `path`, when that file holds it (not stripped).
    fn go_in(&mut self, path: &Rc<str>, id: i64) -> Option<i64> {
        if !Self::is_yaml_asset(path) {
            return Some(id);
        }
        let file = self.load(path)?;
        let doc = file.get(id)?;
        match (doc.stripped, doc.class_id) {
            (true, _) => None,
            (false, 1) => Some(id),
            (false, _) => Some(go_id(doc)),
        }
    }

    /// The real location of an object: stand-ins of prefab instances are followed to their source.
    fn canonical(&mut self, path: &Rc<str>, id: i64, depth: u32) -> Loc {
        if depth < MAX_DEPTH
            && let Some(file) = self.load(path)
            && let Some(doc) = file.get(id)
            && doc.stripped
            && let Some(src) = ObjRef::from_yaml(&doc.body["m_CorrespondingSourceObject"])
            && let Some(src_path) = self.path_of(src.guid.as_deref())
            && Self::is_yaml_asset(&src_path)
        {
            return self.canonical(&src_path, src.file_id, depth + 1);
        }
        (path.clone(), id)
    }

    /// `.meta` of a model file, parsed.
    fn model_meta(&self, model: &str) -> Option<Yaml> {
        let disk = self.index.get(model)?.disk.clone();
        let mut meta = disk.into_os_string();
        meta.push(".meta");
        let text = fs::read_to_string(meta).ok()?;
        YamlLoader::load_from_str(&text).ok()?.into_iter().next()
    }

    /// Name of an object inside a model: from the `.meta` name tables (`internalIDToNameTable`, which the app's own
    /// models carry, and the older `fileIDToRecycleName`), else the root object of a `fileIdsGeneration: 1` model
    /// by Unity's id rule (named after the file). Objects of a `fileIdsGeneration: 2` model (Unity's default for
    /// models it imported itself) have hashed ids that can't be resolved: one warning per model.
    fn model_name(&mut self, model: &str, id: i64) -> Option<String> {
        let meta = self.model_meta(model)?;
        let importer = &meta["ModelImporter"];
        if let Some(table) = importer["internalIDToNameTable"].as_vec() {
            for entry in table {
                if let Some(h) = entry["first"].as_hash()
                    && h.values().any(|v| v.as_i64() == Some(id))
                {
                    return text(&entry["second"]);
                }
            }
        }
        if let Some(h) = importer["fileIDToRecycleName"].as_hash() {
            for (k, v) in h {
                if k.as_i64() == Some(id) {
                    return text(v);
                }
            }
        }
        let generation = importer["meshes"]["fileIdsGeneration"].as_i64();
        if generation == Some(1)
            && ["GameObject", "Transform"]
                .iter()
                .any(|c| fileid::model_file_id(c, fileid::MODEL_ROOT_NAME, 0) == id)
        {
            let file = model.rsplit('/').next().unwrap_or(model);
            return Some(file.rsplit_once('.').map_or(file, |(s, _)| s).to_owned());
        }
        if generation != Some(1) && self.hashed_models.insert(model.to_owned()) {
            self.warnings.push(warning(
                Severity::Warning,
                "warn-unity-model-hashed-ids",
                &[("model", model)],
                None,
            ));
        }
        None
    }

    /// Material remaps in a model's import settings (`externalObjects`).
    fn model_remaps(&self, model: &str) -> Vec<UnityMaterialRemap> {
        let Some(meta) = self.model_meta(model) else {
            return Vec::new();
        };
        let Some(list) = meta["ModelImporter"]["externalObjects"].as_vec() else {
            return Vec::new();
        };
        list.iter()
            .filter(|e| text(&e["first"]["type"]).is_some_and(|t| t == "UnityEngine:Material"))
            .filter_map(|e| {
                Some(UnityMaterialRemap {
                    model: model.to_owned(),
                    source: text(&e["first"]["name"])?,
                    material: ObjRef::from_yaml(&e["second"])?.guid?,
                })
            })
            .collect()
    }

    // ------------------------------------------------------------ materials

    fn read_material(&mut self, guid: &str) -> UnityMaterial {
        let mut m = UnityMaterial {
            guid: guid.to_owned(),
            ..Default::default()
        };
        let Some((path, _)) = self.index.find(guid) else {
            self.warnings.push(warning(
                Severity::Warning,
                "warn-unity-material-missing",
                &[("guid", guid)],
                None,
            ));
            return m;
        };
        m.path = path.to_owned();
        let Some(file) = self.load(&m.path) else {
            return m;
        };
        let Some(doc) = file.docs.iter().find(|d| d.class_id == 21 && !d.stripped) else {
            return m;
        };
        let b = &doc.body;
        m.name = text(&b["m_Name"]).unwrap_or_default();
        if let Some(shader) = ObjRef::from_yaml(&b["m_Shader"]) {
            match shader.guid.as_deref() {
                Some(BUILTIN_GUID) => m.shader = format!("builtin:{}", shader.file_id),
                Some(g) => {
                    if let Some((p, _)) = self.index.find(g) {
                        m.shader_path = Some(p.to_owned());
                    }
                    m.shader = self.shader_name(g);
                }
                None => {}
            }
        }
        m.poiyomi = m.shader.to_ascii_lowercase().contains("poiyomi");
        let props = &b["m_SavedProperties"];
        for (name, v) in named_entries(&props["m_TexEnvs"]) {
            if let Some(tex) = ObjRef::from_yaml(&v["m_Texture"])
                && let Some(guid) = tex.guid
            {
                let path = self.index.find(&guid).map(|(p, _)| p.to_owned());
                m.textures.insert(name, UnityTexture { guid, path });
            }
        }
        for (name, v) in named_entries(&props["m_Floats"]) {
            if let Some(x) = num(v) {
                m.floats.insert(name, x as f32);
            }
        }
        for (name, v) in named_entries(&props["m_Colors"]) {
            let c = [&v["r"], &v["g"], &v["b"], &v["a"]].map(|x| num(x).unwrap_or(0.0) as f32);
            m.colors.insert(name, c);
        }
        if !m.poiyomi {
            let shader = m.shader.clone();
            self.warnings.push(warning(
                Severity::Info,
                "warn-unity-material-not-poiyomi",
                &[("material", &m.name), ("shader", &shader)],
                Some(Subject::Material {
                    name: m.name.clone(),
                }),
            ));
        }
        m
    }

    /// `Shader "<name>"` of a shader file; empty when it is not in the project or has no name line.
    fn shader_name(&mut self, guid: &str) -> String {
        if let Some(name) = self.shaders.get(guid) {
            return name.clone();
        }
        let name = self
            .index
            .find(guid)
            .and_then(|(_, a)| fs::read(&a.disk).ok())
            .and_then(|b| {
                String::from_utf8_lossy(&b).lines().find_map(|l| {
                    let rest = l
                        .trim_start()
                        .strip_prefix("Shader")?
                        .trim_start()
                        .strip_prefix('"')?;
                    rest.split_once('"').map(|(n, _)| n.to_owned())
                })
            })
            .unwrap_or_default();
        self.shaders.insert(guid.to_owned(), name.clone());
        name
    }
}

#[derive(Default)]
struct Collected {
    physbones: Vec<CollectedChain>,
    colliders: Vec<PhysBoneCollider>,
    collider_names: HashMap<Loc, String>,
    slots: Vec<UnityRendererSlot>,
    models: Vec<String>,
    remaps: Vec<UnityMaterialRemap>,
}

struct CollectedChain {
    chain: PhysBoneChain,
    colliders: Vec<Loc>,
}

/// A PhysBone's `<field>Curve`s: each one with at least one key, as its points and tangents (task 116; weighted
/// tangents are read as plain ones).
pub(crate) fn read_curves(b: &Yaml) -> PbCurves {
    let mut curves = PbCurves::default();
    for f in PbCurveField::ALL {
        let keys: &[Yaml] = b[format!("{}Curve", f.unity_name()).as_str()]["m_Curve"]
            .as_vec()
            .map_or(&[], |v| v.as_slice());
        if !keys.is_empty() {
            *curves.get_mut(f) = Some(read_curve(keys));
        }
    }
    curves
}

/// One AnimationCurve's keys. `tangentMode` holds the broken bit (bit 0) and Unity's left (from bit 1) and right
/// (from bit 5) modes; an infinite slope is Constant, an unknown mode Free with the slopes. A key with
/// `tangentMode: 0` (Free, as older files and the app before task 116 write straight lines) whose slope is its
/// segment's is read as Linear on that side.
fn read_curve(keys: &[Yaml]) -> PbCurve {
    let mut legacy = Vec::new();
    let mut curve = PbCurve {
        keys: keys
            .iter()
            .map(|k| {
                let slope = |n: &str| num(&k[n]).unwrap_or(0.0) as f32;
                let (inn, out) = (slope("inSlope"), slope("outSlope"));
                let mode = num(&k["tangentMode"]).unwrap_or(0.0) as u32;
                let side = |m: u32, s: f32| {
                    if s.is_infinite() {
                        TangentMode::Constant
                    } else {
                        TangentMode::from_unity(m & 0xF).unwrap_or(TangentMode::Free)
                    }
                };
                let (left, right) = (side(mode >> 1, inn), side(mode >> 5, out));
                let finite = |s: f32| if s.is_finite() { s } else { 0.0 };
                let (inn, out) = (finite(inn), finite(out));
                legacy.push(mode == 0);
                CurveKey {
                    time: num(&k["time"]).unwrap_or(0.0) as f32,
                    value: num(&k["value"]).unwrap_or(1.0) as f32,
                    in_slope: if left == TangentMode::Free { inn } else { 0.0 },
                    out_slope: if right == TangentMode::Free { out } else { 0.0 },
                    left,
                    right,
                    broken: mode & 1 == 1 || (left == right && inn != out),
                }
            })
            .collect(),
        off: false,
    };
    let linear = PbCurve {
        keys: curve
            .keys
            .iter()
            .map(|k| CurveKey::new(k.time, k.value))
            .collect(),
        off: false,
    };
    let near = |a: f32, b: f32| (a - b).abs() <= 1e-4 * (1.0 + b.abs());
    for (i, k) in curve.keys.iter_mut().enumerate() {
        if legacy[i] {
            let (inn, out) = linear.slopes(i);
            if k.left == TangentMode::Free && near(k.in_slope, inn) {
                (k.left, k.in_slope) = (TangentMode::Linear, 0.0);
            }
            if k.right == TangentMode::Free && near(k.out_slope, out) {
                (k.right, k.out_slope) = (TangentMode::Linear, 0.0);
            }
        }
        if !k.left.smooth() && !k.right.smooth() {
            k.broken = false; // no shared slope to break
        } else if k.left != k.right {
            k.broken = true;
        }
        if !k.broken && k.left == TangentMode::Free {
            k.out_slope = k.in_slope;
        }
    }
    curve
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// `m_GameObject` of a component or Transform.
fn go_id(doc: &Doc) -> i64 {
    ObjRef::from_yaml(&doc.body["m_GameObject"]).map_or(0, |r| r.file_id)
}

/// The top of the hierarchy object `id` sits in, inside one file: a root Transform, or a prefab instance
/// without a parent. Stand-ins belong to their prefab instance.
fn root_of(file: &UnityFile, id: i64, depth: u32) -> Option<i64> {
    if depth > MAX_DEPTH {
        return None;
    }
    let doc = file.get(id)?;
    if doc.stripped {
        let inst = ObjRef::from_yaml(&doc.body["m_PrefabInstance"])?.file_id;
        return root_of(file, inst, depth + 1);
    }
    match doc.class_id {
        4 | 224 => match ObjRef::from_yaml(&doc.body["m_Father"]).map_or(0, |r| r.file_id) {
            0 => Some(id),
            father => root_of(file, father, depth + 1),
        },
        1 => {
            let transform = refs(&doc.body["m_Component"]).into_iter().find(|r| {
                file.get(r.file_id)
                    .is_some_and(|d| matches!(d.class_id, 4 | 224))
            })?;
            root_of(file, transform.file_id, depth + 1)
        }
        1001 => match ObjRef::from_yaml(&doc.body["m_Modification"]["m_TransformParent"])
            .map_or(0, |r| r.file_id)
        {
            0 => Some(id),
            parent => root_of(file, parent, depth + 1),
        },
        _ => root_of(file, go_id(doc), depth + 1),
    }
}

/// `m_Name` override of source GameObject `go` in prefab instance `inst`.
fn renamed(file: &UnityFile, inst: i64, go: i64) -> Option<String> {
    let mods = file.get(inst)?.body["m_Modification"]["m_Modifications"].as_vec()?;
    mods.iter().find_map(|m| {
        let target = ObjRef::from_yaml(&m["target"])?;
        (target.file_id == go && text(&m["propertyPath"]).as_deref() == Some("m_Name"))
            .then(|| text(&m["value"]))?
    })
}

/// `- _Name: value` entries of a material property list.
fn named_entries(y: &Yaml) -> Vec<(String, &Yaml)> {
    y.as_vec()
        .map(|items| {
            items
                .iter()
                .filter_map(|i| {
                    i.as_hash()?
                        .iter()
                        .next()
                        .and_then(|(k, v)| Some((text(k)?, v)))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A curve as the PhysBone writer (and Unity) writes it is read back as its points; an empty one is no curve.
    #[test]
    fn physbone_curves_are_read_as_points() {
        let yaml = "pull: 0.3\npullCurve:\n  serializedVersion: 2\n  m_Curve:\n  - serializedVersion: 3\n    \
                    time: 0\n    value: 1\n    inSlope: -1\n    outSlope: -1\n    tangentMode: 0\n    \
                    weightedMode: 0\n    inWeight: 0.33333334\n    outWeight: 0.33333334\n  - serializedVersion: 3\n    \
                    time: 0.5\n    value: 0.5\n    inSlope: -1\n    outSlope: -0.5\n    tangentMode: 0\n    \
                    weightedMode: 0\n    inWeight: 0.33333334\n    outWeight: 0.33333334\n  - serializedVersion: 3\n    \
                    time: 1\n    value: 0.25\n    inSlope: -0.5\n    outSlope: -0.5\n    tangentMode: 0\n    \
                    weightedMode: 0\n    inWeight: 0.33333334\n    outWeight: 0.33333334\n  m_PreInfinity: 2\n  \
                    m_PostInfinity: 2\n  m_RotationOrder: 4\nlimitRotationZCurve:\n  serializedVersion: 2\n  \
                    m_Curve:\n  - serializedVersion: 3\n    time: 0.2\n    value: 2\n    inSlope: 0\n    outSlope: 0\n  \
                    m_PreInfinity: 2\n  m_PostInfinity: 2\n  m_RotationOrder: 4\nradiusCurve:\n  \
                    serializedVersion: 2\n  m_Curve: []\n  m_PreInfinity: 2\n  m_PostInfinity: 2\n  m_RotationOrder: 4\n";
        let b = &YamlLoader::load_from_str(yaml).unwrap()[0];
        let curves = read_curves(b);
        assert_eq!(
            curves.pull,
            Some(PbCurve::of(&[(0.0, 1.0), (0.5, 0.5), (1.0, 0.25)]))
        );
        assert_eq!(curves.limit_rotation_z, Some(PbCurve::of(&[(0.2, 2.0)])));
        assert_eq!(curves.radius, None);
        assert_eq!(curves.gravity, None);
        assert_eq!(curves.at(PbCurveField::Pull, 0.75), 0.375);
    }

    /// Unity's own keys (task 116): Clamped Auto (136), Constant written as `Infinity` (broken, either mode), an
    /// unknown mode as Free with its slopes; Free keys with tangentMode 0 that are not straight stay Free.
    #[test]
    fn physbone_curve_tangent_modes_are_read() {
        let key = |t: f32, v: f32, i: &str, o: &str, m: u32| {
            format!(
                "  - serializedVersion: 3\n    time: {t}\n    value: {v}\n    inSlope: {i}\n    outSlope: {o}\n    \
                 tangentMode: {m}\n    weightedMode: 0\n"
            )
        };
        let yaml = format!(
            "pullCurve:\n  serializedVersion: 2\n  m_Curve:\n{}{}{}{}  m_PreInfinity: 2\n",
            key(0.0, 0.0, "0", "0", 136),
            key(0.5, 0.5, "1", "Infinity", 1 | (3 << 5)),
            key(0.75, 1.0, "2", "-1", (15 << 1) | (15 << 5)),
            key(1.0, 0.0, "0.5", "0.5", 0)
        );
        let b = &YamlLoader::load_from_str(&yaml).unwrap()[0];
        let c = read_curves(b).pull.unwrap();
        let k = &c.keys;
        assert_eq!(
            (k[0].left, k[0].right, k[0].broken),
            (TangentMode::ClampedAuto, TangentMode::ClampedAuto, false)
        );
        assert_eq!(
            (k[1].left, k[1].right, k[1].broken),
            (TangentMode::Free, TangentMode::Constant, true)
        );
        assert_eq!(k[1].in_slope, 1.0);
        assert_eq!(
            (k[2].left, k[2].right, k[2].broken),
            (TangentMode::Free, TangentMode::Free, true)
        );
        assert_eq!((k[2].in_slope, k[2].out_slope), (2.0, -1.0));
        assert_eq!(
            (k[3].left, k[3].right, k[3].broken),
            (TangentMode::Free, TangentMode::Free, false)
        );
        assert_eq!(c.eval(0.6), 0.5, "the step holds");
    }
}
