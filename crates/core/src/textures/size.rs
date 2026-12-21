//! The size and format of each written texture (doc/config.md, textures; doc/generation/textures.md, texture repacking;
//! task 080).
//!
//! A texture here is an output file of the repacking ([`super::repack::Plan::files`]), named by its file name. Its
//! max size and format are its own entry in [`TextureOutput`] when it has one, else the value for all. The max size
//! is what the file is scaled down to when it is written ([`fit`], every target), what Unity imports it at (`.meta`)
//! and what the performance estimate counts; the format is Unity's compression and Resonite's `Uncompressed`.
//! [`used`] lists the textures with what they become, for the Textures page.

use std::collections::BTreeMap;

use super::repack::{Layout, Plan};
use crate::config::{AvatarConfig, Platform, TextureFormat, TextureOutput};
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

/// Format of the texture `file_name`: its own if it has one, else the format for all.
pub fn format(output: &TextureOutput, file_name: &str) -> TextureFormat {
    output
        .format_per_texture
        .get(file_name)
        .copied()
        .unwrap_or(output.format)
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
    /// Its format ([`format`]).
    pub format: TextureFormat,
    /// The format is its own, not the format for all.
    pub own_format: bool,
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
            let fmt = format(output, &f.file_name);
            Some(UsedTexture {
                file_name: f.file_name.clone(),
                layout: f.layout,
                sources: f.sources.values().cloned().collect(),
                materials,
                vram: platforms
                    .contains(&Platform::Unity)
                    .then(|| crate::performance::file_memory(f, &images, max, fmt)),
                platforms,
                source_size,
                max_size: max,
                own_size: output.max_size_per_texture.contains_key(&f.file_name),
                format: fmt,
                own_format: output.format_per_texture.contains_key(&f.file_name),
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

/// Sets the format of the textures `files`: their own entries, or (`None`) back to the format for all.
pub fn set_format<'a>(
    output: &mut TextureOutput,
    files: impl IntoIterator<Item = &'a str>,
    format: Option<TextureFormat>,
) {
    for f in files {
        match format {
            Some(x) => {
                output.format_per_texture.insert(f.to_owned(), x);
            }
            None => {
                output.format_per_texture.remove(f);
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
    fn formats_and_mass_edits() {
        let mut out = TextureOutput::default();
        assert_eq!(format(&out, "a.png"), TextureFormat::Compressed);
        set_format(
            &mut out,
            ["a.png", "b.png"],
            Some(TextureFormat::Uncompressed),
        );
        set_max_size(&mut out, ["a.png", "b.png"], Some(256));
        assert_eq!(format(&out, "b.png"), TextureFormat::Uncompressed);
        assert_eq!(max_size(&out, "a.png"), 256);
        set_max_size(&mut out, ["a.png"], None);
        set_format(&mut out, ["a.png"], None);
        assert_eq!(max_size(&out, "a.png"), 2048);
        assert_eq!(format(&out, "a.png"), TextureFormat::Compressed);
        assert_eq!(max_size(&out, "b.png"), 256);
        out.format = TextureFormat::HighQuality;
        assert_eq!(format(&out, "a.png"), TextureFormat::HighQuality);
        assert_eq!(
            TextureFormat::HighQuality.on(Platform::Resonite),
            TextureFormat::Compressed
        );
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
