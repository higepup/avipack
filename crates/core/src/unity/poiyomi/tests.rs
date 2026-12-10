//! The shipped Poiyomi data against the shader source (fixture excerpt) and the materials Unity wrote itself
//! (task 036 reference), plus the material choices.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use yaml_rust2::Yaml;

use super::*;
use crate::config::{ShapeKeyConfig, ShapeKeyPurpose, ShapeKeyToggle, Toggle};
use crate::derived::{Material, Mesh, ModelKind, ShapeKey};
use crate::textures::repack::{Layout, MaterialTextures, OutputFile};
use crate::unity::project::yaml::UnityFile;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn excerpt() -> String {
    std::fs::read_to_string(fixtures().join("poiyomi-10.0.31/Poiyomi Toon.excerpt.shader")).unwrap()
}

fn reference(name: &str) -> String {
    std::fs::read_to_string(
        fixtures()
            .join("unity2022-reference/Assets/Avipack/AvipackReference/Materials")
            .join(name),
    )
    .unwrap()
}

/// `_Mode`'s `on_value_actions` as written in the shader: value -> (property -> value).
fn shader_presets(src: &str) -> BTreeMap<u32, BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for line in src.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("{value:") else {
            continue;
        };
        let value: u32 = rest[..rest.find(',').unwrap()].parse().unwrap();
        let mut props = BTreeMap::new();
        for part in rest.split("data:").skip(1) {
            let kv = &part[..part.find('}').unwrap()];
            let (k, v) = kv.split_once('=').unwrap();
            props.insert(k.to_owned(), v.to_owned());
        }
        out.insert(value, props);
    }
    out
}

#[test]
fn presets_match_the_shader() {
    let src = excerpt();
    assert!(src.contains(&format!("Shader \"{SHADER_NAME}\"")));
    let presets = shader_presets(&src);
    assert_eq!(presets.len(), RenderingPreset::ALL.len());
    for p in RenderingPreset::ALL {
        let shader = &presets[&p.mode()];
        let v = p.values();
        assert_eq!(shader["render_queue"], v.render_queue.to_string(), "{p:?}");
        assert_eq!(shader["render_type"], v.render_type, "{p:?}");
        assert_eq!(shader.len(), 2 + PRESET_FLOATS.len(), "{p:?}");
        for (k, x) in PRESET_FLOATS.iter().zip(v.floats) {
            let s: f32 = shader[*k].parse().unwrap();
            assert_eq!(s, x, "{p:?} {k}");
        }
    }
}

/// Every property a material may set is declared in the shader; every keyword belongs to the property that
/// turns it on.
#[test]
fn properties_and_keywords_are_the_shaders() {
    let src = excerpt();
    let declared = |p: &str| {
        src.lines().any(|l| {
            // skip the attributes: `[A][B(x)] _Name (`
            let mut l = l.trim_start();
            while let Some(rest) = l.strip_prefix('[') {
                let Some(end) = rest.find(']') else { break };
                l = rest[end + 1..].trim_start();
            }
            l.strip_prefix(p)
                .is_some_and(|r| r.trim_start().starts_with('('))
        })
    };
    let all = PoiyomiMaterial {
        name: "All".into(),
        file_stem: "All".into(),
        preset: RenderingPreset::Cutout,
        double_sided: true,
        slots: Slot::ALL
            .iter()
            .map(|s| (*s, format!("{s:?}.png")))
            .collect(),
        discard: Some(TileDiscard {
            uv_channel: 2,
            discarded: (0..4)
                .flat_map(|r| (0..4).map(move |c| (r, c)))
                .filter(|t| *t != (0, 0))
                .collect(),
            animated: BTreeSet::from([(0, 1)]),
        }),
    };
    for p in all.floats().keys() {
        assert!(declared(p), "{p} not in the shader");
    }
    for s in all.slots.keys() {
        if let Some(p) = Shader::Poiyomi.property(*s) {
            assert!(declared(p), "{p} not in the shader");
        }
    }
    let toggle = |kw: &str, prop: &str| {
        let lines: Vec<&str> = src.lines().collect();
        lines.iter().enumerate().any(|(i, l)| {
            let tag = format!("[ThryToggle({kw})]");
            (l.contains(&format!("{tag}{prop} ")) || l.contains(&format!("{tag}{prop}(")))
                || (l.trim_end().ends_with(&tag)
                    && lines
                        .get(i + 1)
                        .is_some_and(|n| n.trim_start().starts_with(prop)))
        })
    };
    assert!(toggle("MOCHIE_PBR", "_MochieBRDF"));
    assert!(toggle("_EMISSION", "_EnableEmission"));
    assert!(toggle("POI_PARALLAX", "_PoiParallax"));
    assert!(toggle("POI_UDIMDISCARD", "_EnableUDIMDiscardOptions"));
    assert!(
        src.lines()
            .any(|l| l.contains("[TextureKeyword]") && l.contains("]_LightingAOMaps ("))
    );
    assert!(src.contains("#pragma shader_feature_local PROP_LIGHTINGAOMAPS"));
    assert_eq!(
        all.keywords().into_iter().collect::<Vec<_>>(),
        [
            "MOCHIE_PBR",
            "POI_PARALLAX",
            "POI_UDIMDISCARD",
            "PROP_LIGHTINGAOMAPS",
            "_EMISSION"
        ]
    );
    // the slots' channels are the packed layout's (R metallic, G smoothness, B reflection, A specular)
    for (p, v) in [
        ("_MochieMetallicMapsMetallicChannel", "= 0"),
        ("_MochieMetallicMapsRoughnessChannel", "= 1"),
        ("_MochieMetallicMapsReflectionMaskChannel", "= 2"),
        ("_MochieMetallicMapsSpecularMaskChannel", "= 3"),
        ("_LightDataAOStrengthR", "= 1"),
    ] {
        assert!(
            src.lines()
                .any(|l| l.contains(&format!("]{p} (")) && l.trim_end().ends_with(v)),
            "{p}"
        );
    }
}

fn material_doc(text: &str) -> Yaml {
    let file = UnityFile::parse(text).unwrap();
    let doc = file.get(MATERIAL_FILE_ID).unwrap();
    assert_eq!(doc.class_id, 21);
    doc.body.clone()
}

fn named(y: &Yaml) -> BTreeMap<String, Yaml> {
    y.as_vec()
        .map(|v| {
            v.iter()
                .filter_map(|i| {
                    let (k, v) = i.as_hash()?.iter().next()?;
                    Some((k.as_str()?.to_owned(), v.clone()))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn float(y: &Yaml) -> f32 {
    match y {
        Yaml::Integer(i) => *i as f32,
        Yaml::Real(r) => r.parse().unwrap(),
        _ => panic!("{y:?}"),
    }
}

fn floats(body: &Yaml) -> BTreeMap<String, f32> {
    named(&body["m_SavedProperties"]["m_Floats"])
        .into_iter()
        .map(|(k, v)| (k, float(&v)))
        .collect()
}

fn keywords(body: &Yaml) -> Vec<String> {
    body["m_ValidKeywords"]
        .as_vec()
        .map(|v| v.iter().map(|k| k.as_str().unwrap().to_owned()).collect())
        .unwrap_or_default()
}

fn plain(name: &str, preset: RenderingPreset, double_sided: bool) -> PoiyomiMaterial {
    PoiyomiMaterial {
        name: name.into(),
        file_stem: name.into(),
        preset,
        double_sided,
        slots: BTreeMap::new(),
        discard: None,
    }
}

/// Unity's own materials (Body: Cutout, Hat: Opaque, Glasses: Fade) hold the values the writer sets.
#[test]
fn matches_unitys_materials() {
    for (file, preset, cull) in [
        ("Body.mat", RenderingPreset::Cutout, 0.0),
        ("Hat.mat", RenderingPreset::Opaque, 2.0),
        ("Glasses.mat", RenderingPreset::Fade, 2.0),
    ] {
        let unity = material_doc(&reference(file));
        let ours = material_doc(&plain("X", preset, cull == 0.0).to_yaml(|_| None));
        for key in [
            "serializedVersion",
            "m_Shader",
            "m_LightmapFlags",
            "m_CustomRenderQueue",
            "stringTagMap",
            "m_InvalidKeywords",
            "disabledShaderPasses",
        ] {
            assert_eq!(ours[key], unity[key], "{file} {key}");
        }
        assert_eq!(
            ours["m_SavedProperties"]["serializedVersion"],
            unity["m_SavedProperties"]["serializedVersion"]
        );
        let (theirs, mine) = (floats(&unity), floats(&ours));
        for (k, v) in &mine {
            if file == "Body.mat" && k == "_Cutoff" {
                continue; // the reference set its own cutoff (0.3)
            }
            assert_eq!(theirs.get(k), Some(v), "{file} {k}");
        }
        assert_eq!(mine["_Cull"], cull);
    }
    // Body: emission on -> `_EMISSION`, as Unity wrote it
    let body = material_doc(&reference("Body.mat"));
    assert_eq!(floats(&body)["_EnableEmission"], 1.0);
    assert!(keywords(&body).contains(&"_EMISSION".to_owned()));
}

#[test]
fn meta_matches_unitys() {
    let text = reference("Body.mat.meta");
    let guid = text.lines().nth(1).unwrap().strip_prefix("guid: ").unwrap();
    let Meta::Importer(body) = material_meta() else {
        panic!()
    };
    assert_eq!(text, format!("fileFormatVersion: 2\nguid: {guid}\n{body}"));
}

#[test]
fn writes_textures_sections_and_keywords() {
    let guid = UnityGuid::for_avatar_asset("A", "Textures/x.png");
    let mut m = plain("Body", RenderingPreset::Cutout, false);
    for (s, f) in [
        (Slot::BaseColor, "Body_BaseColor.png"),
        (Slot::Normal, "Body_Normal.png"),
        (Slot::Metallic, "Body_PoiyomiPacked.png"),
        (Slot::Emission, "Body_Emission.png"),
        (Slot::Occlusion, "Body_Occlusion.png"),
        (Slot::Height, "Body_Height.png"),
        (Slot::OutlineMask, "Body_OutlineMask.png"),
    ] {
        m.slots.insert(s, f.into());
    }
    let text = m.to_yaml(|f| (f != "Body_Height.png").then_some(guid));
    let body = material_doc(&text);
    assert_eq!(body["m_Name"].as_str(), Some("Body"));
    let tex = named(&body["m_SavedProperties"]["m_TexEnvs"]);
    assert_eq!(
        tex.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "_BumpMap",
            "_EmissionMap",
            "_LightingAOMaps",
            "_MainTex",
            "_MochieMetallicMaps",
            "_OutlineMask"
        ]
    );
    let t = &tex["_MainTex"]["m_Texture"];
    assert_eq!(t["fileID"].as_i64(), Some(TEXTURE_FILE_ID));
    assert_eq!(t["guid"].as_str(), Some(guid.to_string().as_str()));
    assert_eq!(t["type"].as_i64(), Some(3));
    let f = floats(&body);
    for (k, v) in [
        ("_Mode", 1.0),
        ("_Cutoff", 0.5),
        ("_Cull", 2.0),
        ("_MochieBRDF", 1.0),
        ("_MochieMetallicMultiplier", 1.0),
        ("_EnableEmission", 1.0),
        ("_EmissionStrength", 1.0),
        ("_PoiParallax", 1.0),
        ("_EnableOutlines", 1.0),
    ] {
        assert_eq!(f[k], v, "{k}");
    }
    assert_eq!(body["m_CustomRenderQueue"].as_i64(), Some(2450));
    assert_eq!(
        keywords(&body),
        [
            "MOCHIE_PBR",
            "POI_PARALLAX",
            "PROP_LIGHTINGAOMAPS",
            "_EMISSION"
        ]
    );
    // a plain material: no textures, no keywords
    let p = material_doc(&plain("P", RenderingPreset::Opaque, true).to_yaml(|_| None));
    assert!(keywords(&p).is_empty());
    assert!(named(&p["m_SavedProperties"]["m_TexEnvs"]).is_empty());
    // a name YAML would misread is quoted
    let q = material_doc(&plain("yes: no", RenderingPreset::Opaque, true).to_yaml(|_| None));
    assert_eq!(q["m_Name"].as_str(), Some("yes: no"));
}

#[test]
fn presets_from_blender() {
    use RenderMethod::*;
    assert_eq!(preset_for(Blended, false), RenderingPreset::Opaque);
    assert_eq!(preset_for(Dithered, false), RenderingPreset::Opaque);
    assert_eq!(preset_for(Dithered, true), RenderingPreset::Cutout);
    assert_eq!(preset_for(Unknown, true), RenderingPreset::Cutout);
    assert_eq!(preset_for(Clip, true), RenderingPreset::Cutout);
    assert_eq!(preset_for(Blended, true), RenderingPreset::Fade);
    assert_eq!(preset_for(Blend, true), RenderingPreset::Fade);
}

fn mesh(name: &str, materials: &[&str], keys: &[&str], uv_layers: &[&str]) -> Mesh {
    Mesh {
        name: name.into(),
        parent: None,
        hidden: false,
        material_slots: materials.iter().map(|m| Some((*m).to_owned())).collect(),
        shape_keys: keys
            .iter()
            .map(|k| ShapeKey {
                name: (*k).into(),
                separator: false,
                section: None,
                moves_vertices: true,
            })
            .collect(),
        uv_layers: uv_layers.iter().map(|l| (*l).to_owned()).collect(),
        vertices: 10,
        triangles: 10,
    }
}

fn material(name: &str, double_sided: bool, render_method: RenderMethod) -> Material {
    Material {
        name: name.into(),
        double_sided,
        render_method,
    }
}

fn derived(meshes: Vec<Mesh>, materials: Vec<Material>) -> DerivedData {
    DerivedData {
        model: Some(ModelData {
            kind: ModelKind::Blend,
            armature: None,
            meshes,
            materials,
            skipped_objects: Vec::new(),
            collections: Vec::new(),
        }),
        ..Default::default()
    }
}

fn output(dir: &Path, name: &str, layout: Layout, alpha_used: bool) -> OutputFile {
    OutputFile {
        file_name: name.into(),
        path: dir.join(name),
        layout,
        width: 4,
        height: 4,
        channels: 4,
        bit_depth: 8,
        alpha_used,
    }
}

/// Slot, file, layout, alpha used.
type SlotFile<'a> = (Slot, &'a str, Layout, bool);

fn repack(dir: &Path, materials: &[(&str, &[SlotFile<'_>])]) -> Repack {
    let mut r = Repack {
        dir: dir.to_owned(),
        ..Default::default()
    };
    for (m, slots) in materials {
        let mut t = MaterialTextures {
            material: (*m).into(),
            shader: Shader::Poiyomi,
            slots: BTreeMap::new(),
        };
        for (slot, file, layout, alpha) in *slots {
            t.slots.insert(*slot, (*file).into());
            if r.file(file).is_none() {
                r.files.push(output(dir, file, *layout, *alpha));
            }
        }
        r.materials.push(t);
    }
    r
}

#[test]
fn picks_materials_and_presets() {
    let d = derived(
        vec![
            mesh("Body", &["Skin", "Cloth"], &[], &[]),
            mesh("Hair", &["Hair"], &[], &[]),
            mesh("Excluded", &["Unused"], &[], &[]),
        ],
        vec![
            material("Skin", false, RenderMethod::Dithered),
            material("Cloth", true, RenderMethod::Dithered),
            material("Hair", false, RenderMethod::Blended),
            material("Unused", false, RenderMethod::Dithered),
            material("Swap", false, RenderMethod::Dithered),
        ],
    );
    let mut config = AvatarConfig {
        excluded_meshes: vec!["Excluded".into()],
        ..Default::default()
    };
    config.toggles.push(Toggle {
        label: "Swap".into(),
        menu: String::new(),
        default_on: false,
        exclusive_group: String::new(),
        options: Vec::new(),
        start_option: 0,
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![ToggleAction::Material {
            mesh: "Body".into(),
            slot: 0,
            material: "Swap".into(),
        }],
    });
    let dir = Path::new("/nowhere");
    let r = repack(
        dir,
        &[
            (
                "Cloth",
                &[(
                    Slot::BaseColor,
                    "Cloth_BaseColor.png",
                    Layout::BaseColor,
                    true,
                )],
            ),
            (
                "Hair",
                &[(
                    Slot::BaseColor,
                    "Hair_BaseColor.png",
                    Layout::BaseColor,
                    true,
                )],
            ),
            (
                "Skin",
                &[(
                    Slot::BaseColor,
                    "Skin_BaseColor.png",
                    Layout::BaseColor,
                    false,
                )],
            ),
        ],
    );
    let (ms, warnings) = materials(&d, &config, &r);
    assert!(warnings.is_empty());
    let by: BTreeMap<&str, &PoiyomiMaterial> = ms.iter().map(|m| (m.name.as_str(), m)).collect();
    assert_eq!(
        ms.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
        ["Skin", "Cloth", "Hair", "Swap"]
    );
    assert_eq!(by["Skin"].preset, RenderingPreset::Opaque);
    assert_eq!(by["Cloth"].preset, RenderingPreset::Cutout);
    assert!(by["Cloth"].double_sided);
    assert_eq!(by["Hair"].preset, RenderingPreset::Fade);
    assert!(by["Swap"].slots.is_empty());
    // Unity off: nothing
    config.targets = crate::config::Targets::only(Platform::Resonite);
    assert!(materials(&d, &config, &r).0.is_empty());
}

#[test]
fn unique_file_names() {
    let d = derived(
        vec![mesh("M", &["Body", "body", "a/b", ""], &[], &[])],
        vec![
            material("Body", false, RenderMethod::Unknown),
            material("body", false, RenderMethod::Unknown),
            material("a/b", false, RenderMethod::Unknown),
            material("", false, RenderMethod::Unknown),
        ],
    );
    let (ms, _) = materials(&d, &AvatarConfig::default(), &Repack::default());
    let stems: Vec<_> = ms.iter().map(|m| m.file_stem.as_str()).collect();
    assert_eq!(stems[0], "Body");
    assert_eq!(stems[1], "body_2");
    assert!(!stems[2].contains('/'));
    assert_eq!(stems[3], "Material");
}

fn key_toggle(mesh: &str, key: &str, t: ShapeKeyToggle) -> ShapeKeyConfig {
    ShapeKeyConfig {
        default_value: 0.0,
        mesh: mesh.into(),
        key: key.into(),
        purpose: ShapeKeyPurpose::Toggle(t),
    }
}

#[test]
fn tile_discard_settings() {
    let d = derived(
        vec![
            mesh(
                "Body",
                &["Skin"],
                &["Sock_off", "Shoe_hide", "Belt"],
                &["UVMap"],
            ),
            mesh("Coat", &["Cloth"], &["Sleeve"], &["UVMap", "UV2"]),
            mesh("Pants", &["Cloth"], &["Leg"], &["UVMap"]),
        ],
        vec![
            material("Skin", false, RenderMethod::Unknown),
            material("Cloth", false, RenderMethod::Unknown),
        ],
    );
    let discard = |off_value: f32| ShapeKeyToggle {
        off_value,
        on_value: if off_value > 0.0 { 0.0 } else { 1.0 },
        uv_discard: true,
        ..Default::default()
    };
    let config = AvatarConfig {
        shape_keys: vec![
            key_toggle("Body", "Sock_off", discard(1.0)), // hidden while off: tile 1 at rest
            key_toggle("Body", "Shoe_hide", discard(0.0)), // tile 2, shown at rest
            key_toggle(
                "Body",
                "Belt",
                ShapeKeyToggle {
                    unity: false, // left out of Unity, starts on at 1: stays hidden
                    default_on: true,
                    ..discard(0.0)
                },
            ),
            key_toggle("Coat", "Sleeve", discard(0.0)),
            key_toggle("Pants", "Leg", discard(0.0)),
        ],
        ..Default::default()
    };
    let (ms, warnings) = materials(&d, &config, &Repack::default());
    let skin = ms.iter().find(|m| m.name == "Skin").unwrap();
    let dd = skin.discard.as_ref().unwrap();
    assert_eq!(dd.uv_channel, 1);
    assert_eq!(
        dd.discarded.iter().copied().collect::<Vec<_>>(),
        [(0, 1), (0, 3)]
    );
    let f = skin.floats();
    assert_eq!(f["_EnableUDIMDiscardOptions"], 1.0);
    assert_eq!(f["_UDIMDiscardUV"], 1.0);
    assert_eq!(f["_UDIMDiscardRow0_1"], 1.0);
    assert!(!f.contains_key("_UDIMDiscardRow0_2"));
    assert!(skin.keywords().contains("POI_UDIMDISCARD"));
    // the built toggles animate Sock_off (tile 1) and Shoe_hide (tile 2); Belt is left out of Unity
    assert_eq!(
        dd.animated.iter().copied().collect::<Vec<_>>(),
        [(0, 1), (0, 2)]
    );
    let yaml = skin.to_yaml(|_| None);
    assert!(yaml.contains(
        "  stringTagMap:
    RenderType: Opaque
    _UDIMDiscardRow0_1Animated: 1
    _UDIMDiscardRow0_2Animated: 1
  disabledShaderPasses"
    ));
    // Coat (channel 2) and Pants (channel 1) share Cloth: the first wins, with a warning
    let cloth = ms.iter().find(|m| m.name == "Cloth").unwrap();
    assert_eq!(cloth.discard.as_ref().unwrap().uv_channel, 2);
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].code, codes::DISCARD_SHARED);
    assert_eq!(warnings[0].args["meshes"], "Coat, Pants");
}

#[test]
fn adds_textures_and_materials_to_the_package() {
    let dir = tempfile::tempdir().unwrap();
    let d = derived(
        vec![mesh("Body", &["Body"], &[], &[])],
        vec![material("Body", true, RenderMethod::Dithered)],
    );
    let r = repack(
        dir.path(),
        &[(
            "Body",
            &[
                (
                    Slot::BaseColor,
                    "Body_BaseColor.png",
                    Layout::BaseColor,
                    true,
                ),
                (Slot::Normal, "Body_Normal.png", Layout::Normal, false),
            ],
        )],
    );
    for f in &r.files {
        std::fs::write(&f.path, f.file_name.as_bytes()).unwrap();
    }
    let config = AvatarConfig {
        name: "Avatar".into(),
        ..Default::default()
    };
    let mut pkg = AvatarPackage::new("Avatar");
    let out = add_to_package(&mut pkg, &d, &config, &r).unwrap();
    let entries = pkg.entries().unwrap();
    let get = |rel: &str| {
        let path = pkg.unity_path(rel).unwrap();
        entries.iter().find(|e| e.pathname == path).unwrap()
    };
    let mat = get("Materials/Body.mat");
    assert_eq!(mat.guid, out.guids["Body"]);
    assert!(mat.meta.contains("NativeFormatImporter:"));
    let base = get("Textures/Body_BaseColor.png");
    assert_eq!(base.asset.as_deref(), Some(&b"Body_BaseColor.png"[..]));
    assert!(base.meta.contains("alphaIsTransparency: 1"));
    assert!(base.meta.contains("sRGBTexture: 1"));
    let normal = get("Textures/Body_Normal.png");
    assert!(normal.meta.contains("textureType: 1"));
    let text = String::from_utf8(mat.asset.clone().unwrap()).unwrap();
    let body = material_doc(&text);
    let tex = named(&body["m_SavedProperties"]["m_TexEnvs"]);
    assert_eq!(
        tex["_MainTex"]["m_Texture"]["guid"].as_str(),
        Some(base.guid.to_string().as_str())
    );
    assert_eq!(
        tex["_BumpMap"]["m_Texture"]["guid"].as_str(),
        Some(normal.guid.to_string().as_str())
    );
    assert_eq!(floats(&body)["_Mode"], 1.0);
    assert_eq!(floats(&body)["_Cull"], 0.0);

    // no Android override without a Quest variant; with one every texture gets it
    assert!(!base.meta.contains("buildTarget: Android"));
    let mut quest = config.clone();
    quest.variants.push(crate::config::Variant {
        name: "Quest".into(),
        removed: Default::default(),
        toggle_defaults: Default::default(),
        unity: true,
        resonite: false,
        quest: true,
    });
    let mut qpkg = AvatarPackage::new("Avatar");
    add_to_package(&mut qpkg, &d, &quest, &r).unwrap();
    let qentries = qpkg.entries().unwrap();
    let textures: Vec<_> = qentries
        .iter()
        .filter(|e| e.pathname.ends_with(".png"))
        .collect();
    assert_eq!(textures.len(), 2);
    for t in textures {
        assert!(
            t.meta
                .contains("buildTarget: Android\n    maxTextureSize: 1024")
        );
        assert!(t.meta.contains("overridden: 1"));
    }

    // a texture that is gone is an error, not a silent hole
    std::fs::remove_file(dir.path().join("Body_Normal.png")).unwrap();
    let mut pkg = AvatarPackage::new("Avatar");
    assert!(matches!(
        add_to_package(&mut pkg, &d, &config, &r),
        Err(MaterialError::Read { .. })
    ));
}
