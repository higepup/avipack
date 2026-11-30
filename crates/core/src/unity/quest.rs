//! Materials of the Quest (Android) variants: VRChat's mobile shader Toon Standard (task 032; doc/unity_formats.md,
//! Quest materials).
//!
//! Android only accepts the VRChat/Mobile shaders of the SDK on avatars. One mobile material is written per Poiyomi
//! material (`poiyomi::materials`), at `Materials/Quest/<name>.mat`, using the same repacked texture files (the
//! textures are imported once; their Android override, `meta::texture`, sizes them for Android). The Quest prefab
//! variants assign these materials to every renderer slot (`prefab`).
//!
//! What carries over to `VRChat/Mobile/Toon Standard` (VRChat SDK 3.10.6, `ToonStandard.shader`):
//! - base colour -> `_MainTex` (RGB; the shader is opaque only, so cutout and fade are lost: a warning)
//! - normal -> `_BumpMap` + `USE_NORMAL_MAPS`
//! - Poiyomi's packed metallic map (R metallic, G smoothness) -> `_MetallicMap` channel R and `_GlossMap` channel G,
//!   strengths 1, + `USE_SPECULAR`
//! - emission -> `_EmissionMap` with `_EmissionColor` white (its default black would hide the map)
//! - occlusion -> `_OcclusionMap` channel R + `USE_OCCLUSION_MAP`
//! - double-sided -> `_Culling` 0 (else 2)
//! - the shadow ramp: `ShadowRampRealisticSoft`, the one the shader's editor sets when it resets the lighting
//!
//! Dropped (info): height (no parallax), outline mask (the outline version of Toon Standard is PC only), UV tile
//! discard (Poiyomi only).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::config::AvatarConfig;
use crate::derived::{Severity, Subject, Warning};
use crate::textures::repack::Slot;
use crate::unity::meta::yaml_str;
use crate::unity::poiyomi::{
    MATERIAL_FILE_ID, MATERIALS_FOLDER, PoiyomiMaterial, RenderingPreset, SHADER_FILE_ID,
    TEXTURE_FILE_ID, UnityMaterials, material_meta,
};
use crate::unity::{AvatarPackage, PackageError, UnityGuid};

/// The shader's name.
pub const SHADER_NAME: &str = "VRChat/Mobile/Toon Standard";
/// GUID of `Packages/com.vrchat.base/Runtime/VRCSDK/Sample Assets/Shaders/Mobile/ToonStandard/ToonStandard.shader`
/// (VRChat Base SDK 3.10.6).
pub const SHADER_GUID: &str = "e765db0afa7ecfc44ade2e4e2491f65a";
/// GUID of the shader's default shadow ramp, `ToonStandard/Resources/VRChat/ShadowRampRealisticSoft.png`
/// (256 x 32, no mipmaps).
pub const RAMP_GUID: &str = "636cf1b5dfca6f54b94ca3d2ff8216c9";
/// Folder of the Quest materials, relative to the avatar folder.
pub const FOLDER: &str = "Materials/Quest";

/// Warning codes (`locales/en/unity.ftl`).
pub mod codes {
    /// A material's PC version is transparent (cutout / fade); Toon Standard is opaque (`$material`).
    pub const TRANSPARENCY: &str = "warn-unity-quest-transparency";
    /// Maps of a material the mobile shader has no slot for (`$material`, `$maps`): info.
    pub const MAPS_DROPPED: &str = "warn-unity-quest-maps-dropped";
    /// A Quest variant has toggles that hide faces with UV tile discard, which only Poiyomi has (`$variant`): info.
    pub const UV_DISCARD: &str = "warn-unity-quest-uv-discard";
    /// Every code.
    pub const ALL: &[&str] = &[TRANSPARENCY, MAPS_DROPPED, UV_DISCARD];
}

/// The slots Toon Standard takes over, with the property each fills.
const SLOTS: [(Slot, &str); 5] = [
    (Slot::BaseColor, "_MainTex"),
    (Slot::Normal, "_BumpMap"),
    (Slot::Metallic, "_MetallicMap"),
    (Slot::Emission, "_EmissionMap"),
    (Slot::Occlusion, "_OcclusionMap"),
];

/// A slot's name in the `$maps` of [`codes::MAPS_DROPPED`].
fn slot_name(slot: Slot) -> &'static str {
    match slot {
        Slot::BaseColor => "base colour",
        Slot::Normal => "normal",
        Slot::Metallic => "metallic",
        Slot::Emission => "emission",
        Slot::Occlusion => "occlusion",
        Slot::Height => "height",
        Slot::OutlineMask => "outline mask",
        Slot::ShadowRampMask => "shadow ramp mask",
    }
}

/// Whether Toon Standard has a slot for a Poiyomi slot's map.
pub fn carries_over(slot: Slot) -> bool {
    SLOTS.iter().any(|(k, _)| *k == slot)
}

/// One Toon Standard material.
#[derive(Debug, Clone, PartialEq)]
pub struct QuestMaterial {
    /// The material's name in the model.
    pub name: String,
    /// File name without `.mat` (the Poiyomi material's, in its own folder); also the material's `m_Name`.
    pub file_stem: String,
    pub double_sided: bool,
    /// Filled slots -> the repacked file (the Poiyomi material's files).
    pub slots: BTreeMap<Slot, String>,
}

impl QuestMaterial {
    /// The mobile version of a Poiyomi material, and what it loses.
    pub fn from_poiyomi(m: &PoiyomiMaterial) -> (Self, Vec<Warning>) {
        let mut warnings = Vec::new();
        let subject = Some(Subject::Material {
            name: m.name.clone(),
        });
        if m.preset != RenderingPreset::Opaque {
            warnings.push(Warning {
                severity: Severity::Warning,
                code: codes::TRANSPARENCY.into(),
                args: BTreeMap::from([("material".to_owned(), m.name.clone())]),
                subject: subject.clone(),
            });
        }
        let dropped: Vec<&str> = m
            .slots
            .keys()
            .filter(|s| !SLOTS.iter().any(|(k, _)| k == *s))
            .map(|s| slot_name(*s))
            .collect();
        if !dropped.is_empty() {
            warnings.push(Warning {
                severity: Severity::Info,
                code: codes::MAPS_DROPPED.into(),
                args: BTreeMap::from([
                    ("material".to_owned(), m.name.clone()),
                    ("maps".to_owned(), dropped.join(", ")),
                ]),
                subject,
            });
        }
        let slots = m
            .slots
            .iter()
            .filter(|(s, _)| SLOTS.iter().any(|(k, _)| k == *s))
            .map(|(s, f)| (*s, f.clone()))
            .collect();
        (
            Self {
                name: m.name.clone(),
                file_stem: m.file_stem.clone(),
                double_sided: m.double_sided,
                slots,
            },
            warnings,
        )
    }

    /// Path relative to the avatar folder.
    pub fn path(&self) -> String {
        format!("{FOLDER}/{}.mat", self.file_stem)
    }

    /// The shader keywords the material needs (local `shader_feature`s the shader's editor turns on).
    pub fn keywords(&self) -> BTreeSet<&'static str> {
        let mut k = BTreeSet::new();
        for slot in self.slots.keys() {
            match slot {
                Slot::Normal => k.insert("USE_NORMAL_MAPS"),
                Slot::Metallic => k.insert("USE_SPECULAR"),
                Slot::Occlusion => k.insert("USE_OCCLUSION_MAP"),
                _ => false,
            };
        }
        k
    }

    /// The float properties the material sets (`m_Floats`). The shader's `Int` properties (culling, channels) are
    /// ShaderLab's legacy `Int`, which Unity stores as a float: written in `m_Ints` they are ignored (found in the
    /// Android import check, task 032; only `Integer` properties go in `m_Ints`).
    pub fn floats(&self) -> BTreeMap<&'static str, f32> {
        let mut f = BTreeMap::from([("_Culling", if self.double_sided { 0.0 } else { 2.0 })]);
        if self.slots.contains_key(&Slot::Metallic) {
            // Poiyomi's packed map: R metallic, G smoothness
            f.insert("_MetallicMapChannel", 0.0);
            f.insert("_GlossMapChannel", 1.0);
            f.insert("_MetallicStrength", 1.0);
            f.insert("_GlossStrength", 1.0);
        }
        if self.slots.contains_key(&Slot::Occlusion) {
            f.insert("_OcclusionMapChannel", 0.0);
        }
        f
    }

    /// The `.mat` file. `texture_guid` gives the GUID of a repacked file; a slot whose file has none is left out.
    pub fn to_yaml(&self, texture_guid: impl Fn(&str) -> Option<UnityGuid>) -> String {
        let mut s = String::new();
        let _ = write!(
            s,
            "%YAML 1.1
%TAG !u! tag:unity3d.com,2011:
--- !u!21 &{MATERIAL_FILE_ID}
Material:
  serializedVersion: 8
  m_ObjectHideFlags: 0
  m_CorrespondingSourceObject: {{fileID: 0}}
  m_PrefabInstance: {{fileID: 0}}
  m_PrefabAsset: {{fileID: 0}}
  m_Name: {}
  m_Shader: {{fileID: {SHADER_FILE_ID}, guid: {SHADER_GUID}, type: 3}}
  m_Parent: {{fileID: 0}}
  m_ModifiedSerializedProperties: 0
",
            yaml_str(&self.file_stem)
        );
        let keywords = self.keywords();
        if keywords.is_empty() {
            s.push_str("  m_ValidKeywords: []\n");
        } else {
            s.push_str("  m_ValidKeywords:\n");
            for k in &keywords {
                let _ = writeln!(s, "  - {k}");
            }
        }
        // GPU instancing on, as VRChat asks for mobile materials
        s.push_str(
            "  m_InvalidKeywords: []
  m_LightmapFlags: 4
  m_EnableInstancingVariants: 1
  m_DoubleSidedGI: 0
  m_CustomRenderQueue: -1
  stringTagMap: {}
  disabledShaderPasses: []
  m_LockedProperties:\x20
  m_SavedProperties:
    serializedVersion: 3
    m_TexEnvs:
",
        );
        let mut textures: BTreeMap<&str, String> = BTreeMap::from([(
            "_Ramp",
            format!("{{fileID: {TEXTURE_FILE_ID}, guid: {RAMP_GUID}, type: 3}}"),
        )]);
        for (slot, file) in &self.slots {
            let Some(prop) = SLOTS.iter().find(|(k, _)| k == slot).map(|(_, p)| *p) else {
                continue;
            };
            let Some(guid) = texture_guid(file) else {
                continue;
            };
            textures.insert(
                prop,
                format!("{{fileID: {TEXTURE_FILE_ID}, guid: {guid}, type: 3}}"),
            );
            if *slot == Slot::Metallic {
                textures.insert(
                    "_GlossMap",
                    format!("{{fileID: {TEXTURE_FILE_ID}, guid: {guid}, type: 3}}"),
                );
            }
        }
        for (prop, texture) in &textures {
            let _ = write!(
                s,
                "    - {prop}:
        m_Texture: {texture}
        m_Scale: {{x: 1, y: 1}}
        m_Offset: {{x: 0, y: 0}}
"
            );
        }
        s.push_str("    m_Ints: []\n    m_Floats:\n");
        for (k, v) in self.floats() {
            let _ = writeln!(s, "    - {k}: {v}");
        }
        if self.slots.contains_key(&Slot::Emission) {
            s.push_str("    m_Colors:\n    - _EmissionColor: {r: 1, g: 1, b: 1, a: 1}\n");
        } else {
            s.push_str("    m_Colors: []\n");
        }
        s.push_str("  m_BuildTextureStacks: []\n");
        s
    }
}

/// The Quest materials: one per Poiyomi material, when a Quest variant is built for Unity
/// ([`AvatarConfig::builds_quest`]); else none.
pub fn materials(
    config: &AvatarConfig,
    poiyomi: &[PoiyomiMaterial],
) -> (Vec<QuestMaterial>, Vec<Warning>) {
    if !config.builds_quest() {
        return (Vec::new(), Vec::new());
    }
    let mut warnings = Vec::new();
    let out = poiyomi
        .iter()
        .map(|m| {
            let (q, w) = QuestMaterial::from_poiyomi(m);
            warnings.extend(w);
            q
        })
        .collect();
    (out, warnings)
}

/// What [`add_to_package`] added.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuestMaterials {
    pub materials: Vec<QuestMaterial>,
    /// Material name (in the model) -> the Quest `.mat`'s GUID.
    pub guids: BTreeMap<String, UnityGuid>,
    pub warnings: Vec<Warning>,
}

/// Adds the Quest materials to `pkg`, next to the Poiyomi materials and textures `poiyomi` added.
pub fn add_to_package(
    pkg: &mut AvatarPackage,
    config: &AvatarConfig,
    poiyomi: &UnityMaterials,
) -> Result<QuestMaterials, PackageError> {
    let (materials, warnings) = materials(config, &poiyomi.materials);
    let mut guids = BTreeMap::new();
    for m in &materials {
        let yaml = m.to_yaml(|f| poiyomi.textures.get(f).copied());
        let guid = pkg.add_asset(&m.path(), yaml, material_meta())?;
        guids.insert(m.name.clone(), guid);
    }
    debug_assert!(FOLDER.starts_with(MATERIALS_FOLDER));
    Ok(QuestMaterials {
        materials,
        guids,
        warnings,
    })
}

#[cfg(test)]
mod tests;
