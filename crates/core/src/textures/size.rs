//! The size and format of each written texture (doc/config/textures.md, textures; doc/generation/textures.md, texture repacking;
//! task 080).
//!
//! A texture here is an output file of the repacking ([`super::repack::Plan::files`]), named by its file name. Its
//! max size and format are its own entry in [`TextureOutput`] when it has one, else the value for all. The max size
//! is what the file is scaled down to when it is written ([`fit`], every target), what Unity imports it at (`.meta`)
//! and what the performance estimate counts. The compression is a quality intent ([`TextureQuality`], task 129)
//! that each platform turns into its own format by what the texture holds ([`TextureUse`]): [`unity_format`] and
//! [`resonite_format`], the one place both writers, the estimate and the Textures page get it from.
//! [`used`] lists the textures with what they become, for the Textures page.

use std::collections::BTreeMap;

use super::repack::{Layout, Plan};
use crate::config::{AvatarConfig, Platform, TextureOutput, TextureQuality};
use crate::derived::DerivedData;

/// The max sizes Unity offers (powers of two); every max size is one of them.
pub const SIZES: [u32; 10] = [32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384];

/// Smallest and largest max size.
const MIN_SIZE: u32 = SIZES[0];
const MAX_SIZE: u32 = SIZES[SIZES.len() - 1];

/// The size a texture made only of single-colour maps is written at, whatever its max size: a 4 x 4 image of that
/// colour carries it (the shader reads the colour), at almost no memory (a 4 x 4 block is what GPU compression
/// works on).
pub const FLAT_SIZE: u32 = 4;

/// A max size from the config as used: clamped to 32-16384 and rounded down to a power of two (Unity offers only
/// those).
pub fn round(size: u32) -> u32 {
    let size = size.clamp(MIN_SIZE, MAX_SIZE);
    1 << (31 - size.leading_zeros())
}

/// Max size of the texture `file_name`: its own value if it has one, else the value for all (2048 by default),
/// through [`round`].
pub fn max_size(output: &TextureOutput, file_name: &str) -> u32 {
    round(
        output
            .max_size_per_texture
            .get(file_name)
            .copied()
            .unwrap_or(output.max_size),
    )
}

/// Compression intent of the texture `file_name`: its own if it has one, else the value for all.
pub fn quality(output: &TextureOutput, file_name: &str) -> TextureQuality {
    output
        .compression_per_texture
        .get(file_name)
        .copied()
        .unwrap_or(output.compression)
}

/// What a texture holds, as far as its compression goes (task 129; the role column of doc/config/textures.md, textures).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureUse {
    /// A colour map (base colour, PBS Specular's albedo and specular map); `alpha`: its alpha channel is used.
    Color { alpha: bool },
    /// A normal map.
    Normal,
    /// One channel of data (occlusion, outline mask, shadow ramp mask).
    Mask,
    /// Several masks in one file (Poiyomi's packed map, metallic / smoothness), linear.
    Packed { alpha: bool },
    /// Emission colour.
    Emission,
}

impl TextureUse {
    /// The use of a written file of `layout`; `alpha_used`: its alpha channel holds something (the written pixels,
    /// or for the estimate the rule of [`crate::performance`]).
    pub fn of(layout: Layout, alpha_used: bool) -> Self {
        match layout {
            Layout::BaseColor | Layout::BaseColorSpecular | Layout::SpecularGloss => {
                Self::Color { alpha: alpha_used }
            }
            Layout::Normal => Self::Normal,
            Layout::PoiyomiPacked | Layout::MetallicGloss => Self::Packed { alpha: alpha_used },
            Layout::Emission => Self::Emission,
            Layout::Occlusion | Layout::OutlineMask | Layout::ShadowRampMask => Self::Mask,
        }
    }

    /// The use of a file imported for a map `role` (`Layout::role` of a written file).
    pub fn of_role(role: crate::derived::TextureRole, alpha_used: bool) -> Self {
        use crate::derived::TextureRole as R;
        match role {
            R::BaseColor => Self::Color { alpha: alpha_used },
            R::Emission => Self::Emission,
            R::Normal | R::NormalDirectX => Self::Normal,
            R::MetallicSmoothness => Self::Packed { alpha: alpha_used },
            R::Opacity
            | R::Metallic
            | R::Roughness
            | R::Smoothness
            | R::Occlusion
            | R::Height
            | R::OutlineMask
            | R::ShadowRampMask
            | R::Mask => Self::Mask,
        }
    }

    fn alpha(self) -> bool {
        match self {
            Self::Color { alpha } | Self::Packed { alpha } => alpha,
            Self::Normal | Self::Mask | Self::Emission => false,
        }
    }
}

/// A GPU format, by its block layout (Unity's and Resonite's names in [`Gpu::unity_name`], [`Gpu::resonite_name`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gpu {
    /// DXT1 / BC1: RGB, 4 bits a pixel.
    Bc1,
    /// DXT5 / BC3: RGBA, 8 bits a pixel.
    Bc3,
    /// DXT5nm / BC3nm: a normal map in BC3's green and alpha, 8 bits a pixel.
    Bc3nm,
    /// BC4: one channel, 4 bits a pixel.
    Bc4,
    /// BC5: two channels (a normal map), 8 bits a pixel.
    Bc5,
    /// BC7: RGBA at high quality, 8 bits a pixel.
    Bc7,
    /// RGBA 32 bit, not compressed.
    Rgba32,
}

impl Gpu {
    /// Bits a pixel on the GPU (a crunched texture takes as much as its uncrunched format).
    pub fn bits_per_pixel(self) -> u64 {
        match self {
            Gpu::Bc1 | Gpu::Bc4 => 4,
            Gpu::Bc3 | Gpu::Bc3nm | Gpu::Bc5 | Gpu::Bc7 => 8,
            Gpu::Rgba32 => 32,
        }
    }

    /// Unity's name (the inspector's).
    pub fn unity_name(self) -> &'static str {
        match self {
            Gpu::Bc1 => "DXT1",
            Gpu::Bc3 => "DXT5",
            Gpu::Bc3nm => "DXT5nm",
            Gpu::Bc4 => "BC4",
            Gpu::Bc5 => "BC5",
            Gpu::Bc7 => "BC7",
            Gpu::Rgba32 => "RGBA32",
        }
    }

    /// Resonite's name (`TextureCompression` without its download form).
    pub fn resonite_name(self) -> &'static str {
        match self {
            Gpu::Bc1 => "BC1",
            Gpu::Bc3 => "BC3",
            Gpu::Bc3nm => "BC3nm",
            Gpu::Bc4 => "BC4",
            Gpu::Bc5 => "BC5",
            Gpu::Bc7 => "BC7",
            Gpu::Rgba32 => "RGBA32",
        }
    }

    /// Both names when they differ (`DXT1 / BC1`), else the one: what the UI shows when both platforms agree.
    pub fn name(self) -> String {
        let (u, r) = (self.unity_name(), self.resonite_name());
        if u == r {
            u.to_owned()
        } else {
            format!("{u} / {r}")
        }
    }
}

/// How Unity imports a texture (its `.meta`; doc/app_control.md, import settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnityFormat {
    /// The format on PC: what is shown and what the memory estimate counts. With [`UnityFormat::forced`] off it
    /// is the format Unity picks itself (an old project's intent).
    pub gpu: Gpu,
    /// Crunched (`DXT1Crunched` / `DXT5Crunched`).
    pub crunched: bool,
    /// Written as a `Standalone` platform override; off: Unity's automatic format, as before task 129.
    pub forced: bool,
    /// `textureCompression` of the default platform entry.
    pub compression: u8,
}

impl UnityFormat {
    /// Unity's `TextureImporterFormat` number (UnityCsReference `TextureImporterEnums.cs`).
    pub fn code(self) -> i32 {
        match (self.gpu, self.crunched) {
            (Gpu::Bc1, true) => 28,
            (Gpu::Bc3 | Gpu::Bc3nm, true) => 29,
            (Gpu::Bc1, false) => 10,
            (Gpu::Bc3 | Gpu::Bc3nm, false) => 12,
            (Gpu::Bc4, _) => 26,
            (Gpu::Bc5, _) => 27,
            (Gpu::Bc7, _) => 25,
            (Gpu::Rgba32, _) => 4,
        }
    }
}

/// How Resonite gets a texture (`StaticTexture2D`; doc/resonite_package.md, assets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResoniteFormat {
    /// The format on the GPU; `None`: Resonite's automatic choice (an old project's intent).
    pub gpu: Option<Gpu>,
    /// Crunched for the download (`CrunchCompressed`, the `*_Crunched` formats).
    pub crunched: bool,
    /// `Uncompressed`.
    pub uncompressed: bool,
}

impl ResoniteFormat {
    /// `PreferredFormat` (a `TextureCompression` name), `None` for Resonite's automatic choice.
    pub fn preferred(self) -> Option<&'static str> {
        if self.uncompressed {
            return None;
        }
        Some(match (self.gpu?, self.crunched) {
            (Gpu::Bc1, true) => "BC1_Crunched",
            (Gpu::Bc3, true) => "BC3_Crunched",
            (Gpu::Bc3nm, true) => "BC3nm_Crunched",
            (Gpu::Bc1, false) => "BC1_LZMA",
            (Gpu::Bc3, false) => "BC3_LZMA",
            (Gpu::Bc3nm, false) => "BC3nm_LZMA",
            (Gpu::Bc4, _) => "BC4_LZMA",
            (Gpu::Bc7, _) => "BC7_LZMA",
            // never picked for Resonite (no BC5; uncompressed is the flag)
            (Gpu::Bc5, _) => "BC3nm_LZMA",
            (Gpu::Rgba32, _) => "RawRGBA",
        })
    }
}

/// Whether `quality` crunches: Small always, Auto and Balanced with the crunch option, the rest never (BC7, BC5,
/// BC4 and RGBA can't be crunched; an old project's intents keep what they did).
fn crunches(quality: TextureQuality, crunch: bool) -> bool {
    match quality {
        TextureQuality::Small => true,
        TextureQuality::Auto | TextureQuality::Balanced => crunch,
        _ => false,
    }
}

/// The block format of the DXT column: DXT1 / BC1, DXT5 / BC3 when the alpha is used, DXT5nm for normal maps.
fn block(use_: TextureUse) -> Gpu {
    match use_ {
        TextureUse::Normal => Gpu::Bc3nm,
        u if u.alpha() => Gpu::Bc3,
        _ => Gpu::Bc1,
    }
}

/// The Unity format of a texture of `use_` at `quality` (doc/config/textures.md, textures: the role table).
pub fn unity_format(quality: TextureQuality, crunch: bool, use_: TextureUse) -> UnityFormat {
    let compression = quality.unity_compression();
    let crunched = crunches(quality, crunch);
    let (gpu, forced) = match quality {
        TextureQuality::Auto | TextureQuality::Small | TextureQuality::Balanced => (
            match use_ {
                TextureUse::Mask => Gpu::Bc4,
                u => block(u),
            },
            true,
        ),
        TextureQuality::HighQuality => (
            match use_ {
                TextureUse::Normal => Gpu::Bc5,
                TextureUse::Mask => Gpu::Bc4,
                _ => Gpu::Bc7,
            },
            true,
        ),
        // Unity's own uncompressed format, no override (as before task 129)
        TextureQuality::Uncompressed => (Gpu::Rgba32, false),
        TextureQuality::CompressedAsBefore => (block(use_), false),
        TextureQuality::HighQualityAsBefore => (
            if use_ == TextureUse::Normal {
                Gpu::Bc5
            } else {
                Gpu::Bc7
            },
            false,
        ),
    };
    UnityFormat {
        gpu,
        crunched: crunched && matches!(gpu, Gpu::Bc1 | Gpu::Bc3 | Gpu::Bc3nm),
        forced,
        compression,
    }
}

/// The Resonite format of a texture of `use_` at `quality` (doc/config/textures.md, textures: the role table). Single
/// channel masks are BC1 (most Resonite shaders can't read a red-only texture), normal maps BC3nm (no BC5).
pub fn resonite_format(quality: TextureQuality, crunch: bool, use_: TextureUse) -> ResoniteFormat {
    let crunched = crunches(quality, crunch);
    let gpu = match quality {
        TextureQuality::Auto | TextureQuality::Small | TextureQuality::Balanced => {
            Some(block(use_))
        }
        TextureQuality::HighQuality => Some(match use_ {
            TextureUse::Normal => Gpu::Bc3nm,
            _ => Gpu::Bc7,
        }),
        TextureQuality::Uncompressed => Some(Gpu::Rgba32),
        TextureQuality::CompressedAsBefore | TextureQuality::HighQualityAsBefore => None,
    };
    match quality {
        // as before task 129: the flag, crunch still set
        TextureQuality::Uncompressed => ResoniteFormat {
            gpu,
            crunched: true,
            uncompressed: true,
        },
        TextureQuality::CompressedAsBefore | TextureQuality::HighQualityAsBefore => {
            ResoniteFormat {
                gpu,
                crunched: true,
                uncompressed: false,
            }
        }
        _ => ResoniteFormat {
            gpu,
            crunched: crunched && matches!(gpu, Some(Gpu::Bc1 | Gpu::Bc3 | Gpu::Bc3nm)),
            uncompressed: false,
        },
    }
}

/// The size a `width` x `height` texture is written at with `max_size`: its longer side at most `max_size`, the
/// aspect kept (the shorter side rounded, at least 1), never enlarged.
pub fn fit(width: u32, height: u32, max_size: u32) -> (u32, u32) {
    let longer = width.max(height);
    if width == 0 || height == 0 || longer <= max_size {
        return (width, height);
    }
    let scale = f64::from(max_size) / f64::from(longer);
    let side = |v: u32| ((f64::from(v) * scale).round() as u32).clamp(1, max_size);
    (side(width), side(height))
}

/// A texture the avatar uses, with what it becomes.
#[derive(Debug, Clone, PartialEq)]
pub struct UsedTexture {
    /// Output file name (the key of the per-texture settings).
    pub file_name: String,
    /// What it holds.
    pub layout: Layout,
    /// Source maps it is made from (role order); the first one is its picture.
    pub sources: Vec<String>,
    /// Materials that use it, in model order.
    pub materials: Vec<String>,
    /// Targets that use it (Unity first).
    pub platforms: Vec<Platform>,
    /// Size of its largest source (`(0, 0)` when no source was read).
    pub source_size: (u32, u32),
    /// Its max size ([`max_size`]).
    pub max_size: u32,
    /// The max size is its own, not the value for all.
    pub own_size: bool,
    /// What it holds, for its compression (alpha as the estimate decides it).
    pub usage: TextureUse,
    /// Its compression intent ([`quality`]).
    pub quality: TextureQuality,
    /// The intent is its own, not the value for all.
    pub own_quality: bool,
    /// The size it is written at ([`fit`]).
    pub output_size: (u32, u32),
    /// Memory on the GPU in VRChat (PC), as the performance estimate counts it; `None` when Unity is not a target
    /// or no Unity material uses it.
    pub vram: Option<u64>,
}

/// The textures of `plan` (every output file, in plan order) with their sizes, formats and memory.
pub fn used(derived: &DerivedData, config: &AvatarConfig, plan: &Plan) -> Vec<UsedTexture> {
    let output = &config.textures.output;
    let images = crate::performance::images_by_path(derived);
    let mut users: BTreeMap<&str, (Vec<String>, Vec<Platform>)> = BTreeMap::new();
    for m in &plan.materials {
        for file in m.slots.values() {
            let (materials, platforms) = users.entry(file.as_str()).or_default();
            if !materials.contains(&m.material) {
                materials.push(m.material.clone());
            }
            let p = m.shader.platform();
            if !platforms.contains(&p) {
                platforms.push(p);
            }
        }
    }
    plan.files
        .iter()
        .filter_map(|f| {
            let (materials, mut platforms) = users.get(f.file_name.as_str()).cloned()?;
            platforms.sort_by_key(|p| *p != Platform::Unity);
            let source_size = crate::performance::source_size(f, &images);
            let scaled_from = crate::performance::file_size(f, &images);
            let max = max_size(output, &f.file_name);
            let q = quality(output, &f.file_name);
            let usage = TextureUse::of(f.layout, crate::performance::alpha_used(f, &images));
            Some(UsedTexture {
                file_name: f.file_name.clone(),
                layout: f.layout,
                sources: f.sources.values().cloned().collect(),
                materials,
                vram: platforms.contains(&Platform::Unity).then(|| {
                    let gpu = unity_format(q, output.crunch, usage).gpu;
                    crate::performance::file_memory(f, &images, max, gpu)
                }),
                platforms,
                source_size,
                max_size: max,
                own_size: output.max_size_per_texture.contains_key(&f.file_name),
                usage,
                quality: q,
                own_quality: output.compression_per_texture.contains_key(&f.file_name),
                output_size: fit(scaled_from.0, scaled_from.1, max),
            })
        })
        .collect()
}

/// Sets the max size of the textures `files`: their own entries, or (`None`) back to the value for all.
pub fn set_max_size<'a>(
    output: &mut TextureOutput,
    files: impl IntoIterator<Item = &'a str>,
    size: Option<u32>,
) {
    for f in files {
        match size {
            Some(s) => {
                output.max_size_per_texture.insert(f.to_owned(), s);
            }
            None => {
                output.max_size_per_texture.remove(f);
            }
        }
    }
}

/// Sets the compression of the textures `files`: their own entries, or (`None`) back to the value for all.
pub fn set_quality<'a>(
    output: &mut TextureOutput,
    files: impl IntoIterator<Item = &'a str>,
    quality: Option<TextureQuality>,
) {
    for f in files {
        match quality {
            Some(x) => {
                output.compression_per_texture.insert(f.to_owned(), x);
            }
            None => {
                output.compression_per_texture.remove(f);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_round_down_to_unity_sizes() {
        let mut out = TextureOutput::default();
        assert_eq!(max_size(&out, "a.png"), 2048);
        out.max_size = 1000;
        out.max_size_per_texture.insert("big.png".into(), 4096);
        out.max_size_per_texture.insert("tiny.png".into(), 1);
        out.max_size_per_texture.insert("huge.png".into(), 100_000);
        assert_eq!(max_size(&out, "a.png"), 512);
        assert_eq!(max_size(&out, "big.png"), 4096);
        assert_eq!(max_size(&out, "tiny.png"), 32);
        assert_eq!(max_size(&out, "huge.png"), 16384);
    }

    #[test]
    fn fit_keeps_the_aspect_and_never_enlarges() {
        assert_eq!(fit(4096, 4096, 1024), (1024, 1024));
        assert_eq!(fit(4096, 2048, 1024), (1024, 512));
        assert_eq!(fit(3000, 1500, 2048), (2048, 1024));
        assert_eq!(fit(1000, 3, 32), (32, 1));
        assert_eq!(fit(512, 512, 2048), (512, 512));
        assert_eq!(fit(0, 0, 32), (0, 0));
    }

    #[test]
    fn intents_and_mass_edits() {
        let mut out = TextureOutput::default();
        assert_eq!(quality(&out, "a.png"), TextureQuality::Auto);
        set_quality(
            &mut out,
            ["a.png", "b.png"],
            Some(TextureQuality::Uncompressed),
        );
        set_max_size(&mut out, ["a.png", "b.png"], Some(256));
        assert_eq!(quality(&out, "b.png"), TextureQuality::Uncompressed);
        assert_eq!(max_size(&out, "a.png"), 256);
        set_max_size(&mut out, ["a.png"], None);
        set_quality(&mut out, ["a.png"], None);
        assert_eq!(max_size(&out, "a.png"), 2048);
        assert_eq!(quality(&out, "a.png"), TextureQuality::Auto);
        assert_eq!(max_size(&out, "b.png"), 256);
        out.compression = TextureQuality::HighQuality;
        assert_eq!(quality(&out, "a.png"), TextureQuality::HighQuality);
    }

    /// Unity code, crunched, forced; Resonite `PreferredFormat`, crunch flag.
    fn both(
        q: TextureQuality,
        crunch: bool,
        u: TextureUse,
    ) -> ((i32, bool, bool), (Option<&'static str>, bool)) {
        let unity = unity_format(q, crunch, u);
        let res = resonite_format(q, crunch, u);
        (
            (unity.code(), unity.crunched, unity.forced),
            (res.preferred(), res.crunched),
        )
    }

    #[test]
    fn the_role_table_on_both_platforms() {
        use TextureQuality::*;
        let opaque = TextureUse::Color { alpha: false };
        let alpha = TextureUse::Color { alpha: true };
        let packed = TextureUse::Packed { alpha: false };
        let packed_a = TextureUse::Packed { alpha: true };
        let n = TextureUse::Normal;
        let m = TextureUse::Mask;
        let e = TextureUse::Emission;
        // Auto (and Balanced)
        for q in [Auto, Balanced] {
            assert_eq!(
                both(q, false, opaque),
                ((10, false, true), (Some("BC1_LZMA"), false))
            );
            assert_eq!(
                both(q, false, alpha),
                ((12, false, true), (Some("BC3_LZMA"), false))
            );
            assert_eq!(
                both(q, false, n),
                ((12, false, true), (Some("BC3nm_LZMA"), false))
            );
            assert_eq!(
                both(q, false, m),
                ((26, false, true), (Some("BC1_LZMA"), false))
            );
            assert_eq!(
                both(q, false, packed),
                ((10, false, true), (Some("BC1_LZMA"), false))
            );
            assert_eq!(
                both(q, false, packed_a),
                ((12, false, true), (Some("BC3_LZMA"), false))
            );
            assert_eq!(
                both(q, false, e),
                ((10, false, true), (Some("BC1_LZMA"), false))
            );
        }
        // high quality
        assert_eq!(
            both(HighQuality, true, opaque),
            ((25, false, true), (Some("BC7_LZMA"), false))
        );
        assert_eq!(
            both(HighQuality, false, alpha),
            ((25, false, true), (Some("BC7_LZMA"), false))
        );
        assert_eq!(
            both(HighQuality, false, n),
            ((27, false, true), (Some("BC3nm_LZMA"), false))
        );
        assert_eq!(
            both(HighQuality, false, m),
            ((26, false, true), (Some("BC7_LZMA"), false))
        );
        assert_eq!(
            both(HighQuality, false, e),
            ((25, false, true), (Some("BC7_LZMA"), false))
        );
        // crunch on: the DXT formats crunched, BC4 not
        assert_eq!(
            both(Auto, true, opaque),
            ((28, true, true), (Some("BC1_Crunched"), true))
        );
        assert_eq!(
            both(Auto, true, alpha),
            ((29, true, true), (Some("BC3_Crunched"), true))
        );
        assert_eq!(
            both(Auto, true, n),
            ((29, true, true), (Some("BC3nm_Crunched"), true))
        );
        assert_eq!(
            both(Auto, true, m),
            ((26, false, true), (Some("BC1_Crunched"), true))
        );
        // Small: always crunched
        assert_eq!(
            both(Small, false, opaque),
            ((28, true, true), (Some("BC1_Crunched"), true))
        );
        assert_eq!(
            both(Small, false, m),
            ((26, false, true), (Some("BC1_Crunched"), true))
        );
        // uncompressed and the legacy intents: no override, Resonite as before
        assert_eq!(
            both(Uncompressed, true, opaque),
            ((4, false, false), (None, true))
        );
        assert!(resonite_format(Uncompressed, false, opaque).uncompressed);
        assert_eq!(
            both(CompressedAsBefore, true, alpha),
            ((12, false, false), (None, true))
        );
        assert_eq!(
            both(HighQualityAsBefore, false, n),
            ((27, false, false), (None, true))
        );
        assert_eq!(unity_format(CompressedAsBefore, false, n).compression, 1);
        assert_eq!(unity_format(HighQualityAsBefore, false, n).compression, 2);
        assert_eq!(unity_format(Uncompressed, false, n).compression, 0);
    }

    #[test]
    fn old_config_names_still_load() {
        let out: TextureOutput = serde_json::from_str(
            r#"{"unityMaxSize": 1024, "unityMaxSizePerTexture": {"Body_BaseColor.png": 512}}"#,
        )
        .unwrap();
        assert_eq!(out.max_size, 1024);
        assert_eq!(max_size(&out, "Body_BaseColor.png"), 512);
        let json = serde_json::to_value(&out).unwrap();
        assert_eq!(json["maxSize"], 1024);
        assert!(json.get("unityMaxSize").is_none());
    }
}
