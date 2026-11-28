//! What the app asks Painter to export, and what it reads back (doc/app_control.md, Painter row).
//!
//! [`plan`] turns a texture set's channels into the files to export: the standard maps every target needs,
//! then every other channel raw, one image each, always by its export map name (`user0`, never the user label:
//! a label as source name exports an all-black map yet reports success). [`export_config`] writes the plans as
//! Painter's JSON export configuration, one preset per texture set. [`preset_uses`] reads the project's own
//! export preset to record which of its output maps a channel feeds.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::derived::{ColorSpace, PresetMapUse, TextureRole};

/// What `inspect_project.py` reports.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub texture_sets: Vec<SetInfo>,
    #[serde(default)]
    pub export_preset: PresetInfo,
}

/// One texture set of the open project.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetInfo {
    pub name: String,
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    /// A layered material (several stacks); only the default stack's channels are listed.
    #[serde(default)]
    pub layered: bool,
    /// Uses UDIM tiles.
    #[serde(default)]
    pub uv_tiles: bool,
    pub channels: Vec<ChannelInfo>,
}

/// One channel of a texture set's stack.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelInfo {
    /// Painter's `ChannelType` name (`BaseColor`, `AO`, `User0`, ...).
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub label: String,
    /// Painter's `ChannelFormat` name (`sRGB8`, `L8`, `RGB16F`, ...).
    #[serde(default)]
    pub format: String,
}

impl ChannelInfo {
    /// The channel's export map name ([`map_name`]).
    pub fn map_name(&self) -> String {
        map_name(&self.kind)
    }
}

/// The project's export preset.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PresetInfo {
    /// What `alg.mapexport.getProjectExportPreset()` returned.
    pub id: Option<String>,
    /// Still installed, so `maps` holds its rules.
    pub installed: bool,
    pub maps: Vec<PresetMap>,
    /// Why the preset could not be read.
    pub error: Option<String>,
}

/// One output map of an export preset.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PresetMap {
    pub file_name: String,
    pub channels: Vec<PresetChannel>,
}

/// One channel rule of an output map.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PresetChannel {
    pub dest_channel: String,
    pub src_channel: String,
    pub src_map_type: String,
    pub src_map_name: String,
}

/// The export map name of a `ChannelType` (`BaseColor` -> `basecolor`, `AO` -> `ambientOcclusion`,
/// `User0` -> `user0`).
pub fn map_name(channel_type: &str) -> String {
    match channel_type {
        "AO" => "ambientOcclusion".into(),
        other => other.to_ascii_lowercase(),
    }
}

/// Channels the standard maps already export; every other channel is exported raw.
pub const STANDARD_CHANNELS: &[&str] = &[
    "basecolor",
    "opacity",
    "normal",
    "height",
    "metallic",
    "roughness",
    "glossiness",
    "emissive",
    "ambientOcclusion",
];

/// File-name prefix of a raw channel export (`Channel_user0.png`).
pub const RAW_PREFIX: &str = "Channel_";

/// One file the export writes for a texture set.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedMap {
    /// File stem, also the name of the map in warnings (`BaseColor`, `Channel_user0`).
    pub file: String,
    /// What the map is for; none for raw channels (their meaning is worked out later, task 012).
    pub role: Option<TextureRole>,
    /// The Painter channel it mainly comes from (`basecolor`, `user0`).
    pub channel: String,
    /// A raw export of a channel no standard map covers.
    pub raw: bool,
    /// Fed only by baked mesh maps here (no channel behind it): Painter writes no file at all when they are not
    /// baked, so a missing file is expected and not reported.
    pub optional: bool,
    pub color_space: ColorSpace,
    /// Painter's output map definition (`fileName`, `channels`, `parameters`).
    pub definition: Value,
}

fn doc(name: &str, src: &str, dest: &str) -> Value {
    json!({"destChannel": dest, "srcChannel": src, "srcMapType": "documentMap", "srcMapName": name})
}

fn virt(name: &str, src: &str, dest: &str) -> Value {
    json!({"destChannel": dest, "srcChannel": src, "srcMapType": "virtualMap", "srcMapName": name})
}

/// PNG bit depth for a channel format: 8 for 8-bit channels, else 16 (the cap, doc/config.md, textures).
fn depth(format: &str) -> u8 {
    if format.contains("16") || format.contains("32") {
        16
    } else {
        8
    }
}

/// A grayscale channel format (`L8`, `L16F`, ...).
fn is_gray(format: &str) -> bool {
    format.starts_with('L')
}

fn definition(file: &str, channels: Vec<Value>, bit_depth: u8) -> Value {
    json!({
        "fileName": format!("$textureSet/{file}"),
        "channels": channels,
        "parameters": {
            "fileFormat": "png",
            "bitDepth": bit_depth.to_string(),
            // 8-bit normals band without it; other maps keep their exact values.
            "dithering": false,
            "paddingAlgorithm": "infinite",
        },
    })
}

/// The files to export for one texture set.
///
/// Standard maps (doc/app_control.md): `BaseColor` (RGB base colour, A opacity when the set has it; `Opacity`
/// alone without base colour), `Normal` (OpenGL, from Painter's `Normal_OpenGL` so baked normals and height are
/// in it), `Metallic`, `Smoothness` (Painter's `Glossiness`, from roughness or glossiness), `Emission`,
/// `Occlusion` (`AO_Mixed`: baked times painted AO), `Height`. Normal and occlusion are always exported, since
/// baked mesh maps feed them without a channel; the empty-map check drops flat ones. Then one `Channel_<name>`
/// per remaining channel: grayscale for `L` formats, RGB otherwise.
pub fn plan(set: &SetInfo) -> Vec<PlannedMap> {
    let find = |name: &str| set.channels.iter().find(|c| c.map_name() == name);
    let mut maps = Vec::new();
    fn push(
        maps: &mut Vec<PlannedMap>,
        file: &str,
        role: TextureRole,
        channel: &str,
        color_space: ColorSpace,
        channels: Vec<Value>,
        bit_depth: u8,
    ) {
        maps.push(PlannedMap {
            file: file.into(),
            role: Some(role),
            channel: channel.into(),
            raw: false,
            optional: false,
            color_space,
            definition: definition(file, channels, bit_depth),
        });
    }

    let opacity = find("opacity");
    if let Some(base) = find("basecolor") {
        let mut channels: Vec<Value> = ["R", "G", "B"]
            .iter()
            .map(|c| doc("basecolor", c, c))
            .collect();
        let mut bits = depth(&base.format);
        if let Some(o) = opacity {
            channels.push(doc("opacity", "L", "A"));
            bits = bits.max(depth(&o.format));
        }
        push(
            &mut maps,
            "BaseColor",
            TextureRole::BaseColor,
            "basecolor",
            ColorSpace::Srgb,
            channels,
            bits,
        );
    } else if let Some(o) = opacity {
        push(
            &mut maps,
            "Opacity",
            TextureRole::Opacity,
            "opacity",
            ColorSpace::Linear,
            vec![doc("opacity", "L", "L")],
            depth(&o.format),
        );
    }

    let normal_bits = [find("normal"), find("height")]
        .into_iter()
        .flatten()
        .map(|c| depth(&c.format))
        .max()
        .unwrap_or(8);
    let mut normal = definition(
        "Normal",
        ["R", "G", "B"]
            .iter()
            .map(|c| virt("Normal_OpenGL", c, c))
            .collect(),
        normal_bits,
    );
    normal["parameters"]["dithering"] = Value::Bool(normal_bits == 8);
    maps.push(PlannedMap {
        file: "Normal".into(),
        role: Some(TextureRole::Normal),
        channel: "normal".into(),
        raw: false,
        optional: false,
        color_space: ColorSpace::Linear,
        definition: normal,
    });

    if let Some(m) = find("metallic") {
        push(
            &mut maps,
            "Metallic",
            TextureRole::Metallic,
            "metallic",
            ColorSpace::Linear,
            vec![doc("metallic", "L", "L")],
            depth(&m.format),
        );
    }
    if let Some(g) = find("glossiness").or_else(|| find("roughness")) {
        push(
            &mut maps,
            "Smoothness",
            TextureRole::Smoothness,
            &g.map_name(),
            ColorSpace::Linear,
            vec![virt("Glossiness", "L", "L")],
            depth(&g.format),
        );
    }
    if let Some(e) = find("emissive") {
        push(
            &mut maps,
            "Emission",
            TextureRole::Emission,
            "emissive",
            ColorSpace::Srgb,
            ["R", "G", "B"]
                .iter()
                .map(|c| doc("emissive", c, c))
                .collect(),
            depth(&e.format),
        );
    }
    push(
        &mut maps,
        "Occlusion",
        TextureRole::Occlusion,
        "ambientOcclusion",
        ColorSpace::Linear,
        vec![virt("AO_Mixed", "L", "L")],
        find("ambientOcclusion").map_or(8, |c| depth(&c.format)),
    );
    if let Some(h) = find("height") {
        push(
            &mut maps,
            "Height",
            TextureRole::Height,
            "height",
            ColorSpace::Linear,
            vec![doc("height", "L", "L")],
            depth(&h.format),
        );
    }

    for c in &set.channels {
        let name = c.map_name();
        if STANDARD_CHANNELS.contains(&name.as_str()) {
            continue;
        }
        let file = format!("{RAW_PREFIX}{name}");
        let (channels, color_space) = if is_gray(&c.format) {
            (vec![doc(&name, "L", "L")], ColorSpace::Linear)
        } else {
            let space = if c.format.starts_with("sRGB") {
                ColorSpace::Srgb
            } else {
                ColorSpace::Linear
            };
            (
                ["R", "G", "B"].iter().map(|x| doc(&name, x, x)).collect(),
                space,
            )
        };
        maps.push(PlannedMap {
            definition: definition(&file, channels, depth(&c.format)),
            file,
            role: None,
            channel: name,
            raw: true,
            optional: false,
            color_space,
        });
    }
    let has = |name: &str| find(name).is_some();
    for m in &mut maps {
        m.optional = match m.file.as_str() {
            "Normal" => !has("normal") && !has("height"),
            "Occlusion" => !has("ambientOcclusion"),
            _ => false,
        };
    }
    maps
}

/// Name of the app's preset for the `index`-th texture set.
fn preset_name(index: usize) -> String {
    format!("avipack-{index}")
}

/// Painter's export configuration: one preset per texture set, PNGs into `out` (`<out>/<set>/<file>.png`).
pub fn export_config(sets: &[(&SetInfo, &[PlannedMap])], out: &Path) -> Value {
    let presets: Vec<Value> = sets
        .iter()
        .enumerate()
        .map(|(i, (_, maps))| {
            json!({
                "name": preset_name(i),
                "maps": maps.iter().map(|m| m.definition.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    let list: Vec<Value> = sets
        .iter()
        .enumerate()
        .map(|(i, (set, _))| json!({"rootPath": set.name, "exportPreset": preset_name(i)}))
        .collect();
    json!({
        "exportShaderParams": false,
        "exportPath": out.to_string_lossy().replace('\\', "/"),
        "exportPresets": presets,
        "exportList": list,
        "exportParameters": [{"parameters": {"paddingAlgorithm": "infinite"}}],
    })
}

/// The project preset's output maps that read the channel `map_name` (a document map of that name), with the
/// output channels it is written to.
pub fn preset_uses(preset: &PresetInfo, map_name: &str) -> Vec<PresetMapUse> {
    preset
        .maps
        .iter()
        .filter_map(|m| {
            let dest: String = m
                .channels
                .iter()
                .filter(|c| {
                    c.src_map_type == "documentMap" && c.src_map_name.eq_ignore_ascii_case(map_name)
                })
                .map(|c| c.dest_channel.as_str())
                .collect();
            (!dest.is_empty()).then(|| PresetMapUse {
                file_name: m.file_name.clone(),
                dest_channels: dest,
            })
        })
        .collect()
}
