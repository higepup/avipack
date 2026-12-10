//! Repacking the matched maps into the textures each target shader reads (doc/generation.md, texture repacking).
//!
//! - [`plan`] (pure): from the texture assignment (with the user's overrides, [`super::assign::assign`]) and the
//!   config, which files are needed: per material and target shader the slots it fills ([`MaterialTextures`])
//!   and the files behind them ([`Layout`] + the source maps). Unity gets Poiyomi Toon, Resonite the material's
//!   shader (XiexeToon, PBS Metallic, PBS Specular); a platform that is not a target gets nothing. The same
//!   layout from the same source maps is one file, shared by every material and shader that needs it
//! - [`run`]: writes the files (PNG) into a folder of the project cache, in parallel, cancellable between files
//!
//! Input files are only read. Pixel rules (normal flip, roughness, bit depth, EXR, sizes) are in `pixels.rs`; a
//! file is written no larger than its max size ([`super::size`]).

mod pixels;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::config::{AvatarConfig, Platform, ResoniteShader};
use crate::derived::{DerivedData, Severity, Subject, TextureRole, Warning};
use crate::storage::fsutil;

/// The folder under the project cache the textures are written to.
pub const CACHE_FOLDER: &str = "textures";

/// Where [`run`] writes for a project: `<project cache>/textures`.
pub fn cache_dir(project_cache: &Path) -> PathBuf {
    project_cache.join(CACHE_FOLDER)
}

/// Fluent keys of the warnings this module writes (`locales/en/textures.ftl`).
pub mod codes {
    /// Every repack warning starts with this.
    pub const PREFIX: &str = "warn-repack-";
    /// A source map could not be read; the file is written without it. Args: `material`, `file`.
    pub const UNREADABLE: &str = "warn-repack-unreadable";
    /// Maps of different sizes packed into one file: the smaller ones are scaled up. Args: `material`, `file`,
    /// `width`, `height` (the size written).
    pub const RESIZED: &str = "warn-repack-resized";
    /// The shader has no slot for a map the material has. Args: `material`, `shader`, `role`, `file`.
    pub const NO_SLOT: &str = "warn-repack-no-slot";
    /// Height map on a double-sided PBS material (the dual-sided shaders have none). Args: `material`, `shader`,
    /// `file`.
    pub const HEIGHT_DUAL_SIDED: &str = "warn-repack-height-dual-sided";
    /// A metallic map without smoothness or roughness: smoothness 0.5 is written. Args: `material`.
    pub const SMOOTHNESS_DEFAULT: &str = "warn-repack-smoothness-default";

    /// Every key, for the translation test.
    pub const ALL: &[&str] = &[
        UNREADABLE,
        RESIZED,
        NO_SLOT,
        HEIGHT_DUAL_SIDED,
        SMOOTHNESS_DEFAULT,
    ];
}

/// A target shader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shader {
    /// Poiyomi Toon (free), Unity.
    Poiyomi,
    /// `XiexeToonMaterial`, Resonite.
    XiexeToon,
    /// `PBS_Metallic` / `PBS_DualSidedMetallic`, Resonite.
    PbsMetallic,
    /// `PBS_Specular` / `PBS_DualSidedSpecular`, Resonite.
    PbsSpecular,
}

impl Shader {
    /// The Resonite shader of the config.
    pub fn resonite(shader: ResoniteShader) -> Self {
        match shader {
            ResoniteShader::XiexeToon => Self::XiexeToon,
            ResoniteShader::PbsMetallic => Self::PbsMetallic,
            ResoniteShader::PbsSpecular => Self::PbsSpecular,
        }
    }

    /// The platform the shader is for.
    pub fn platform(self) -> Platform {
        match self {
            Self::Poiyomi => Platform::Unity,
            _ => Platform::Resonite,
        }
    }

    /// The shader's id in the translations (`$shader`).
    pub fn id(self) -> &'static str {
        match self {
            Self::Poiyomi => "poiyomi",
            Self::XiexeToon => "xiexeToon",
            Self::PbsMetallic => "pbsMetallic",
            Self::PbsSpecular => "pbsSpecular",
        }
    }

    /// The material property / field the slot goes into (Poiyomi 10.0.31 property names, Resonite field names
    /// from doc/mapping.md); `None` when the shader has no such slot.
    pub fn property(self, slot: Slot) -> Option<&'static str> {
        use Shader::*;
        use Slot::*;
        Some(match (self, slot) {
            (Poiyomi, BaseColor) => "_MainTex",
            (Poiyomi, Normal) => "_BumpMap",
            (Poiyomi, Metallic) => "_MochieMetallicMaps",
            (Poiyomi, Emission) => "_EmissionMap",
            (Poiyomi, Occlusion) => "_LightingAOMaps",
            (Poiyomi, Height) => "_HeightMap",
            (Poiyomi, OutlineMask) => "_OutlineMask",
            (XiexeToon, BaseColor) => "MainTexture",
            (XiexeToon, Normal) => "NormalMap",
            (XiexeToon, Metallic) => "MetallicGlossMap",
            (XiexeToon, Emission) => "EmissionMap",
            (XiexeToon, Occlusion) => "OcclusionMap",
            (XiexeToon, OutlineMask) => "OutlineMask",
            (XiexeToon, ShadowRampMask) => "ShadowRampMask",
            (PbsMetallic | PbsSpecular, BaseColor) => "AlbedoTexture",
            (PbsMetallic | PbsSpecular, Normal) => "NormalMap",
            (PbsMetallic, Metallic) => "MetallicMap",
            (PbsSpecular, Metallic) => "SpecularMap",
            (PbsMetallic | PbsSpecular, Emission) => "EmissiveMap",
            (PbsMetallic | PbsSpecular, Occlusion) => "OcclusionMap",
            (PbsMetallic | PbsSpecular, Height) => "HeightMap",
            _ => return None,
        })
    }

    /// The layout the shader reads in a slot.
    fn layout(self, slot: Slot, metallic_source: bool) -> Layout {
        match slot {
            Slot::BaseColor if self == Self::PbsSpecular && metallic_source => {
                Layout::BaseColorSpecular
            }
            Slot::BaseColor => Layout::BaseColor,
            Slot::Normal => Layout::Normal,
            Slot::Metallic => match self {
                Self::Poiyomi => Layout::PoiyomiPacked,
                Self::XiexeToon | Self::PbsMetallic => Layout::MetallicGloss,
                Self::PbsSpecular => Layout::SpecularGloss,
            },
            Slot::Emission => Layout::Emission,
            Slot::Occlusion => Layout::Occlusion,
            Slot::Height => Layout::Height,
            Slot::OutlineMask => Layout::OutlineMask,
            Slot::ShadowRampMask => Layout::ShadowRampMask,
        }
    }
}

/// A texture slot of a material, by meaning; [`Shader::property`] names it per shader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Slot {
    /// Albedo + alpha.
    BaseColor,
    /// Normal map.
    Normal,
    /// The metallic / smoothness map (Poiyomi's packed maps, Xiexe / PBS Metallic `MetallicGlossMap` /
    /// `MetallicMap`, PBS Specular `SpecularMap`).
    Metallic,
    /// Emission.
    Emission,
    /// Ambient occlusion.
    Occlusion,
    /// Height (parallax).
    Height,
    /// Outline mask.
    OutlineMask,
    /// Xiexe shadow ramp mask.
    ShadowRampMask,
}

impl Slot {
    /// Every slot, in this order.
    pub const ALL: [Slot; 8] = [
        Slot::BaseColor,
        Slot::Normal,
        Slot::Metallic,
        Slot::Emission,
        Slot::Occlusion,
        Slot::Height,
        Slot::OutlineMask,
        Slot::ShadowRampMask,
    ];
}

/// What a written file holds, channel by channel. Colour channels are sRGB, the rest linear data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layout {
    /// RGB base colour, A opacity (the opacity map, else the base colour's own alpha; no alpha channel when
    /// neither has one). Poiyomi `_MainTex`, Xiexe `MainTexture`, PBS Metallic `AlbedoTexture`.
    BaseColor,
    /// PBS Specular albedo: base colour x (1 - metallic) in linear space, A like [`Layout::BaseColor`].
    BaseColorSpecular,
    /// RGB normal, OpenGL convention (Y+, green up): DirectX maps get their green flipped.
    Normal,
    /// Poiyomi `_MochieMetallicMaps`: R metallic, G smoothness, B reflection mask (1), A specular mask (1).
    PoiyomiPacked,
    /// Xiexe `MetallicGlossMap`, PBS Metallic `MetallicMap`: R metallic, G 0, B 0, A smoothness.
    MetallicGloss,
    /// PBS Specular `SpecularMap`: RGB specular colour (sRGB) from metallic and base colour, A smoothness.
    SpecularGloss,
    /// RGB emission colour.
    Emission,
    /// Grayscale ambient occlusion.
    Occlusion,
    /// Grayscale height.
    Height,
    /// Grayscale outline mask.
    OutlineMask,
    /// Grayscale shadow ramp mask.
    ShadowRampMask,
}

impl Layout {
    /// File name suffix: `<material>_<suffix>.png`.
    pub fn suffix(self) -> &'static str {
        match self {
            Self::BaseColor => "BaseColor",
            Self::BaseColorSpecular => "BaseColorSpecular",
            Self::Normal => "Normal",
            Self::PoiyomiPacked => "PoiyomiPacked",
            Self::MetallicGloss => "MetallicGloss",
            Self::SpecularGloss => "SpecularGloss",
            Self::Emission => "Emission",
            Self::Occlusion => "Occlusion",
            Self::Height => "Height",
            Self::OutlineMask => "OutlineMask",
            Self::ShadowRampMask => "ShadowRampMask",
        }
    }

    /// The role whose import settings fit the file (`unity::meta::TextureImport::new`): colour maps sRGB, the
    /// normal map as a normal map, the rest linear data. [`Layout::SpecularGloss`] is a colour (sRGB) map.
    pub fn role(self) -> TextureRole {
        match self {
            Self::BaseColor | Self::BaseColorSpecular | Self::SpecularGloss => {
                TextureRole::BaseColor
            }
            Self::Normal => TextureRole::Normal,
            Self::PoiyomiPacked | Self::MetallicGloss => TextureRole::MetallicSmoothness,
            Self::Emission => TextureRole::Emission,
            Self::Occlusion => TextureRole::Occlusion,
            Self::Height => TextureRole::Height,
            Self::OutlineMask => TextureRole::OutlineMask,
            Self::ShadowRampMask => TextureRole::ShadowRampMask,
        }
    }

    /// Whether the RGB channels are sRGB colour (else linear data).
    pub fn srgb(self) -> bool {
        self.role() == TextureRole::BaseColor || self == Self::Emission
    }

    /// The source roles the layout reads.
    fn inputs(self) -> &'static [TextureRole] {
        use TextureRole::*;
        match self {
            Self::BaseColor => &[BaseColor, Opacity],
            Self::BaseColorSpecular => &[BaseColor, Opacity, Metallic, MetallicSmoothness],
            Self::Normal => &[Normal, NormalDirectX],
            Self::PoiyomiPacked | Self::MetallicGloss => {
                &[Metallic, MetallicSmoothness, Smoothness, Roughness]
            }
            Self::SpecularGloss => &[
                BaseColor,
                Metallic,
                MetallicSmoothness,
                Smoothness,
                Roughness,
            ],
            Self::Emission => &[Emission],
            Self::Occlusion => &[Occlusion],
            Self::Height => &[Height],
            Self::OutlineMask => &[OutlineMask],
            Self::ShadowRampMask => &[ShadowRampMask],
        }
    }
}

/// The roles that give a metallic / smoothness slot something to read.
const METALLIC_ROLES: &[TextureRole] = &[
    TextureRole::Metallic,
    TextureRole::MetallicSmoothness,
    TextureRole::Smoothness,
    TextureRole::Roughness,
];

/// Which map roles fill a slot.
fn slot_roles(slot: Slot) -> &'static [TextureRole] {
    use TextureRole as R;
    match slot {
        Slot::BaseColor => &[R::BaseColor, R::Opacity],
        Slot::Normal => &[R::Normal, R::NormalDirectX],
        Slot::Metallic => METALLIC_ROLES,
        Slot::Emission => &[R::Emission],
        Slot::Occlusion => &[R::Occlusion],
        Slot::Height => &[R::Height],
        Slot::OutlineMask => &[R::OutlineMask],
        Slot::ShadowRampMask => &[R::ShadowRampMask],
    }
}

/// One file to write.
#[derive(Debug, Clone, PartialEq)]
pub struct FileJob {
    /// File name in the output folder.
    pub file_name: String,
    /// What it holds.
    pub layout: Layout,
    /// The source maps it reads: role -> image path.
    pub sources: BTreeMap<TextureRole, String>,
    /// The first material that uses it (warnings name it).
    pub material: String,
    /// Longer side at most this many pixels: a larger file is scaled down when it is written
    /// ([`super::size::max_size`], task 080).
    pub max_size: u32,
}

/// The textures of one material for one shader.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialTextures {
    /// Material name.
    pub material: String,
    /// The shader (its platform is [`Shader::platform`]).
    pub shader: Shader,
    /// Filled slots -> file name (in [`Plan::files`] / [`Repack::files`]).
    pub slots: BTreeMap<Slot, String>,
}

/// What [`plan`] works out: the files and which material slot uses which.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// Every file to write, in material order.
    pub files: Vec<FileJob>,
    /// Per material of the model and shader: Unity first, then Resonite.
    pub materials: Vec<MaterialTextures>,
    /// Planning warnings (`warn-repack-*`).
    pub warnings: Vec<Warning>,
}

/// Works out the files for every material and target shader of `config`. `derived` is the derived data as stored
/// (automatic assignment); the user's texture overrides are applied here.
pub fn plan(derived: &DerivedData, config: &AvatarConfig) -> Plan {
    let mut out = Plan::default();
    let assignments = super::assign::assign(derived, &config.textures).assignments;
    let shader_for = |platform: Platform, material: &str| match platform {
        Platform::Unity => Shader::Poiyomi,
        Platform::Resonite => Shader::resonite(
            config
                .resonite
                .material_shaders
                .get(material)
                .copied()
                .unwrap_or(config.resonite.shader),
        ),
    };
    let double_sided = |m: &str| {
        derived
            .model
            .as_ref()
            .and_then(|d| d.materials.iter().find(|x| x.name == m))
            .is_some_and(|x| x.double_sided)
    };

    let mut by_key: BTreeMap<(Layout, BTreeMap<TextureRole, String>), String> = BTreeMap::new();
    let mut taken: HashSet<String> = HashSet::new();
    for platform in config.targets.platforms() {
        for a in &assignments {
            let shader = shader_for(platform, &a.material);
            let maps = &a.maps;
            let has = |r: &TextureRole| maps.contains_key(r);
            let metallic_source =
                has(&TextureRole::Metallic) || has(&TextureRole::MetallicSmoothness);
            let mut slots = BTreeMap::new();
            for slot in Slot::ALL {
                let roles = slot_roles(slot);
                let Some(role) = roles.iter().find(|r| has(r)) else {
                    continue;
                };
                let file = &maps[role];
                let warn = |code: &str, extra: Vec<(&str, String)>| {
                    let mut args = BTreeMap::from([
                        ("material".to_owned(), a.material.clone()),
                        ("shader".to_owned(), shader.id().to_owned()),
                        ("file".to_owned(), file_name_of(file)),
                    ]);
                    args.extend(extra.into_iter().map(|(k, v)| (k.to_owned(), v)));
                    Warning {
                        severity: Severity::Info,
                        code: code.to_owned(),
                        args,
                        subject: Some(Subject::Material {
                            name: a.material.clone(),
                        }),
                    }
                };
                if shader.property(slot).is_none() {
                    out.warnings.push(warn(
                        codes::NO_SLOT,
                        vec![("role", super::ingest::role_id(*role))],
                    ));
                    continue;
                }
                if slot == Slot::Height
                    && matches!(shader, Shader::PbsMetallic | Shader::PbsSpecular)
                    && double_sided(&a.material)
                {
                    out.warnings.push(warn(codes::HEIGHT_DUAL_SIDED, vec![]));
                    continue;
                }
                let layout = shader.layout(slot, metallic_source);
                let sources: BTreeMap<TextureRole, String> = layout
                    .inputs()
                    .iter()
                    .filter_map(|r| maps.get(r).map(|p| (*r, p.clone())))
                    .collect();
                let name = by_key
                    .entry((layout, sources.clone()))
                    .or_insert_with(|| {
                        let name = unique_name(&a.material, layout, &mut taken);
                        out.files.push(FileJob {
                            max_size: super::size::max_size(&config.textures.output, &name),
                            file_name: name.clone(),
                            layout,
                            sources,
                            material: a.material.clone(),
                        });
                        name
                    })
                    .clone();
                slots.insert(slot, name);
            }
            out.materials.push(MaterialTextures {
                material: a.material.clone(),
                shader,
                slots,
            });
        }
    }
    // once per material, whichever shader packs it
    let mut warned: BTreeSet<&str> = BTreeSet::new();
    for f in &out.files {
        let packs = matches!(
            f.layout,
            Layout::PoiyomiPacked | Layout::MetallicGloss | Layout::SpecularGloss
        );
        let smooth = [
            TextureRole::Smoothness,
            TextureRole::Roughness,
            TextureRole::MetallicSmoothness,
        ]
        .iter()
        .any(|r| f.sources.contains_key(r));
        if packs && !smooth && warned.insert(&f.material) {
            out.warnings.push(Warning {
                severity: Severity::Info,
                code: codes::SMOOTHNESS_DEFAULT.to_owned(),
                args: BTreeMap::from([("material".to_owned(), f.material.clone())]),
                subject: Some(Subject::Material {
                    name: f.material.clone(),
                }),
            });
        }
    }
    out
}

/// `<material>_<suffix>.png`, file-system safe, unique among the files of the plan.
fn unique_name(material: &str, layout: Layout, taken: &mut HashSet<String>) -> String {
    let base = fsutil::safe_file_name(material);
    let mut n = 1;
    loop {
        let stem = if n == 1 {
            format!("{base}_{}", layout.suffix())
        } else {
            format!("{base}_{}_{n}", layout.suffix())
        };
        let name = format!("{stem}.png");
        if taken.insert(name.to_lowercase()) {
            return name;
        }
        n += 1;
    }
}

fn file_name_of(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

// ---------------------------------------------------------------- writing

/// A written file.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputFile {
    /// File name in [`Repack::dir`].
    pub file_name: String,
    /// Absolute path.
    pub path: PathBuf,
    /// What it holds.
    pub layout: Layout,
    /// Size in pixels.
    pub width: u32,
    /// Size in pixels.
    pub height: u32,
    /// Channels written: 1 (gray), 3 (RGB) or 4 (RGBA).
    pub channels: u8,
    /// Bits per channel: 8 or 16.
    pub bit_depth: u8,
    /// Has an alpha channel with a value below its maximum (a base colour map: alpha is transparency).
    pub alpha_used: bool,
}

/// What [`run`] wrote.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Repack {
    /// The output folder.
    pub dir: PathBuf,
    /// Every file written, in the plan's order. A file whose sources could all not be read is left out, and so
    /// are the slots using it.
    pub files: Vec<OutputFile>,
    /// Per material and shader, as in [`Plan::materials`].
    pub materials: Vec<MaterialTextures>,
    /// Planning and writing warnings.
    pub warnings: Vec<Warning>,
}

impl Repack {
    /// A written file by name.
    pub fn file(&self, name: &str) -> Option<&OutputFile> {
        self.files.iter().find(|f| f.file_name == name)
    }

    /// The textures of a material for a platform's shader.
    pub fn material(&self, material: &str, platform: Platform) -> Option<&MaterialTextures> {
        self.materials
            .iter()
            .find(|m| m.material == material && m.shader.platform() == platform)
    }
}

/// Why [`run`] stopped.
#[derive(Debug, thiserror::Error)]
pub enum RepackError {
    /// Cancelled through the cancel flag.
    #[error("cancelled")]
    Cancelled,
    /// The output folder or a file could not be written.
    #[error("{}: {message}", path.display())]
    Write {
        /// The path.
        path: PathBuf,
        /// English technical text.
        message: String,
    },
}

/// Writes the files of `plan` into `dir` (a folder of the project cache, see [`cache_dir`]; emptied first, so
/// nothing from an earlier run is left). Files are made in parallel; `cancel` is checked before each file and
/// `progress` gets the fraction done (on the caller's thread). Call it off the UI thread.
pub fn run(
    plan: &Plan,
    dir: &Path,
    cancel: Option<&Arc<AtomicBool>>,
    progress: &mut dyn FnMut(f32),
) -> Result<Repack, RepackError> {
    let cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
    let write_err = |path: &Path, e: &dyn std::fmt::Display| RepackError::Write {
        path: path.to_path_buf(),
        message: e.to_string(),
    };
    std::fs::create_dir_all(dir).map_err(|e| write_err(dir, &e))?;
    fsutil::clear_dir(dir).map_err(|e| write_err(dir, &e))?;
    if cancelled() {
        return Err(RepackError::Cancelled);
    }

    let total = plan.files.len();
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let (tx, rx) = std::sync::mpsc::channel();
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(total.max(1));
    let mut results: Vec<Option<pixels::Rendered>> = (0..total).map(|_| None).collect();
    let mut error: Option<RepackError> = None;
    std::thread::scope(|s| {
        for _ in 0..threads {
            let tx = tx.clone();
            let (next, stop) = (&next, &stop);
            s.spawn(move || {
                loop {
                    if stop.load(Ordering::Relaxed) || cancelled() {
                        return;
                    }
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = plan.files.get(i) else {
                        return;
                    };
                    let r = std::panic::catch_unwind(|| pixels::render(job, dir))
                        .unwrap_or(Err(pixels::Failure::Panic));
                    if tx.send((i, r)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(tx);
        let mut done = 0;
        for (i, r) in rx {
            done += 1;
            progress(done as f32 / total as f32);
            match r {
                Ok(rendered) => results[i] = Some(rendered),
                Err(pixels::Failure::Write { path, message }) => {
                    stop.store(true, Ordering::Relaxed);
                    error.get_or_insert(RepackError::Write { path, message });
                }
                Err(pixels::Failure::Panic) => {
                    stop.store(true, Ordering::Relaxed);
                    error.get_or_insert(RepackError::Write {
                        path: dir.join(&plan.files[i].file_name),
                        message: "image processing failed".to_owned(),
                    });
                }
            }
        }
    });
    if let Some(e) = error {
        return Err(e);
    }
    if cancelled() {
        return Err(RepackError::Cancelled);
    }

    let mut out = Repack {
        dir: dir.to_path_buf(),
        warnings: plan.warnings.clone(),
        ..Repack::default()
    };
    let mut missing: HashSet<&str> = HashSet::new();
    for (job, r) in plan.files.iter().zip(results) {
        let r = r.expect("every job reported");
        out.warnings.extend(r.warnings);
        match r.file {
            Some(f) => out.files.push(f),
            None => {
                missing.insert(&job.file_name);
            }
        }
    }
    out.materials = plan
        .materials
        .iter()
        .map(|m| MaterialTextures {
            slots: m
                .slots
                .iter()
                .filter(|(_, f)| !missing.contains(f.as_str()))
                .map(|(s, f)| (*s, f.clone()))
                .collect(),
            ..m.clone()
        })
        .collect();
    Ok(out)
}

#[cfg(test)]
mod tests;
