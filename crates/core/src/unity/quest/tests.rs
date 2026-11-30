//! The Quest (Toon Standard) materials: what carries over from the Poiyomi materials, the file Unity reads, and
//! the package entries.

use std::collections::BTreeMap;

use yaml_rust2::Yaml;

use super::*;
use crate::config::Variant;
use crate::unity::poiyomi::PoiyomiMaterial;
use crate::unity::project::yaml::UnityFile;

/// The properties of `ToonStandard.shader` (VRChat Base SDK 3.10.6) the writer uses, with their kind. ShaderLab's
/// `Int` is a float property (`m_Floats`); a value in `m_Ints` was ignored by Unity (Android import check).
const SHADER_PROPERTIES: &[(&str, &str)] = &[
    ("_Culling", "Int"),
    ("_MainTex", "2D"),
    ("_Ramp", "2D"),
    ("_BumpMap", "2D"),
    ("_MetallicMap", "2D"),
    ("_MetallicMapChannel", "Int"),
    ("_MetallicStrength", "Range"),
    ("_GlossMap", "2D"),
    ("_GlossMapChannel", "Int"),
    ("_GlossStrength", "Range"),
    ("_EmissionMap", "2D"),
    ("_EmissionColor", "Color"),
    ("_OcclusionMap", "2D"),
    ("_OcclusionMapChannel", "Int"),
];

/// The shader's local `shader_feature` keywords.
const SHADER_KEYWORDS: &[&str] = &[
    "USE_SPECULAR",
    "USE_MATCAP",
    "USE_DETAIL_MAPS",
    "USE_NORMAL_MAPS",
    "USE_OCCLUSION_MAP",
    "USE_AUDIOLINK",
];

fn poiyomi(name: &str, preset: RenderingPreset, slots: &[Slot]) -> PoiyomiMaterial {
    PoiyomiMaterial {
        name: name.into(),
        file_stem: format!("{name}_file"),
        preset,
        double_sided: false,
        slots: slots
            .iter()
            .map(|s| (*s, format!("{name}_{s:?}.png")))
            .collect(),
        discard: None,
    }
}

fn guid(n: u8) -> UnityGuid {
    UnityGuid::from_bytes([0xa0 + n; 16])
}

fn doc(text: &str) -> Yaml {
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

fn number(y: &Yaml) -> f64 {
    match y {
        Yaml::Integer(i) => *i as f64,
        Yaml::Real(r) => r.parse().unwrap(),
        _ => panic!("{y:?}"),
    }
}

#[test]
fn carries_over_the_maps_toon_standard_has() {
    let all = [
        Slot::BaseColor,
        Slot::Normal,
        Slot::Metallic,
        Slot::Emission,
        Slot::Occlusion,
        Slot::Height,
        Slot::OutlineMask,
    ];
    let (q, w) = QuestMaterial::from_poiyomi(&poiyomi("Body", RenderingPreset::Cutout, &all));
    assert_eq!(q.name, "Body");
    assert_eq!(q.file_stem, "Body_file");
    assert_eq!(q.path(), "Materials/Quest/Body_file.mat");
    assert_eq!(
        q.slots.keys().copied().collect::<Vec<_>>(),
        [
            Slot::BaseColor,
            Slot::Normal,
            Slot::Metallic,
            Slot::Emission,
            Slot::Occlusion
        ]
    );
    // the same files as the Poiyomi material
    assert_eq!(q.slots[&Slot::Normal], "Body_Normal.png");
    let codes: Vec<&str> = w.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(codes, [codes::TRANSPARENCY, codes::MAPS_DROPPED]);
    assert_eq!(w[0].severity, Severity::Warning);
    assert_eq!(w[1].severity, Severity::Info);
    assert_eq!(w[1].args["maps"], "height, outline mask");
    assert!(carries_over(Slot::Emission) && !carries_over(Slot::Height));

    // an opaque material with only a base colour loses nothing
    let (_, w) =
        QuestMaterial::from_poiyomi(&poiyomi("Hat", RenderingPreset::Opaque, &[Slot::BaseColor]));
    assert!(w.is_empty());
}

#[test]
fn writes_toon_standard() {
    let all = [
        Slot::BaseColor,
        Slot::Normal,
        Slot::Metallic,
        Slot::Emission,
        Slot::Occlusion,
    ];
    let (mut q, _) = QuestMaterial::from_poiyomi(&poiyomi("Body", RenderingPreset::Opaque, &all));
    q.double_sided = true;
    let files: BTreeMap<String, UnityGuid> = q
        .slots
        .values()
        .enumerate()
        .map(|(i, f)| (f.clone(), guid(20 + i as u8)))
        .collect();
    let text = q.to_yaml(|f| files.get(f).copied());
    let body = doc(&text);
    assert_eq!(body["m_Name"].as_str(), Some("Body_file"));
    assert_eq!(body["m_Shader"]["guid"].as_str(), Some(SHADER_GUID));
    assert_eq!(body["m_Shader"]["fileID"].as_i64(), Some(SHADER_FILE_ID));
    assert_eq!(body["m_EnableInstancingVariants"].as_i64(), Some(1));
    let keywords: Vec<&str> = body["m_ValidKeywords"]
        .as_vec()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    assert_eq!(
        keywords,
        ["USE_NORMAL_MAPS", "USE_OCCLUSION_MAP", "USE_SPECULAR"]
    );
    for k in &keywords {
        assert!(SHADER_KEYWORDS.contains(k), "{k}");
    }

    let props = &body["m_SavedProperties"];
    let tex = named(&props["m_TexEnvs"]);
    let tex_guid = |p: &str| tex[p]["m_Texture"]["guid"].as_str().unwrap().to_owned();
    assert_eq!(
        tex_guid("_MainTex"),
        files["Body_BaseColor.png"].to_string()
    );
    assert_eq!(tex_guid("_BumpMap"), files["Body_Normal.png"].to_string());
    assert_eq!(
        tex_guid("_MetallicMap"),
        files["Body_Metallic.png"].to_string()
    );
    // the packed map's G channel is the smoothness
    assert_eq!(
        tex_guid("_GlossMap"),
        files["Body_Metallic.png"].to_string()
    );
    assert_eq!(
        tex_guid("_EmissionMap"),
        files["Body_Emission.png"].to_string()
    );
    assert_eq!(
        tex_guid("_OcclusionMap"),
        files["Body_Occlusion.png"].to_string()
    );
    assert_eq!(tex_guid("_Ramp"), RAMP_GUID);
    assert_eq!(
        tex["_Ramp"]["m_Texture"]["fileID"].as_i64(),
        Some(TEXTURE_FILE_ID)
    );

    assert!(props["m_Ints"].as_vec().unwrap().is_empty());
    let floats = named(&props["m_Floats"]);
    assert_eq!(number(&floats["_Culling"]), 0.0);
    assert_eq!(number(&floats["_MetallicMapChannel"]), 0.0);
    assert_eq!(number(&floats["_GlossMapChannel"]), 1.0);
    assert_eq!(number(&floats["_OcclusionMapChannel"]), 0.0);
    assert_eq!(number(&floats["_MetallicStrength"]), 1.0);
    assert_eq!(number(&floats["_GlossStrength"]), 1.0);
    let colors = named(&props["m_Colors"]);
    for c in ["r", "g", "b", "a"] {
        assert_eq!(number(&colors["_EmissionColor"][c]), 1.0);
    }

    // every property written is the shader's, in the list of its kind
    let kind = |p: &str| {
        SHADER_PROPERTIES
            .iter()
            .find(|(n, _)| *n == p)
            .map(|(_, k)| *k)
    };
    for p in tex.keys() {
        assert_eq!(kind(p), Some("2D"), "{p}");
    }
    for p in floats.keys() {
        assert!(matches!(kind(p), Some("Range" | "Int")), "{p}");
    }
    for p in colors.keys() {
        assert_eq!(kind(p), Some("Color"), "{p}");
    }

    // a plain material: culling, the ramp, nothing else
    let (q, _) =
        QuestMaterial::from_poiyomi(&poiyomi("Hat", RenderingPreset::Opaque, &[Slot::BaseColor]));
    let body = doc(&q.to_yaml(|_| None));
    let props = &body["m_SavedProperties"];
    assert_eq!(
        named(&props["m_TexEnvs"]).keys().collect::<Vec<_>>(),
        ["_Ramp"]
    );
    let floats = named(&props["m_Floats"]);
    assert_eq!(floats.keys().collect::<Vec<_>>(), ["_Culling"]);
    assert_eq!(number(&floats["_Culling"]), 2.0);
    assert!(props["m_Colors"].as_vec().unwrap().is_empty());
    assert!(body["m_ValidKeywords"].as_vec().unwrap().is_empty());
}

fn quest_config() -> AvatarConfig {
    AvatarConfig {
        name: "Avatar".into(),
        variants: vec![Variant {
            name: "Quest".into(),
            removed: Default::default(),
            toggle_defaults: BTreeMap::new(),
            unity: true,
            resonite: true,
            quest: true,
        }],
        ..AvatarConfig::default()
    }
}

#[test]
fn only_with_a_quest_variant_built_for_unity() {
    let p = [poiyomi("Body", RenderingPreset::Opaque, &[Slot::BaseColor])];
    assert!(materials(&AvatarConfig::default(), &p).0.is_empty());
    let mut c = quest_config();
    assert_eq!(materials(&c, &p).0.len(), 1);
    c.variants[0].unity = false;
    assert!(materials(&c, &p).0.is_empty());
}

#[test]
fn adds_the_materials_next_to_the_poiyomi_ones() {
    let config = quest_config();
    let body = poiyomi("Body", RenderingPreset::Opaque, &[Slot::BaseColor]);
    let poi = UnityMaterials {
        materials: vec![body],
        guids: BTreeMap::from([("Body".to_owned(), guid(3))]),
        textures: BTreeMap::from([("Body_BaseColor.png".to_owned(), guid(4))]),
        warnings: vec![],
    };
    let mut pkg = AvatarPackage::new("Avatar");
    let out = add_to_package(&mut pkg, &config, &poi).unwrap();
    let entries = pkg.entries().unwrap();
    let path = pkg.unity_path("Materials/Quest/Body_file.mat").unwrap();
    let e = entries.iter().find(|e| e.pathname == path).unwrap();
    assert_eq!(out.guids["Body"], e.guid);
    assert_ne!(out.guids["Body"], guid(3));
    assert!(e.meta.contains("NativeFormatImporter:"));
    let text = String::from_utf8(e.asset.clone().unwrap()).unwrap();
    let body = doc(&text);
    let tex = named(&body["m_SavedProperties"]["m_TexEnvs"]);
    assert_eq!(
        tex["_MainTex"]["m_Texture"]["guid"].as_str(),
        Some(guid(4).to_string().as_str())
    );
}
