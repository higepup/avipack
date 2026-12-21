//! VRChat Avatar Performance Rank estimate, PC (task 020) and mobile for Quest variants (task 032;
//! doc/generation/build.md, performance rank).
//!
//! Pure Rust on the derived data, the config and the texture repacking plan: what the Unity prefab of the base
//! avatar or a variant will hold (every mesh and copy in its hierarchy, disabled ones included, as the SDK counts
//! them), each stat ranked against VRChat's PC limits ([`Stat::limits`]), or the mobile ones for a Quest variant
//! ([`Stat::mobile_limits`]); the overall rank is the worst stat's.
//! Checked against the SDK's own numbers for the reference avatar (`tests/performance_reference.rs`).

use std::collections::{BTreeMap, BTreeSet};

use crate::config::{AvatarConfig, Platform, Variant};
use crate::derived::{DerivedData, Mesh, TextureImage, TextureRole};
use crate::textures::repack::{FileJob, Layout, Plan, Shader};
use crate::textures::size;
use crate::unity::meta::android_max_size;

/// One performance rank, best first (`Ord`: a worse rank is greater).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rank {
    Excellent,
    Good,
    Medium,
    Poor,
    /// Above every limit.
    VeryPoor,
}

impl Rank {
    /// Every rank, best first.
    pub const ALL: [Rank; 5] = [
        Rank::Excellent,
        Rank::Good,
        Rank::Medium,
        Rank::Poor,
        Rank::VeryPoor,
    ];

    /// Stable id (`excellent`, `very-poor`, ...), also the end of its Fluent key `rank-<id>`.
    pub fn id(self) -> &'static str {
        match self {
            Rank::Excellent => "excellent",
            Rank::Good => "good",
            Rank::Medium => "medium",
            Rank::Poor => "poor",
            Rank::VeryPoor => "very-poor",
        }
    }
}

/// A stat of VRChat's ranking the app's output can have. The others (lights, particles, cloth, contacts,
/// constraints, audio, raycasts, ...) are always 0 in what the app writes, which is Excellent; bounds are not
/// estimated (they never block an avatar, doc/generation.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stat {
    Triangles,
    /// Bytes (limits in MiB, as the SDK's "MB").
    TextureMemory,
    SkinnedMeshes,
    BasicMeshes,
    MaterialSlots,
    PhysBoneComponents,
    PhysBoneTransforms,
    PhysBoneColliders,
    PhysBoneCollisionChecks,
    Animators,
    Bones,
}

const MIB: u64 = 1024 * 1024;

impl Stat {
    /// Every stat, in the order of VRChat's table.
    pub const ALL: [Stat; 11] = [
        Stat::Triangles,
        Stat::TextureMemory,
        Stat::SkinnedMeshes,
        Stat::BasicMeshes,
        Stat::MaterialSlots,
        Stat::PhysBoneComponents,
        Stat::PhysBoneTransforms,
        Stat::PhysBoneColliders,
        Stat::PhysBoneCollisionChecks,
        Stat::Animators,
        Stat::Bones,
    ];

    /// Stable id, also the end of its Fluent key `stat-<id>`.
    pub fn id(self) -> &'static str {
        match self {
            Stat::Triangles => "triangles",
            Stat::TextureMemory => "texture-memory",
            Stat::SkinnedMeshes => "skinned-meshes",
            Stat::BasicMeshes => "basic-meshes",
            Stat::MaterialSlots => "material-slots",
            Stat::PhysBoneComponents => "physbone-components",
            Stat::PhysBoneTransforms => "physbone-transforms",
            Stat::PhysBoneColliders => "physbone-colliders",
            Stat::PhysBoneCollisionChecks => "physbone-collision-checks",
            Stat::Animators => "animators",
            Stat::Bones => "bones",
        }
    }

    /// The highest value of Excellent, Good, Medium and Poor on PC; above Poor is Very Poor. From VRChat's
    /// "Performance Ranks" page (creators.vrchat.com/avatars/avatar-performance-ranking-system, updated
    /// 2026-10-21, read 2026-11-29; doc/generation.md).
    pub fn limits(self) -> [u64; 4] {
        match self {
            Stat::Triangles => [32_000, 70_000, 70_000, 70_000],
            Stat::TextureMemory => [40 * MIB, 75 * MIB, 110 * MIB, 150 * MIB],
            Stat::SkinnedMeshes => [1, 2, 8, 16],
            Stat::BasicMeshes => [4, 8, 16, 24],
            Stat::MaterialSlots => [4, 8, 16, 32],
            Stat::PhysBoneComponents => [4, 8, 16, 32],
            Stat::PhysBoneTransforms => [16, 64, 128, 256],
            Stat::PhysBoneColliders => [4, 8, 16, 32],
            Stat::PhysBoneCollisionChecks => [32, 128, 256, 512],
            Stat::Animators => [1, 4, 16, 32],
            Stat::Bones => [75, 150, 256, 400],
        }
    }

    /// The highest value of Excellent, Good, Medium and Poor on mobile (Android, Quest; the page's "Mobile
    /// Limits", same page and date as [`Stat::limits`]). Above Poor the avatar is Very Poor; for the PhysBone stats
    /// that is also VRChat's hard limit: above it every PhysBone of the avatar is removed on mobile.
    pub fn mobile_limits(self) -> [u64; 4] {
        match self {
            Stat::Triangles => [7_500, 10_000, 15_000, 20_000],
            Stat::TextureMemory => [10 * MIB, 18 * MIB, 25 * MIB, 40 * MIB],
            Stat::SkinnedMeshes => [1, 1, 2, 2],
            Stat::BasicMeshes => [1, 1, 2, 2],
            Stat::MaterialSlots => [1, 1, 2, 4],
            Stat::PhysBoneComponents => [0, 4, 6, 8],
            Stat::PhysBoneTransforms => [0, 16, 32, 64],
            Stat::PhysBoneColliders => [0, 4, 8, 16],
            Stat::PhysBoneCollisionChecks => [0, 16, 32, 64],
            Stat::Animators => [1, 1, 1, 2],
            Stat::Bones => [75, 90, 150, 150],
        }
    }

    /// Whether going above Poor removes something on mobile instead of only ranking the avatar Very Poor:
    /// the PhysBone stats (all PhysBones are removed).
    pub fn mobile_hard_limit(self) -> bool {
        matches!(
            self,
            Stat::PhysBoneComponents
                | Stat::PhysBoneTransforms
                | Stat::PhysBoneColliders
                | Stat::PhysBoneCollisionChecks
        )
    }

    /// The rank of a value on PC: the best rank whose limit it does not go above.
    pub fn rank(self, value: u64) -> Rank {
        rank_in(self.limits(), value)
    }

    /// The rank of a value on mobile.
    pub fn mobile_rank(self, value: u64) -> Rank {
        rank_in(self.mobile_limits(), value)
    }
}

fn rank_in(limits: [u64; 4], value: u64) -> Rank {
    limits
        .iter()
        .position(|l| value <= *l)
        .map_or(Rank::VeryPoor, |i| Rank::ALL[i])
}

/// One stat of an estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatValue {
    pub stat: Stat,
    /// The value (bytes for texture memory).
    pub value: u64,
    pub rank: Rank,
    /// Worked out from what is known before Unity imports the files (a rule of thumb that matched the SDK on
    /// the reference avatar, or a decimation not exported yet), not counted from the final data.
    pub estimate: bool,
}

/// The estimate for the base avatar or one variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Estimate {
    /// Every stat of [`Stat::ALL`], in that order.
    pub stats: Vec<StatValue>,
    /// The overall rank: the worst stat's.
    pub rank: Rank,
    /// Ranked against the mobile limits (a Quest variant).
    pub mobile: bool,
}

impl Estimate {
    /// The stats that set the overall rank (none when it is Excellent).
    pub fn limiting(&self) -> impl Iterator<Item = &StatValue> {
        self.stats
            .iter()
            .filter(|s| s.rank == self.rank && self.rank != Rank::Excellent)
    }

    /// One stat.
    pub fn get(&self, stat: Stat) -> &StatValue {
        self.stats
            .iter()
            .find(|s| s.stat == stat)
            .expect("every stat is listed")
    }
}

/// Texture memory of the default textures Poiyomi Toon puts on every material (its shader's non-modifiable
/// textures: text glyphs, LUTs, ramps, distortion maps), counted once per avatar: measured with the SDK on the
/// reference avatar (Poiyomi Toon 10.0.31, Unity 2022.3.22, `tests/fixtures/unity2022-reference/performance.json`),
/// minus the avatar's own textures.
pub const POIYOMI_DEFAULT_TEXTURE_BYTES: u64 = 5_046_864;

/// A mesh object in the Unity output: a mesh of the model or a copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputMesh {
    /// Object name (the copy's name for a copy).
    pub name: String,
    /// Triangles after decimation.
    pub triangles: u32,
    /// Whether the triangle count is the export's (else estimated from the ratio).
    pub triangles_exported: bool,
    /// Materials per slot (empty slots left out: the FBX has none).
    pub materials: Vec<String>,
    /// SkinnedMeshRenderer (else MeshRenderer).
    pub skinned: bool,
}

/// Triangles kept by a decimation ratio, as the export aims for.
pub fn kept_triangles(triangles: u32, ratio: f32) -> u32 {
    (triangles as f32 * ratio).round() as u32
}

/// Every mesh object the Unity prefab of the base avatar (`variant` none) or a variant holds, shown or not: the
/// model's meshes not excluded, every copy of them, minus what the variant (and left-out toggles) remove.
pub fn unity_meshes(
    derived: &DerivedData,
    config: &AvatarConfig,
    variant: Option<&Variant>,
) -> Vec<OutputMesh> {
    let Some(model) = &derived.model else {
        return vec![];
    };
    let removed = config.removed_for(Platform::Unity, variant);
    let excluded = |m: &str| config.excluded_meshes.iter().any(|e| e == m);
    let skinned = |m: &Mesh| model.armature.is_some() || !m.shape_keys.is_empty();
    let materials = |m: &Mesh| m.material_slots.iter().flatten().cloned().collect();
    let exported = |name: &str, source: Option<&str>, ratio: f32| {
        derived
            .decimation
            .iter()
            .find(|d| {
                d.mesh == name && d.source.as_deref() == source && (d.ratio - ratio).abs() < 1e-6
            })
            .map(|d| d.triangles_after)
    };
    let mut out = Vec::new();
    for m in &model.meshes {
        if excluded(&m.name) || removed.contains(&m.name) {
            continue;
        }
        let ratio = config.decimation.get(&m.name).map_or(1.0, |d| d.ratio);
        let found = if ratio < 1.0 {
            exported(&m.name, None, ratio)
        } else {
            Some(m.triangles)
        };
        out.push(OutputMesh {
            name: m.name.clone(),
            triangles: found.unwrap_or_else(|| kept_triangles(m.triangles, ratio)),
            triangles_exported: found.is_some(),
            materials: materials(m),
            skinned: skinned(m),
        });
    }
    for k in &config.clones {
        let Some(src) = model.meshes.iter().find(|m| m.name == k.source) else {
            continue;
        };
        if excluded(&k.source) || removed.contains(&k.name) {
            continue;
        }
        let ratio = k.decimation.as_ref().map_or(1.0, |d| d.ratio);
        let found = if ratio < 1.0 {
            exported(&k.name, Some(&k.source), ratio)
        } else {
            Some(src.triangles)
        };
        out.push(OutputMesh {
            name: k.name.clone(),
            triangles: found.unwrap_or_else(|| kept_triangles(src.triangles, ratio)),
            triangles_exported: found.is_some(),
            materials: materials(src),
            skinned: skinned(src),
        });
    }
    out
}

/// The estimate for the Unity (VRChat PC) output of the base avatar (`variant` none) or a variant. `plan` is
/// the texture repacking plan of the config (`textures::repack::plan`). A Quest variant is ranked against the
/// mobile limits, with the texture memory of its Quest materials as Android imports them.
pub fn estimate(
    derived: &DerivedData,
    config: &AvatarConfig,
    plan: &Plan,
    variant: Option<&Variant>,
) -> Estimate {
    let meshes = unity_meshes(derived, config, variant);
    let baked = config.baked(Platform::Unity, variant);
    let mobile = variant.is_some_and(|v| v.quest);
    let mut values: BTreeMap<Stat, (u64, bool)> = BTreeMap::new();
    let mut set = |s: Stat, v: u64, estimate: bool| {
        values.insert(s, (v, estimate));
    };

    set(
        Stat::Triangles,
        meshes.iter().map(|m| u64::from(m.triangles)).sum(),
        meshes.iter().any(|m| !m.triangles_exported),
    );
    let skinned = meshes.iter().filter(|m| m.skinned).count() as u64;
    set(Stat::SkinnedMeshes, skinned, false);
    set(Stat::BasicMeshes, meshes.len() as u64 - skinned, false);
    set(
        Stat::MaterialSlots,
        meshes.iter().map(|m| m.materials.len() as u64).sum(),
        false,
    );

    // Materials on the renderers: a slot a left-out toggle swaps at start keeps that material.
    let mut materials: BTreeSet<&str> = BTreeSet::new();
    for m in &meshes {
        let source = config
            .clones
            .iter()
            .find(|k| k.name == m.name)
            .map_or(m.name.as_str(), |k| k.source.as_str());
        for (i, mat) in m.materials.iter().enumerate() {
            let swapped = baked
                .materials
                .get(&(m.name.clone(), i as u32))
                .or_else(|| baked.materials.get(&(source.to_owned(), i as u32)));
            materials.insert(swapped.map_or(mat.as_str(), String::as_str));
        }
    }
    set(
        Stat::TextureMemory,
        if mobile {
            quest_texture_memory(derived, config, plan, &materials)
        } else {
            texture_memory(derived, config, plan, &materials)
        },
        true,
    );

    // PhysBones: one component per chain on a bone of the armature.
    let bones = derived
        .model
        .as_ref()
        .and_then(|m| m.armature.as_ref())
        .map(|a| a.bones.as_slice())
        .unwrap_or_default();
    let has_bone = |b: &str| bones.iter().any(|x| x.name == b);
    let mut components = 0;
    let mut transforms = 0;
    let mut checks = 0;
    for chain in config.built_chains(derived) {
        if !has_bone(&chain.root_bone) {
            continue;
        }
        components += 1;
        let ignored: BTreeSet<&str> = chain.ignored_bones.iter().map(String::as_str).collect();
        let mut count = 0u64;
        let mut stack = vec![chain.root_bone.as_str()];
        while let Some(b) = stack.pop() {
            count += 1;
            stack.extend(
                bones
                    .iter()
                    .filter(|x| x.parent.as_deref() == Some(b))
                    .map(|c| c.name.as_str())
                    .filter(|c| !ignored.contains(c)),
            );
        }
        transforms += count;
        let colliders = chain
            .colliders
            .iter()
            .filter(|c| config.physbones.colliders.iter().any(|x| &&x.name == c))
            .count() as u64;
        // the root transform does not move, so it collides with nothing
        checks += count.saturating_sub(1) * colliders;
    }
    let colliders = config
        .physbones
        .colliders
        .iter()
        .filter(|c| has_bone(&c.bone))
        .count() as u64;
    set(Stat::PhysBoneComponents, components, false);
    set(Stat::PhysBoneTransforms, transforms, true);
    set(Stat::PhysBoneColliders, colliders, false);
    set(Stat::PhysBoneCollisionChecks, checks, true);

    // The root Animator of the model; VRCFury adds none (it builds the FX controller of the descriptor).
    set(Stat::Animators, 1, false);
    // Unity's skinned renderers list every bone of the armature (the export writes every bone).
    set(
        Stat::Bones,
        if skinned > 0 { bones.len() as u64 } else { 0 },
        true,
    );

    let stats: Vec<StatValue> = Stat::ALL
        .iter()
        .map(|s| {
            let (value, estimate) = values[s];
            StatValue {
                stat: *s,
                value,
                rank: if mobile {
                    s.mobile_rank(value)
                } else {
                    s.rank(value)
                },
                estimate,
            }
        })
        .collect();
    let rank = stats
        .iter()
        .map(|s| s.rank)
        .max()
        .unwrap_or(Rank::Excellent);
    Estimate {
        stats,
        rank,
        mobile,
    }
}

/// Texture memory of the Poiyomi materials `materials` (each written file once), plus Poiyomi's own default
/// textures when there is any material.
fn texture_memory(
    derived: &DerivedData,
    config: &AvatarConfig,
    plan: &Plan,
    materials: &BTreeSet<&str>,
) -> u64 {
    if materials.is_empty() {
        return 0;
    }
    let files: BTreeSet<&str> = plan
        .materials
        .iter()
        .filter(|m| m.shader == Shader::Poiyomi && materials.contains(m.material.as_str()))
        .flat_map(|m| m.slots.values().map(String::as_str))
        .collect();
    let images = images_by_path(derived);
    POIYOMI_DEFAULT_TEXTURE_BYTES
        + plan
            .files
            .iter()
            .filter(|f| files.contains(f.file_name.as_str()))
            .map(|f| {
                let output = &config.textures.output;
                file_memory(
                    f,
                    &images,
                    size::max_size(output, &f.file_name),
                    size::unity_format(
                        size::quality(output, &f.file_name),
                        output.crunch,
                        size::TextureUse::of(f.layout, alpha_used(f, &images)),
                    )
                    .gpu,
                )
            })
            .sum::<u64>()
}

/// Texture memory of the Quest materials of `materials` (`unity::quest`: the Poiyomi files of the slots Toon
/// Standard takes over, each once), as Android imports them: the Android max size (`questMaxSize`), ASTC 6x6
/// (16 bytes per 6 x 6 block, with or without alpha), full mip chain. The shader's shadow ramp (256 x 32, a few
/// KB) is not counted.
fn quest_texture_memory(
    derived: &DerivedData,
    config: &AvatarConfig,
    plan: &Plan,
    materials: &BTreeSet<&str>,
) -> u64 {
    let files: BTreeSet<&str> = plan
        .materials
        .iter()
        .filter(|m| m.shader == Shader::Poiyomi && materials.contains(m.material.as_str()))
        .flat_map(|m| {
            m.slots
                .iter()
                .filter(|(s, _)| crate::unity::quest::carries_over(**s))
                .map(|(_, f)| f.as_str())
        })
        .collect();
    let images = images_by_path(derived);
    plan.files
        .iter()
        .filter(|f| files.contains(f.file_name.as_str()))
        .map(|f| {
            let max = size::max_size(&config.textures.output, &f.file_name);
            let (w, h) = file_size(f, &images);
            let (w, h) = size::fit(w, h, max);
            let max = android_max_size(&config.textures.output, max);
            astc_bytes(w, h, max, 6)
        })
        .sum()
}

/// The largest source's size of a file as read (a single-colour one too).
pub(crate) fn source_size(file: &FileJob, images: &BTreeMap<&str, &TextureImage>) -> (u32, u32) {
    let sources = file
        .sources
        .values()
        .filter_map(|p| images.get(p.as_str()).copied());
    sources.fold((0, 0), |(w, h), i| (w.max(i.width), h.max(i.height)))
}

/// What a file's size is scaled from: its largest source's, or [`crate::textures::size::FLAT_SIZE`] when every
/// source is a single colour.
pub(crate) fn file_size(file: &FileJob, images: &BTreeMap<&str, &TextureImage>) -> (u32, u32) {
    let sources: Vec<&TextureImage> = file
        .sources
        .values()
        .filter_map(|p| images.get(p.as_str()).copied())
        .collect();
    let (w, h) = (
        sources.iter().map(|i| i.width).max().unwrap_or(0),
        sources.iter().map(|i| i.height).max().unwrap_or(0),
    );
    // only single colours: written small (`size::FLAT_SIZE`)
    if !sources.is_empty() && sources.iter().all(|i| !i.has_content) {
        let flat = crate::textures::size::FLAT_SIZE;
        return (w.min(flat), h.min(flat));
    }
    (w, h)
}

/// Bytes of an ASTC texture (`block` x `block` pixels per 16 bytes) with every mip level, after Unity's
/// power-of-two and max-size scaling.
pub fn astc_bytes(width: u32, height: u32, max_size: u32, block: u32) -> u64 {
    if width == 0 || height == 0 {
        return 0;
    }
    let (mut w, mut h) = scaled(width, height, max_size);
    let mut total = 0;
    loop {
        total += u64::from(w.div_ceil(block)) * u64::from(h.div_ceil(block)) * 16;
        if w == 1 && h == 1 {
            return total;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
}

/// Unity's import size: each side to the nearest power of two, then halved until it fits the max size.
fn scaled(width: u32, height: u32, max_size: u32) -> (u32, u32) {
    let (mut w, mut h) = (nearest_power_of_two(width), nearest_power_of_two(height));
    while w.max(h) > max_size {
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    (w, h)
}

pub(crate) fn images_by_path(derived: &DerivedData) -> BTreeMap<&str, &TextureImage> {
    let mut out = BTreeMap::new();
    for s in &derived.texture_sets {
        for m in &s.maps {
            out.insert(m.image.path.as_str(), &m.image);
        }
    }
    for f in &derived.texture_files {
        out.insert(f.image.path.as_str(), &f.image);
    }
    out
}

/// GPU memory of one written file as Unity imports it (doc/generation/build.md, performance rank): the size it is
/// written at (the largest source's, scaled down to the max size, `textures::size::fit`), each side to the nearest
/// power of two (`nPOTScale: ToNearest`), scaled down to the max size, full mip chain, at the bits a pixel of its
/// Unity format (`textures::size::unity_format`, task 129): 4 x 4 blocks of 8 bytes (DXT1, BC4) or 16 bytes (DXT5,
/// BC5, BC7), or RGBA 32 bit, 4 bytes a pixel. Crunched counts as its uncrunched format.
pub(crate) fn file_memory(
    file: &FileJob,
    images: &BTreeMap<&str, &TextureImage>,
    max_size: u32,
    gpu: size::Gpu,
) -> u64 {
    let (w, h) = file_size(file, images);
    if w == 0 || h == 0 {
        return 0;
    }
    let (w, h) = size::fit(w, h, max_size);
    match gpu.bits_per_pixel() {
        32 => uncompressed_bytes(w, h, max_size, 4),
        bpp => compressed_bytes(w, h, max_size, bpp * 2),
    }
}

/// Whether a written file's alpha channel is used, as the estimate decides it from the source images (the writers
/// see the written pixels): a base colour with an opacity map or a base colour whose alpha is used; the metallic /
/// specular maps (smoothness in A). Poiyomi's packed map has A at 1 everywhere, which Unity drops.
pub(crate) fn alpha_used(file: &FileJob, images: &BTreeMap<&str, &TextureImage>) -> bool {
    match file.layout {
        Layout::BaseColor | Layout::BaseColorSpecular => {
            file.sources.contains_key(&TextureRole::Opacity)
                || file
                    .sources
                    .get(&TextureRole::BaseColor)
                    .and_then(|p| images.get(p.as_str()))
                    .is_some_and(|i| i.alpha_used)
        }
        Layout::MetallicGloss | Layout::SpecularGloss => true,
        Layout::Normal
        | Layout::PoiyomiPacked
        | Layout::Emission
        | Layout::Occlusion
        | Layout::OutlineMask
        | Layout::ShadowRampMask => false,
    }
}

/// Bytes of an uncompressed texture (`pixel_bytes` a pixel) with every mip level, after Unity's power-of-two and
/// max-size scaling.
pub fn uncompressed_bytes(width: u32, height: u32, max_size: u32, pixel_bytes: u64) -> u64 {
    let (mut w, mut h) = scaled(width, height, max_size);
    let mut total = 0;
    loop {
        total += u64::from(w) * u64::from(h) * pixel_bytes;
        if w == 1 && h == 1 {
            return total;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
}

/// Unity's `ToNearest` power of two.
fn nearest_power_of_two(v: u32) -> u32 {
    let up = v.max(1).next_power_of_two();
    let down = up >> 1;
    if down > 0 && v - down < up - v {
        down
    } else {
        up
    }
}

/// Bytes of a block-compressed texture with every mip level, after Unity's power-of-two and max-size scaling.
pub fn compressed_bytes(width: u32, height: u32, max_size: u32, block_bytes: u64) -> u64 {
    let (mut w, mut h) = scaled(width, height, max_size);
    let mut total = 0;
    loop {
        total += u64::from(w.div_ceil(4)) * u64::from(h.div_ceil(4)) * block_bytes;
        if w == 1 && h == 1 {
            return total;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
}

#[cfg(test)]
mod tests;
