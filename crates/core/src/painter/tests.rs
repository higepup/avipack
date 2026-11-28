use std::path::Path;

use image::{DynamicImage, GrayImage, RgbImage, RgbaImage};
use serde_json::{Value, json};

use super::preset::{self, ChannelInfo, PresetInfo, ProjectInfo, SetInfo};
use super::*;
use crate::derived::{ColorSpace, PresetMapUse, TextureRole};

fn ch(kind: &str, format: &str, label: &str) -> ChannelInfo {
    ChannelInfo {
        kind: kind.into(),
        label: label.into(),
        format: format.into(),
    }
}

fn body() -> SetInfo {
    SetInfo {
        name: "Body".into(),
        width: 2048,
        height: 2048,
        layered: false,
        uv_tiles: false,
        channels: vec![
            ch("BaseColor", "sRGB8", ""),
            ch("Opacity", "L8", ""),
            ch("Metallic", "L8", ""),
            ch("Roughness", "L8", ""),
            ch("Normal", "RGB16F", ""),
            ch("Height", "L16F", ""),
            ch("Emissive", "sRGB8", ""),
            ch("User0", "L8", "Outline"),
            ch("User3", "L16", "Rim Light"),
            ch("User5", "sRGB8", "Tint"),
            ch("Specular", "RGB8", ""),
        ],
    }
}

fn files(maps: &[preset::PlannedMap]) -> Vec<&str> {
    maps.iter().map(|m| m.file.as_str()).collect()
}

fn sources(map: &preset::PlannedMap) -> Vec<(String, String, String)> {
    map.definition["channels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["srcMapType"].as_str().unwrap().to_owned(),
                c["srcMapName"].as_str().unwrap().to_owned(),
                c["destChannel"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn src(kind: &str, name: &str, dest: &str) -> (String, String, String) {
    (kind.into(), name.into(), dest.into())
}

#[test]
fn map_names_of_channel_types() {
    assert_eq!(preset::map_name("BaseColor"), "basecolor");
    assert_eq!(preset::map_name("AO"), "ambientOcclusion");
    assert_eq!(preset::map_name("User12"), "user12");
    assert_eq!(preset::map_name("Specularlevel"), "specularlevel");
}

#[test]
fn standard_maps_then_every_other_channel_raw() {
    let maps = preset::plan(&body());
    assert_eq!(
        files(&maps),
        [
            "BaseColor",
            "Normal",
            "Metallic",
            "Smoothness",
            "Emission",
            "Occlusion",
            "Height",
            "Channel_user0",
            "Channel_user3",
            "Channel_user5",
            "Channel_specular",
        ]
    );
    let base = &maps[0];
    assert_eq!(base.role, Some(TextureRole::BaseColor));
    assert_eq!(base.color_space, ColorSpace::Srgb);
    assert_eq!(
        sources(base).last().unwrap(),
        &src("documentMap", "opacity", "A")
    );
    assert_eq!(base.definition["fileName"], "$textureSet/BaseColor");
    assert_eq!(base.definition["parameters"]["bitDepth"], "8");
    assert_eq!(base.definition["parameters"]["fileFormat"], "png");
    assert_eq!(
        base.definition["parameters"]["paddingAlgorithm"],
        "infinite"
    );

    let normal = &maps[1];
    assert!(
        sources(normal)
            .iter()
            .all(|s| s.1 == "Normal_OpenGL" && s.0 == "virtualMap")
    );
    // A 16-bit normal channel: 16-bit PNG, no dithering.
    assert_eq!(normal.definition["parameters"]["bitDepth"], "16");
    assert_eq!(normal.definition["parameters"]["dithering"], false);

    let smooth = &maps[3];
    assert_eq!(smooth.role, Some(TextureRole::Smoothness));
    assert_eq!(smooth.channel, "roughness");
    assert_eq!(sources(smooth), [src("virtualMap", "Glossiness", "L")]);

    let user3 = &maps[8];
    assert!(user3.raw && user3.role.is_none());
    assert_eq!(user3.channel, "user3");
    assert_eq!(user3.definition["parameters"]["bitDepth"], "16");
    assert_eq!(sources(user3), [src("documentMap", "user3", "L")]);
    // A colour user channel keeps its colours.
    let user5 = &maps[9];
    assert_eq!(user5.color_space, ColorSpace::Srgb);
    assert_eq!(sources(user5).len(), 3);
}

#[test]
fn labels_are_never_source_names() {
    let maps = preset::plan(&body());
    let all: Vec<_> = maps.iter().flat_map(sources).collect();
    for label in ["Outline", "Rim Light", "Tint"] {
        assert!(!all.iter().any(|s| s.1 == label), "{label} used as source");
    }
}

#[test]
fn small_sets_get_only_what_they_have() {
    let set = SetInfo {
        channels: vec![ch("Opacity", "L8", ""), ch("Glossiness", "L8", "")],
        ..body()
    };
    let maps = preset::plan(&set);
    assert_eq!(
        files(&maps),
        ["Opacity", "Normal", "Smoothness", "Occlusion"]
    );
    assert_eq!(maps[2].channel, "glossiness");
    // 8-bit normals are dithered.
    assert_eq!(maps[1].definition["parameters"]["dithering"], true);
    let base = SetInfo {
        channels: vec![ch("BaseColor", "sRGB8", "")],
        ..body()
    };
    let maps = preset::plan(&base);
    assert_eq!(sources(&maps[0]).len(), 3, "no alpha without opacity");
}

#[test]
fn config_has_one_preset_per_set() {
    let a = body();
    let b = SetInfo {
        name: "Hair".into(),
        channels: vec![ch("BaseColor", "sRGB8", "")],
        ..body()
    };
    let pa = preset::plan(&a);
    let pb = preset::plan(&b);
    let config = preset::export_config(&[(&a, &pa), (&b, &pb)], Path::new(r"C:\cache\export"));
    assert_eq!(config["exportPath"], "C:/cache/export");
    assert_eq!(
        config["exportList"],
        json!([
            {"rootPath": "Body", "exportPreset": "avipack-0"},
            {"rootPath": "Hair", "exportPreset": "avipack-1"},
        ])
    );
    assert_eq!(
        config["exportPresets"][1]["maps"].as_array().unwrap().len(),
        pb.len()
    );
    assert_eq!(config["exportShaderParams"], false);
}

fn preset_with(maps: Value) -> PresetInfo {
    serde_json::from_value(
        json!({"id": "resource://your_assets/poi", "installed": true, "maps": maps}),
    )
    .unwrap()
}

#[test]
fn preset_rules_per_channel() {
    let preset = preset_with(json!([
        {"fileName": "$textureSet_PoiyomiMasks", "channels": [
            {"destChannel": "R", "srcChannel": "L", "srcMapType": "documentMap", "srcMapName": "user0"},
            {"destChannel": "A", "srcChannel": "L", "srcMapType": "documentMap", "srcMapName": "user3"},
        ]},
        {"fileName": "Resonite/$textureSet_OutlineMask", "channels": [
            {"destChannel": "L", "srcChannel": "L", "srcMapType": "documentMap", "srcMapName": "User0"},
        ]},
        {"fileName": "$textureSet_Normal", "channels": [
            {"destChannel": "R", "srcChannel": "R", "srcMapType": "virtualMap", "srcMapName": "Normal_OpenGL"},
        ]},
    ]));
    assert_eq!(
        preset::preset_uses(&preset, "user0"),
        [
            PresetMapUse {
                file_name: "$textureSet_PoiyomiMasks".into(),
                dest_channels: "R".into()
            },
            PresetMapUse {
                file_name: "Resonite/$textureSet_OutlineMask".into(),
                dest_channels: "L".into()
            },
        ]
    );
    assert!(preset::preset_uses(&preset, "user7").is_empty());
    assert!(preset::preset_uses(&PresetInfo::default(), "user0").is_empty());
}

fn save(path: &Path, image: DynamicImage) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(path).unwrap();
}

fn gray(w: u32, flat: bool) -> DynamicImage {
    DynamicImage::ImageLuma8(GrayImage::from_fn(w, w, |x, _| {
        image::Luma([if flat { 0 } else { (x * 40) as u8 }])
    }))
}

#[test]
fn export_is_checked_file_by_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("export");
    let spp = Path::new("C:/avatar/Body.spp");
    let set = SetInfo {
        channels: vec![
            ch("BaseColor", "sRGB8", ""),
            ch("Opacity", "L8", ""),
            ch("User0", "L8", "Outline"),
            ch("User1", "L8", "Glitter"),
            // With an AO channel the occlusion map is expected, so a missing one is reported.
            ch("AO", "L8", ""),
        ],
        ..body()
    };
    let info = ProjectInfo {
        texture_sets: vec![set.clone()],
        export_preset: preset_with(json!([
            {"fileName": "$textureSet_PoiyomiMasks", "channels": [
                {"destChannel": "R", "srcChannel": "L", "srcMapType": "documentMap", "srcMapName": "user0"},
            ]},
        ])),
    };
    let plans = vec![(&info.texture_sets[0], preset::plan(&set))];
    let set_dir = out.join("Body");
    save(
        &set_dir.join("BaseColor.png"),
        DynamicImage::ImageRgba8(RgbaImage::from_fn(4, 4, |x, y| {
            image::Rgba([x as u8 * 60, y as u8 * 60, 9, if x == 0 { 0 } else { 255 }])
        })),
    );
    save(
        &set_dir.join("Normal.png"),
        DynamicImage::ImageRgb8(RgbImage::from_pixel(4, 4, image::Rgb([128, 128, 255]))),
    );
    // Occlusion missing.
    save(&set_dir.join("Channel_user0.png"), gray(4, false));
    // An all-black user channel: what a label as source name gives.
    save(&set_dir.join("Channel_user1.png"), gray(4, true));
    let report = ExportReport {
        status: "Success".into(),
        message: String::new(),
        files: Default::default(),
    };

    let r = read_export(spp, &info, &plans, Some(&report), &out);
    assert_eq!(r.texture_sets.len(), 1);
    let ts = &r.texture_sets[0];
    assert_eq!(ts.resolution, 2048);
    assert_eq!(
        ts.source,
        TextureSetSource::Painter {
            spp: "C:/avatar/Body.spp".into(),
            export_preset: Some("resource://your_assets/poi".into()),
            export_preset_installed: true,
        }
    );
    let user0 = ts.channels.iter().find(|c| c.name == "user0").unwrap();
    assert_eq!(user0.label, "Outline");
    assert_eq!(user0.format, "L8");
    assert_eq!(user0.preset_maps[0].file_name, "$textureSet_PoiyomiMasks");
    let maps: Vec<_> = ts
        .maps
        .iter()
        .map(|m| (m.channel.as_str(), m.image.has_content))
        .collect();
    assert_eq!(
        maps,
        [
            ("basecolor", true),
            ("normal", false),
            ("user0", true),
            ("user1", false)
        ]
    );
    let base = &ts.maps[0];
    assert!(base.image.alpha_used);
    assert_eq!(base.image.color_space, ColorSpace::Srgb);
    assert_eq!(ts.maps[2].image.color_space, ColorSpace::Linear);

    let codes: Vec<_> = r.warnings.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(
        codes,
        [codes::MAP_EMPTY, codes::MAP_MISSING, codes::CHANNEL_EMPTY]
    );
    let empty = &r.warnings[2];
    assert_eq!(empty.args["channel"], "user1");
    assert_eq!(empty.args["label"], "Glitter");
    assert_eq!(empty.args["file"], "Body.spp");
    assert_eq!(empty.args["spp"], "C:/avatar/Body.spp");
    assert_eq!(
        empty.subject,
        Some(Subject::TextureSet {
            name: "Body".into()
        })
    );
    assert_eq!(r.warnings[1].args["map"], "Occlusion");
}

#[test]
fn maps_fed_only_by_baked_maps_may_be_missing() {
    // Painter writes no file for AO_Mixed / Normal_OpenGL when nothing feeds them.
    let dir = tempfile::tempdir().unwrap();
    let set = SetInfo {
        channels: vec![ch("BaseColor", "sRGB8", "")],
        ..body()
    };
    let plans = preset::plan(&set);
    let optional: Vec<_> = plans
        .iter()
        .filter(|m| m.optional)
        .map(|m| m.file.as_str())
        .collect();
    assert_eq!(optional, ["Normal", "Occlusion"]);
    assert!(
        preset::plan(&body())
            .iter()
            .all(|m| !m.optional || m.file == "Occlusion")
    );
    let info = ProjectInfo {
        texture_sets: vec![set.clone()],
        export_preset: PresetInfo::default(),
    };
    save(
        &dir.path().join("Body").join("BaseColor.png"),
        gray(4, false),
    );
    let r = read_export(
        Path::new("C:/a.spp"),
        &info,
        &[(&info.texture_sets[0], plans)],
        None,
        dir.path(),
    );
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.texture_sets[0].maps.len(), 1);
}

#[test]
fn reported_files_are_found_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("export");
    let elsewhere = out.join("Body_1").join("Normal.png");
    save(&elsewhere, gray(4, false));
    let reported = vec![elsewhere.to_string_lossy().replace('\\', "/")];
    assert_eq!(
        find_file(&out, "Body?", "Normal", Some(&reported)).unwrap(),
        std::path::PathBuf::from(&reported[0])
    );
    assert!(find_file(&out, "Body?", "Normal", None).is_none());
}

#[test]
fn project_level_warnings() {
    let spp = Path::new("D:/a/Avatar.spp");
    let info = ProjectInfo {
        texture_sets: vec![],
        export_preset: serde_json::from_value(
            json!({"id": "resource://gone/old preset", "installed": false}),
        )
        .unwrap(),
    };
    let report = ExportReport {
        status: "Warning".into(),
        message: "something".into(),
        files: Default::default(),
    };
    let r = read_export(spp, &info, &[], Some(&report), Path::new("D:/none"));
    let codes: Vec<_> = r.warnings.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(
        codes,
        [
            codes::NO_TEXTURE_SETS,
            codes::PRESET_MISSING,
            codes::EXPORT_STATUS
        ]
    );
    assert_eq!(r.warnings[1].args["preset"], "resource://gone/old preset");

    let layered = SetInfo {
        layered: true,
        channels: vec![],
        ..body()
    };
    let info = ProjectInfo {
        texture_sets: vec![layered.clone()],
        export_preset: PresetInfo::default(),
    };
    let r = read_export(
        spp,
        &info,
        &[(&layered, vec![])],
        None,
        Path::new("D:/none"),
    );
    assert_eq!(r.warnings[0].code, codes::LAYERED);
}

#[test]
fn earlier_warnings_are_kept_by_spp_path() {
    let a = Path::new("D:/a/Avatar.spp");
    let b = Path::new("D:/b/Avatar.spp");
    let ws = vec![
        warning(Severity::Info, codes::MAP_EMPTY, a, Some("Body"), &[]),
        warning(Severity::Info, codes::MAP_EMPTY, b, Some("Body"), &[]),
        tag(
            Warning {
                severity: Severity::Warning,
                code: crate::tools::painter_session::codes::ORIGINAL_OPEN.into(),
                args: Default::default(),
                subject: None,
            },
            a,
        ),
    ];
    let kept: Vec<_> = warnings_of(&ws, a).collect();
    assert_eq!(kept, [&ws[0]]);
}

#[test]
fn warning_keys_are_translated() {
    let ftl = include_str!("../../../../locales/en/painter.ftl");
    for code in codes::ALL {
        assert!(
            ftl.lines().any(|l| l.starts_with(&format!("{code} ="))),
            "{code} missing from locales/en/painter.ftl"
        );
    }
}

#[test]
fn scripts_define_main() {
    for s in [INSPECT_SCRIPT, EXPORT_SCRIPT] {
        assert!(s.code.contains("\ndef main(args):"), "{}", s.name);
    }
}
