//! Takeovers in the prefabs (task 128; doc/mapping.md, takeovers; doc/unity_formats.md, takeovers).
//!
//! A takeover is a VRCFury Toggle (its menu button and saved parameter as any toggle) whose one action is an
//! `AnimationClipAction` playing a clip of the package that sets what it takes: `m_IsActive` of a mesh object,
//! `blendShape.<key>` and `m_Materials.Array.data[<slot>]` of its renderer. VRCFury gives every toggle a layer of
//! its own in component order, so the takeovers' objects come after every other toggle (`Toggles/Takeovers`, the
//! lowest in the takeovers' order first): their layers are after the toggles' and sliders', and one higher in the
//! order is later. With Write Defaults off (VRCFury's choice for an avatar with no FX states of its own) a layer
//! whose off state plays nothing leaves the field to the layers before it, so the takeover writes its targets while
//! on and nothing while off, and the targets' own toggles keep their parameters.
//!
//! Why a clip and not VRCFury's own actions: VRCFury sets the rest pose from every action's off state
//! (`ApplyImplicitRestingStates`) and stops the build when two components want different rest values for one
//! property; a takeover hiding a mesh a toggle shows would be exactly that. A clip has no off state.
//! Why `hasExitTime`: VRCFury's layer-to-tree optimizer merges a two-state toggle layer into one direct blend tree
//! on top of every layer, whose Write Defaults on state would write the takeover's fields while it is off too; a
//! layer with an exit-time transition is left alone.

use std::collections::BTreeSet;

use crate::config::{Platform, Toggle, Variant};
use crate::targets::{Take, ToggleRef};
use crate::unity::UnityGuid;
use crate::unity::poiyomi::MATERIAL_FILE_ID;

use super::components::{Action, VrcToggle};
use super::{Cx, Obj, num};

/// The folder of the takeovers' clips in the avatar folder.
pub const TAKEOVERS_FOLDER: &str = "Takeovers";

/// A clip of a takeover in one prefab: its path in the avatar folder and its YAML.
#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverClip {
    pub path: String,
    pub yaml: String,
}

/// One curve of a clip.
#[derive(Debug, Clone, PartialEq)]
enum Curve {
    /// A float curve: the attribute, the class (1 GameObject, 137 SkinnedMeshRenderer, 23 MeshRenderer) and the
    /// value.
    Float {
        path: String,
        attribute: String,
        class: i32,
        value: f32,
    },
    /// A material reference curve.
    Material {
        path: String,
        index: usize,
        class: i32,
        guid: UnityGuid,
    },
}

/// The clip's length: one frame at 60 fps (a clip of no length would end the state at once).
const CLIP_LENGTH: f32 = 1.0 / 60.0;

impl Cx<'_> {
    /// The takeovers built for Unity, the lowest in the takeovers' order first (their layers in that order, so the
    /// highest is last and wins).
    pub(super) fn unity_takeovers(&self) -> Vec<&Toggle> {
        let mut out: Vec<&Toggle> = self
            .config
            .takeover_rank()
            .into_iter()
            .filter(|t| self.config.builds(ToggleRef::Takeover(t), Platform::Unity))
            .collect();
        out.reverse();
        out
    }

    /// The path of a takeover's clip in the prefab named `prefab`.
    pub(super) fn takeover_clip_path(prefab: &str, label: &str) -> String {
        let name = crate::storage::fsutil::safe_file_name(label);
        let name = if name.is_empty() {
            "Takeover".to_owned()
        } else {
            name
        };
        format!("{TAKEOVERS_FOLDER}/{prefab} {name}.anim")
    }

    /// The curves of a takeover in the base avatar or a variant: what it takes on the meshes present, a forced
    /// toggle as its actions at that state, the first of a takeover's takes on one field.
    fn takeover_curves(
        &self,
        t: &Toggle,
        variant: Option<&Variant>,
        present: &BTreeSet<String>,
    ) -> Vec<Curve> {
        let quest = variant.is_some_and(|v| v.quest);
        let mut out: Vec<Curve> = Vec::new();
        let mut seen = BTreeSet::new();
        // what it sets itself first, then the toggles it forces: on one field its own value wins, as on Resonite
        // (where the takes on a field sit in front of the forced toggle's drivers)
        let (toggles, own): (Vec<Take>, Vec<Take>) = self
            .config
            .takes(t, variant)
            .into_iter()
            .partition(|x| matches!(x, Take::Toggle { .. }));
        for take in own.into_iter().chain(toggles) {
            for take in self.config.forced(&take, variant) {
                let mesh = match &take {
                    Take::Mesh { mesh, .. }
                    | Take::Key { mesh, .. }
                    | Take::Material { mesh, .. } => mesh.clone(),
                    Take::Toggle { .. } => continue,
                };
                let mesh = mesh.as_str();
                if !present.contains(mesh) {
                    continue;
                }
                let Some(name) = self.objects.mesh_name(mesh) else {
                    continue;
                };
                // absolute from the avatar root: VRCFury resolves a path with a leading `/` there
                let path = format!("/{name}");
                let class = if self.objects.renderer(mesh).is_some_and(|r| {
                    r.class == crate::unity::model_ids::class::SKINNED_MESH_RENDERER
                }) {
                    137
                } else {
                    23
                };
                let curve = match take {
                    Take::Mesh { shown, .. } => Curve::Float {
                        path,
                        attribute: "m_IsActive".into(),
                        class: 1,
                        value: f32::from(u8::from(shown)),
                    },
                    Take::Key { key, value, .. } => {
                        if self.key_index(mesh, &key).is_none() {
                            continue;
                        }
                        Curve::Float {
                            path,
                            attribute: format!("blendShape.{key}"),
                            class,
                            value: value * 100.0,
                        }
                    }
                    Take::Material { slot, material, .. } => {
                        let Some(index) = self.fbx_slot(mesh, slot) else {
                            continue;
                        };
                        let name = match &material {
                            Some(m) => Some(m.as_str()),
                            None => self.own_material(mesh, index),
                        };
                        let Some(guid) = name.and_then(|n| self.material_guid(n, quest)) else {
                            continue;
                        };
                        Curve::Material {
                            path,
                            index,
                            class,
                            guid,
                        }
                    }
                    Take::Toggle { .. } => continue,
                };
                let field = match &curve {
                    Curve::Float {
                        path, attribute, ..
                    } => format!("{path}\0{attribute}"),
                    Curve::Material { path, index, .. } => format!("{path}\0m{index}"),
                };
                if seen.insert(field) {
                    out.push(curve);
                }
            }
        }
        out
    }

    /// A takeover's VRCFury toggle and its clip in the prefab named `prefab`; `None` when it takes nothing that
    /// is in this prefab.
    pub(super) fn takeover_toggle(
        &self,
        t: &Toggle,
        variant: Option<&Variant>,
        present: &BTreeSet<String>,
        prefab: &str,
        clip_guid: &dyn Fn(&str) -> UnityGuid,
    ) -> Option<(VrcToggle, TakeoverClip)> {
        let curves = self.takeover_curves(t, variant, present);
        if curves.is_empty() {
            return None;
        }
        let path = Self::takeover_clip_path(prefab, &t.label);
        let clip = TakeoverClip {
            yaml: clip_yaml(&t.label, &curves),
            path,
        };
        let guid = clip_guid(&clip.path);
        let menu = crate::menu::split_path(&t.menu);
        let mut name: Vec<String> = self.top_menu().into_iter().collect();
        name.extend(menu.iter().cloned());
        name.push(t.label.clone());
        let toggle = VrcToggle {
            name: name.join("/"),
            menu,
            label: t.label.clone(),
            saved: t.saved,
            slider: false,
            default_on: self
                .config
                .starts_on(ToggleRef::Takeover(t), variant, Platform::Unity)
                .unwrap_or(t.default_on),
            default_slider: 0.0,
            exclusive: None,
            exclusive_off_state: false,
            exit_time: true,
            actions: vec![Action::Clip { guid }],
        };
        Some((toggle, clip))
    }
}

impl super::MenuObjects {
    /// The object of a takeover's toggle: in `Takeovers` under the root, made after every other toggle's object,
    /// so VRCFury builds its layer after theirs.
    pub(super) fn takeover(&mut self, toggle: &VrcToggle, component: &str) -> Obj {
        self.root();
        let parent = self.object(
            format!("{}\0takeovers", Self::ROOT),
            Some(Self::ROOT),
            "Takeovers",
        );
        let key = format!("{}\0takeover\0{component}", Self::ROOT);
        Obj::Menu(self.object(key, Some(&parent), &toggle.label))
    }
}

/// An `AnimationClip` asset (`.anim`, Unity text YAML) holding each curve at its value for one frame.
fn clip_yaml(name: &str, curves: &[Curve]) -> String {
    let key = |value: &str, time: f32| {
        format!(
            "      - serializedVersion: 3\n        time: {}\n        value: {value}\n        inSlope: 0\n        \
             outSlope: 0\n        tangentMode: 136\n        weightedMode: 0\n        inWeight: 0.33333334\n        \
             outWeight: 0.33333334\n",
            num(time)
        )
    };
    let mut floats = String::new();
    let mut pptrs = String::new();
    for c in curves {
        match c {
            Curve::Float {
                path,
                attribute,
                class,
                value,
            } => {
                let v = num(*value);
                floats.push_str(&format!(
                    "  - curve:\n      serializedVersion: 2\n      m_Curve:\n{}{}      m_PreInfinity: 2\n      \
                     m_PostInfinity: 2\n      m_RotationOrder: 4\n    attribute: {}\n    path: {}\n    \
                     classID: {class}\n    script: {{fileID: 0}}\n",
                    key(&v, 0.0),
                    key(&v, CLIP_LENGTH),
                    crate::unity::meta::yaml_str(attribute),
                    crate::unity::meta::yaml_str(path),
                ));
            }
            Curve::Material {
                path,
                index,
                class,
                guid,
            } => {
                let value = format!("{{fileID: {MATERIAL_FILE_ID}, guid: {guid}, type: 2}}");
                pptrs.push_str(&format!(
                    "  - curve:\n    - time: 0\n      value: {value}\n    - time: {}\n      value: {value}\n    \
                     attribute: m_Materials.Array.data[{index}]\n    path: {}\n    classID: {class}\n    \
                     script: {{fileID: 0}}\n",
                    num(CLIP_LENGTH),
                    crate::unity::meta::yaml_str(path),
                ));
            }
        }
    }
    let list = |s: &str| {
        if s.is_empty() {
            " []\n".to_owned()
        } else {
            format!("\n{s}")
        }
    };
    format!(
        "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!74 &{}\nAnimationClip:\n  m_ObjectHideFlags: 0\n  \
         m_CorrespondingSourceObject: {{fileID: 0}}\n  m_PrefabInstance: {{fileID: 0}}\n  m_PrefabAsset: {{fileID: 0}}\n  \
         m_Name: {}\n  serializedVersion: 7\n  m_Legacy: 0\n  m_Compressed: 0\n  m_UseHighQualityCurve: 1\n  \
         m_RotationCurves: []\n  m_CompressedRotationCurves: []\n  m_EulerCurves: []\n  m_PositionCurves: []\n  \
         m_ScaleCurves: []\n  m_FloatCurves:{}  m_PPtrCurves:{}  m_SampleRate: 60\n  m_WrapMode: 0\n  m_Bounds:\n    \
         m_Center: {{x: 0, y: 0, z: 0}}\n    m_Extent: {{x: 0, y: 0, z: 0}}\n  m_ClipBindingConstant:\n    \
         genericBindings: []\n    pptrCurveMapping: []\n  m_AnimationClipSettings:\n    serializedVersion: 2\n    \
         m_AdditiveReferencePoseClip: {{fileID: 0}}\n    m_AdditiveReferencePoseTime: 0\n    m_StartTime: 0\n    \
         m_StopTime: {}\n    m_OrientationOffsetY: 0\n    m_Level: 0\n    m_CycleOffset: 0\n    \
         m_HasAdditiveReferencePose: 0\n    m_LoopTime: 0\n    m_LoopBlend: 0\n    m_LoopBlendOrientation: 0\n    \
         m_LoopBlendPositionY: 0\n    m_LoopBlendPositionXZ: 0\n    m_KeepOriginalOrientation: 0\n    \
         m_KeepOriginalPositionY: 1\n    m_KeepOriginalPositionXZ: 0\n    m_HeightFromFeet: 0\n    m_Mirror: 0\n  \
         m_EditorCurves:{}  m_EulerEditorCurves: []\n  m_HasGenericRootTransform: 0\n  m_HasMotionFloatCurves: 0\n  \
         m_Events: []\n",
        super::components::CLIP_FILE_ID,
        crate::unity::meta::yaml_str(name),
        list(&floats),
        list(&pptrs),
        num(CLIP_LENGTH),
        list(&floats),
    )
}

/// The `.meta` of a takeover's clip.
pub fn clip_meta() -> crate::unity::Meta {
    crate::unity::Meta::Importer(format!(
        "NativeFormatImporter:\n  externalObjects: {{}}\n  mainObjectFileID: {}\n  userData: \n  \
         assetBundleName: \n  assetBundleVariant: \n",
        super::components::CLIP_FILE_ID
    ))
}
