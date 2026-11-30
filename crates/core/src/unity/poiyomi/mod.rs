//! Poiyomi Toon (free) materials for the `.unitypackage` (doc/unity_formats.md, Poiyomi materials; task 018).
//!
//! One `.mat` per material of the model, written against Poiyomi Toon 10.0.31 (the shader GUID and property names
//! are shipped, nothing is looked up). A material lists only what differs from the shader's defaults: Unity loads
//! every other property at its default (checked in 2022.3, task 036). What the file sets:
//! - the rendering preset `_Mode` with the values Poiyomi's editor would set for it ([`presets`]): render queue,
//!   `RenderType` tag and blend / depth floats. Opaque, or Cutout when the base colour's alpha is used, or Fade when
//!   Blender blends the material (doc/mapping.md, materials)
//! - `_Cull` 0 for a double-sided material (no backface culling in Blender), else 2
//! - the textures of the repacking step (`textures::repack`, task 013) in their Poiyomi slots, and the section
//!   each needs turned on: Reflections & Specular for the packed metallic map (`_MochieBRDF` + `MOCHIE_PBR`,
//!   metallic multiplier 1, as its default 0 would ignore the map), emission (`_EnableEmission` + `_EMISSION`,
//!   strength 1), parallax for the height map (`_PoiParallax` + `POI_PARALLAX`), outlines for the outline mask
//!   (`_EnableOutlines`), and the `PROP_LIGHTINGAOMAPS` keyword for the AO map (a `TextureKeyword` property)
//! - UV tile discard (`_EnableUDIMDiscardOptions` + `POI_UDIMDISCARD`) on the materials of meshes with a
//!   discard layer (`model::uv_discard`, task 008): its UV channel, and the tiles hidden at rest
//!
//! [`add_to_package`] puts the textures (with their importer settings, `unity::meta`) and the materials into the
//! avatar's package; the prefab writer (019) assigns the materials by the GUIDs it returns.

mod presets;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;

pub use presets::{PRESET_FLOATS, PresetValues, RenderingPreset};

use crate::config::{AvatarConfig, Platform, ToggleAction};
use crate::derived::{DerivedData, ModelData, RenderMethod, Severity, Subject, Warning};
use crate::model::{export::meshes_to_export, uv_discard};
use crate::storage::fsutil;
use crate::targets::ToggleRef;
use crate::textures::repack::{Repack, Shader, Slot};
use crate::unity::meta::{TextureImport, texture_meta, yaml_str};
use crate::unity::{AvatarPackage, Meta, PackageError, UnityGuid};

/// The Poiyomi Toon version the materials are written against.
pub const VERSION: &str = "10.0.31";
/// The shader's name.
pub const SHADER_NAME: &str = ".poiyomi/Poiyomi Toon";
/// GUID of `Packages/com.poiyomi.toon/_PoiyomiShaders/Shaders/10.0/Toon/Poiyomi Toon.shader`.
pub const SHADER_GUID: &str = "e9f30272e2d12c945851329f504df73d";
/// File id of a shader asset's shader.
pub const SHADER_FILE_ID: i64 = 4800000;
/// File id of a material asset's material.
pub const MATERIAL_FILE_ID: i64 = 2100000;
/// File id of a texture asset's texture.
pub const TEXTURE_FILE_ID: i64 = 2800000;

/// Folder of the materials, relative to the avatar folder.
pub const MATERIALS_FOLDER: &str = "Materials";
/// Folder of the textures, relative to the avatar folder.
pub const TEXTURES_FOLDER: &str = "Textures";

/// Warning codes (`locales/en/unity.ftl`).
pub mod codes {
    /// Meshes with different UV tile discard settings share a material (`$material`, `$meshes`).
    pub const DISCARD_SHARED: &str = "warn-unity-material-discard-shared";
    /// Every code.
    pub const ALL: &[&str] = &[DISCARD_SHARED];
}

/// Poiyomi UV tile discard on a material.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TileDiscard {
    /// UV channel of the `UVDiscard` layer (0-3).
    pub uv_channel: u32,
    /// Tiles `(row, column)` hidden at rest. The prefab's rest state is every toggle off (VRCFury turns a toggle
    /// on through its actions), so a tile is hidden at rest when its key is above 0 with the toggle off, or when
    /// a toggle left out of Unity keeps it above 0 (`targets`, baked start state).
    pub discarded: BTreeSet<(u32, u32)>,
    /// Tiles a toggle built for Unity shows or hides (the prefab's VRCFury toggles animate
    /// `_UDIMDiscardRow<r>_<c>`): marked as animated for Thry's shader optimizer (`<property>Animated` tag), which
    /// locks the material at upload and would otherwise bake the property in.
    pub animated: BTreeSet<(u32, u32)>,
}

/// One Poiyomi material.
#[derive(Debug, Clone, PartialEq)]
pub struct PoiyomiMaterial {
    /// The material's name in the model.
    pub name: String,
    /// The asset's file name without `.mat` (file-system safe, unique in the package); also the material
    /// object's name, which Unity keeps equal to the file name.
    pub file_stem: String,
    pub preset: RenderingPreset,
    /// Both faces rendered (`_Cull` 0).
    pub double_sided: bool,
    /// Filled slots -> the repacked file (a [`Repack::files`] name).
    pub slots: BTreeMap<Slot, String>,
    /// UV tile discard, when a mesh using the material has a discard layer.
    pub discard: Option<TileDiscard>,
}

impl PoiyomiMaterial {
    /// The floats the material sets, by property name.
    pub fn floats(&self) -> BTreeMap<String, f32> {
        let mut f = BTreeMap::new();
        let mut set = |k: &str, v: f32| {
            f.insert(k.to_owned(), v);
        };
        set("_Mode", self.preset.mode() as f32);
        let values = self.preset.values();
        for (k, v) in PRESET_FLOATS.iter().zip(values.floats) {
            set(k, v);
        }
        set("_Cull", if self.double_sided { 0.0 } else { 2.0 });
        for slot in self.slots.keys() {
            match slot {
                Slot::Metallic => {
                    set("_MochieBRDF", 1.0);
                    set("_MochieMetallicMultiplier", 1.0);
                }
                Slot::Emission => {
                    set("_EnableEmission", 1.0);
                    set("_EmissionStrength", 1.0);
                }
                Slot::Height => set("_PoiParallax", 1.0),
                Slot::OutlineMask => set("_EnableOutlines", 1.0),
                _ => {}
            }
        }
        if let Some(d) = &self.discard {
            set("_EnableUDIMDiscardOptions", 1.0);
            set("_UDIMDiscardUV", d.uv_channel as f32);
            for (row, column) in &d.discarded {
                set(&format!("_UDIMDiscardRow{row}_{column}"), 1.0);
            }
        }
        f
    }

    /// The shader keywords the material needs (`ThryToggle` / `TextureKeyword` properties that are on).
    pub fn keywords(&self) -> BTreeSet<&'static str> {
        let mut k = BTreeSet::new();
        for slot in self.slots.keys() {
            match slot {
                Slot::Metallic => k.insert("MOCHIE_PBR"),
                Slot::Emission => k.insert("_EMISSION"),
                Slot::Height => k.insert("POI_PARALLAX"),
                Slot::Occlusion => k.insert("PROP_LIGHTINGAOMAPS"),
                _ => false,
            };
        }
        if self.discard.is_some() {
            k.insert("POI_UDIMDISCARD");
        }
        k
    }

    /// The `.mat` file. `texture_guid` gives the GUID of a repacked file; a slot whose file has none is left out.
    pub fn to_yaml(&self, texture_guid: impl Fn(&str) -> Option<UnityGuid>) -> String {
        let values = self.preset.values();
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
        let _ = write!(
            s,
            "  m_InvalidKeywords: []
  m_LightmapFlags: 4
  m_EnableInstancingVariants: 0
  m_DoubleSidedGI: 0
  m_CustomRenderQueue: {}
  stringTagMap:
    RenderType: {}
{}  disabledShaderPasses: []
  m_LockedProperties:\x20
  m_SavedProperties:
    serializedVersion: 3
",
            values.render_queue,
            values.render_type,
            self.discard
                .iter()
                .flat_map(|d| &d.animated)
                .map(|(row, column)| format!(
                    "    _UDIMDiscardRow{row}_{column}Animated: 1
"
                ))
                .collect::<String>()
        );
        let textures: BTreeMap<&str, UnityGuid> = self
            .slots
            .iter()
            .filter_map(|(slot, file)| {
                Some((Shader::Poiyomi.property(*slot)?, texture_guid(file)?))
            })
            .collect();
        if textures.is_empty() {
            s.push_str("    m_TexEnvs: []\n");
        } else {
            s.push_str("    m_TexEnvs:\n");
            for (prop, guid) in &textures {
                let _ = write!(
                    s,
                    "    - {prop}:
        m_Texture: {{fileID: {TEXTURE_FILE_ID}, guid: {guid}, type: 3}}
        m_Scale: {{x: 1, y: 1}}
        m_Offset: {{x: 0, y: 0}}
"
                );
            }
        }
        s.push_str("    m_Ints: []\n    m_Floats:\n");
        for (k, v) in self.floats() {
            let _ = writeln!(s, "    - {k}: {v}");
        }
        s.push_str("    m_Colors: []\n  m_BuildTextureStacks: []\n");
        s
    }
}

/// The `.meta` importer settings of a material.
pub fn material_meta() -> Meta {
    // Unity writes a space after the empty values
    Meta::Importer(format!(
        "NativeFormatImporter:\n  externalObjects: {{}}\n  mainObjectFileID: {MATERIAL_FILE_ID}\n  \
         userData: \n  assetBundleName: \n  assetBundleVariant: \n"
    ))
}

/// The rendering preset of a material: Opaque, or with the base colour's alpha used Fade when Blender blends it
/// (`BLENDED`, legacy `BLEND`) and Cutout otherwise (doc/mapping.md, materials).
pub fn preset_for(render_method: RenderMethod, alpha_used: bool) -> RenderingPreset {
    match (alpha_used, render_method) {
        (false, _) => RenderingPreset::Opaque,
        (true, RenderMethod::Blended | RenderMethod::Blend) => RenderingPreset::Fade,
        (true, _) => RenderingPreset::Cutout,
    }
}

/// The materials of the Unity output: every material a slot of an exported mesh holds or a toggle swaps in, in
/// the model's material order. Empty when Unity is not a target.
pub fn materials(
    derived: &DerivedData,
    config: &AvatarConfig,
    repack: &Repack,
) -> (Vec<PoiyomiMaterial>, Vec<Warning>) {
    let Some(model) = derived.model.as_ref() else {
        return (Vec::new(), Vec::new());
    };
    if !config.targets.has(Platform::Unity) {
        return (Vec::new(), Vec::new());
    }
    let exported = meshes_to_export(model, config);
    let mut used: HashSet<&str> = model
        .meshes
        .iter()
        .filter(|m| exported.contains(&m.name.as_str()))
        .flat_map(|m| m.material_slots.iter().flatten())
        .map(String::as_str)
        .collect();
    for t in &config.toggles {
        for a in &t.actions {
            if let ToggleAction::Material { material, .. } = a {
                used.insert(material);
            }
        }
    }
    let (discard, warnings) = discard_settings(model, config);
    let mut taken = HashSet::new();
    let out = model
        .materials
        .iter()
        .filter(|m| used.contains(m.name.as_str()))
        .map(|m| {
            let slots = repack
                .material(&m.name, Platform::Unity)
                .map(|t| t.slots.clone())
                .unwrap_or_default();
            let alpha = slots
                .get(&Slot::BaseColor)
                .and_then(|f| repack.file(f))
                .is_some_and(|f| f.alpha_used);
            PoiyomiMaterial {
                name: m.name.clone(),
                file_stem: unique_stem(&m.name, &mut taken),
                preset: preset_for(m.render_method, alpha),
                double_sided: m.double_sided,
                slots,
                discard: discard.get(&m.name).cloned(),
            }
        })
        .collect();
    (out, warnings)
}

fn unique_stem(name: &str, taken: &mut HashSet<String>) -> String {
    let base = fsutil::safe_file_name(name);
    let base = if name.trim().is_empty() || base.is_empty() {
        "Material".to_owned()
    } else {
        base
    };
    let mut n = 1;
    loop {
        let stem = if n == 1 {
            base.clone()
        } else {
            format!("{base}_{n}")
        };
        if taken.insert(stem.to_lowercase()) {
            return stem;
        }
        n += 1;
    }
}

/// UV tile discard per material, from the discard layers of the meshes using it. Meshes with different settings
/// sharing a material get the first mesh's and a warning: the channel and the tiles hidden at rest are material
/// values (toggles animate them per renderer, but the rest state is shared).
fn discard_settings(
    model: &ModelData,
    config: &AvatarConfig,
) -> (BTreeMap<String, TileDiscard>, Vec<Warning>) {
    let (plans, _) = uv_discard::plan(model, config);
    let baked = config.baked(Platform::Unity, None);
    let mut per_material: BTreeMap<String, Vec<(String, TileDiscard)>> = BTreeMap::new();
    for plan in &plans {
        if plan.uv_channel > uv_discard::MAX_UV_CHANNEL {
            continue; // uv_discard already reports it
        }
        let source = config
            .clones
            .iter()
            .find(|c| c.name == plan.mesh)
            .map_or(plan.mesh.as_str(), |c| c.source.as_str());
        let Some(mesh) = model.meshes.iter().find(|m| m.name == source) else {
            continue;
        };
        let discarded = plan
            .tiles
            .iter()
            .filter(|t| {
                baked
                    .discarded
                    .contains(&(plan.mesh.clone(), t.key.clone()))
                    || baked
                        .discarded
                        .contains(&(source.to_owned(), t.key.clone()))
                    || hidden_while_off(config, source, &t.key)
            })
            .map(|t| (t.row, t.column))
            .collect();
        let animated = plan
            .tiles
            .iter()
            .filter(|t| {
                discard_toggle(config, source, &t.key)
                    .is_some_and(|(off, on)| (off > 0.0) != (on > 0.0))
            })
            .map(|t| (t.row, t.column))
            .collect();
        let d = TileDiscard {
            uv_channel: plan.uv_channel,
            discarded,
            animated,
        };
        let names: BTreeSet<&String> = mesh.material_slots.iter().flatten().collect();
        for name in names {
            per_material
                .entry(name.clone())
                .or_default()
                .push((plan.mesh.clone(), d.clone()));
        }
    }
    let mut warnings = Vec::new();
    let out = per_material
        .into_iter()
        .map(|(material, list)| {
            let same = |a: &TileDiscard, b: &TileDiscard| {
                a.uv_channel == b.uv_channel && a.discarded == b.discarded
            };
            if list.iter().any(|(_, d)| !same(d, &list[0].1)) {
                let meshes: Vec<&str> = list.iter().map(|(m, _)| m.as_str()).collect();
                warnings.push(Warning {
                    severity: Severity::Warning,
                    code: codes::DISCARD_SHARED.to_owned(),
                    args: BTreeMap::from([
                        ("material".to_owned(), material.clone()),
                        ("meshes".to_owned(), meshes.join(", ")),
                    ]),
                    subject: Some(Subject::Material {
                        name: material.clone(),
                    }),
                });
            }
            let animated = list
                .iter()
                .flat_map(|(_, d)| d.animated.iter().copied())
                .collect();
            let mut first = list.into_iter().next().map(|(_, d)| d).unwrap_or_default();
            first.animated = animated;
            (material, first)
        })
        .collect();
    (out, warnings)
}

/// Whether a toggle built for Unity with UV tile discard on `key` keeps the key above 0 while off.
fn hidden_while_off(config: &AvatarConfig, mesh: &str, key: &str) -> bool {
    config.all_toggles().into_iter().any(|t| {
        if !config.builds(t, Platform::Unity) {
            return false;
        }
        match t {
            ToggleRef::ShapeKey {
                mesh: m,
                key: k,
                toggle,
            } => m == mesh && k == key && toggle.uv_discard && toggle.off_value > 0.0,
            ToggleRef::Toggle(t) => t.actions.iter().any(|a| {
                matches!(a, ToggleAction::ShapeKey { mesh: m, key: k, off_value, uv_discard: true, .. }
                    if m == mesh && k == key && *off_value > 0.0)
            }),
            ToggleRef::Slider { .. } => false,
        }
    })
}

/// The off and on values of the first toggle built for Unity that drives `key` on `mesh` with UV tile discard.
pub(crate) fn discard_toggle(config: &AvatarConfig, mesh: &str, key: &str) -> Option<(f32, f32)> {
    config.all_toggles().into_iter().find_map(|t| {
        if !config.builds(t, Platform::Unity) {
            return None;
        }
        match t {
            ToggleRef::ShapeKey {
                mesh: m,
                key: k,
                toggle,
            } if m == mesh && k == key && toggle.uv_discard => {
                Some((toggle.off_value, toggle.on_value))
            }
            ToggleRef::Toggle(t) => t.actions.iter().find_map(|a| match a {
                ToggleAction::ShapeKey {
                    mesh: m,
                    key: k,
                    off_value,
                    on_value,
                    uv_discard: true,
                } if m == mesh && k == key => Some((*off_value, *on_value)),
                _ => None,
            }),
            _ => None,
        }
    })
}

/// What [`add_to_package`] added.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UnityMaterials {
    /// The materials, in [`materials`] order.
    pub materials: Vec<PoiyomiMaterial>,
    /// Material name (in the model) -> the `.mat`'s GUID; the material is fileID [`MATERIAL_FILE_ID`] in it.
    pub guids: BTreeMap<String, UnityGuid>,
    /// Repacked file name -> the texture's GUID.
    pub textures: BTreeMap<String, UnityGuid>,
    pub warnings: Vec<Warning>,
}

/// Why [`add_to_package`] failed.
#[derive(Debug, thiserror::Error)]
pub enum MaterialError {
    /// A repacked texture could not be read.
    #[error("{}: {source}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Package(#[from] PackageError),
}

/// Adds the Poiyomi materials and the textures they use to `pkg`: `Textures/<file>` with its TextureImporter
/// settings (`unity::meta`), `Materials/<name>.mat` with a NativeFormatImporter `.meta`.
pub fn add_to_package(
    pkg: &mut AvatarPackage,
    derived: &DerivedData,
    config: &AvatarConfig,
    repack: &Repack,
) -> Result<UnityMaterials, MaterialError> {
    let (materials, warnings) = materials(derived, config, repack);
    let mut textures = BTreeMap::new();
    for file in materials.iter().flat_map(|m| m.slots.values()) {
        if textures.contains_key(file) {
            continue;
        }
        let Some(out) = repack.file(file) else {
            continue;
        };
        let bytes = std::fs::read(&out.path).map_err(|source| MaterialError::Read {
            path: out.path.clone(),
            source,
        })?;
        let mut import = TextureImport::new(
            out.layout.role(),
            &out.file_name,
            &config.textures.output,
            out.alpha_used,
        );
        if config.builds_quest() {
            // the Quest materials (`unity::quest`) use the same files
            import = import.with_android(&config.textures.output);
        }
        let guid = pkg.add_asset(
            &format!("{TEXTURES_FOLDER}/{}", out.file_name),
            bytes,
            texture_meta(&import),
        )?;
        textures.insert(file.clone(), guid);
    }
    let mut guids = BTreeMap::new();
    for m in &materials {
        let yaml = m.to_yaml(|f| textures.get(f).copied());
        let guid = pkg.add_asset(
            &format!("{MATERIALS_FOLDER}/{}.mat", m.file_stem),
            yaml,
            material_meta(),
        )?;
        guids.insert(m.name.clone(), guid);
    }
    Ok(UnityMaterials {
        materials,
        guids,
        textures,
        warnings,
    })
}

#[cfg(test)]
mod tests;
