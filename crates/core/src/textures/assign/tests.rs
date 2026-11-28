use std::collections::BTreeMap;

use super::*;
use crate::config::{TextureAssignment, TextureConfig};
use crate::derived::{
    ImageFormat, Material, Mesh, ModelData, ModelKind, PainterChannel, PresetMapUse, RenderMethod,
    TextureFile, TextureImage, TextureMap, TextureRole::*, TextureSetSource, UnityAvatar,
    UnityMaterialRemap, UnityProjectData, UnityRendererSlot, UnityTexture,
};

fn image(path: &str) -> TextureImage {
    TextureImage {
        path: path.into(),
        format: ImageFormat::Png,
        width: 4,
        height: 4,
        bit_depth: 8,
        color_space: Default::default(),
        has_content: true,
        alpha_used: false,
        values_above_one: false,
    }
}

fn map(role: Option<TextureRole>, path: &str) -> TextureMap {
    TextureMap {
        role,
        channel: String::new(),
        image: image(path),
    }
}

/// A loose-file set `name` with base colour and normal maps under `/t/`.
fn file_set(name: &str) -> TextureSet {
    TextureSet {
        name: name.into(),
        source: TextureSetSource::Files,
        resolution: 0,
        channels: Vec::new(),
        maps: vec![
            map(Some(BaseColor), &format!("/t/{name}_BaseColor.png")),
            map(Some(Normal), &format!("/t/{name}_Normal.png")),
        ],
    }
}

fn mesh(name: &str, slots: &[&str]) -> Mesh {
    Mesh {
        name: name.into(),
        parent: None,
        hidden: false,
        material_slots: slots.iter().map(|s| Some((*s).to_owned())).collect(),
        shape_keys: Vec::new(),
        uv_layers: Vec::new(),
        vertices: 0,
        triangles: 0,
    }
}

fn derived(meshes: Vec<Mesh>, sets: Vec<TextureSet>) -> DerivedData {
    let mut materials: Vec<Material> = Vec::new();
    for m in &meshes {
        for s in m.material_slots.iter().flatten() {
            if !materials.iter().any(|x| &x.name == s) {
                materials.push(Material {
                    name: s.clone(),
                    double_sided: false,
                    render_method: RenderMethod::Unknown,
                });
            }
        }
    }
    DerivedData {
        model: Some(ModelData {
            kind: ModelKind::Blend,
            armature: None,
            meshes,
            materials,
            skipped_objects: Vec::new(),
        }),
        texture_sets: sets,
        ..Default::default()
    }
}

fn of<'a>(r: &'a Assignment, material: &str) -> &'a MaterialAssignment {
    r.assignments
        .iter()
        .find(|a| a.material == material)
        .unwrap_or_else(|| panic!("no assignment for {material}"))
}

fn codes_of(r: &Assignment) -> Vec<&str> {
    r.warnings.iter().map(|w| w.code.as_str()).collect()
}

#[test]
fn name_keys() {
    let k = |s| name_key(s, true).join(" ");
    assert_eq!(k("M_Body"), "body");
    assert_eq!(k("Body_mat.001"), "body 001");
    assert_eq!(k("T_Body_Tex"), "body");
    assert_eq!(k("BodySkin"), "body skin");
    assert_eq!(k("Outfit2"), "outfit 2");
    assert_eq!(k("mat"), "mat");
    assert_eq!(k("Tail"), "tail");
    assert_eq!(name_key("Body.001", false), ["body"]);
    assert_eq!(k("髪"), "髪");
}

#[test]
fn name_scores() {
    let s = |a, b| name_score(a, b).0;
    assert_eq!(s("Body", "Body"), 1.0);
    assert_eq!(s("Body", "body"), 0.95);
    assert_eq!(s("M_Body", "Body"), 0.85);
    assert_eq!(s("Body_mat", "body"), 0.85);
    assert_eq!(s("Body.001", "Body"), 0.7);
    assert_eq!(s("Outfit_1", "Outfit_2"), 0.7);
    assert_eq!(s("Avatar_Body", "Body"), 0.6);
    assert_eq!(s("BodySkin", "Skin"), 0.6);
    assert_eq!(s("Body", "Hair"), 0.0);
    assert_eq!(s("Eye", "Eyes"), 0.0);
    // the shorter needs three letters
    assert_eq!(s("A_Body", "A"), 0.0);
    assert_eq!(name_score("Body", "body").1, MatchSource::MaterialName);
    assert_eq!(name_score("M_Body", "Body").1, MatchSource::SimilarName);
}

#[test]
fn matches_by_material_name_variations() {
    let d = derived(
        vec![mesh(
            "Avatar",
            &[
                "Body",
                "hair",
                "M_Face",
                "Outfit.001",
                "Avatar_Shoes",
                "Eyes",
            ],
        )],
        vec![
            file_set("Body"),
            file_set("Hair"),
            file_set("Face"),
            file_set("Outfit"),
            file_set("T_Shoes"),
        ],
    );
    let r = assign(&d, &TextureConfig::default());
    let check = |m, set: &str, how, conf: f32| {
        let a = of(&r, m);
        assert_eq!(a.texture_set.as_deref(), Some(set), "{m}");
        assert_eq!(a.matched_by, how, "{m}");
        assert!((a.confidence - conf).abs() < 1e-6, "{m}: {}", a.confidence);
        assert_eq!(a.maps[&BaseColor], format!("/t/{set}_BaseColor.png"));
        assert_eq!(a.maps.len(), 2);
    };
    check("Body", "Body", MatchSource::MaterialName, 1.0);
    check("hair", "Hair", MatchSource::MaterialName, 0.95);
    check("M_Face", "Face", MatchSource::SimilarName, 0.85);
    check("Outfit.001", "Outfit", MatchSource::SimilarName, 0.7);
    check("Avatar_Shoes", "T_Shoes", MatchSource::SimilarName, 0.6);
    let eyes = of(&r, "Eyes");
    assert_eq!(eyes.matched_by, MatchSource::None);
    assert!(eyes.maps.is_empty());
    let w = r
        .warnings
        .iter()
        .find(|w| w.code == codes::MATERIAL_NO_TEXTURES)
        .unwrap();
    assert_eq!(w.args["material"], "Eyes");
    assert_eq!(w.severity, Severity::Warning);
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
}

#[test]
fn exact_number_beats_a_copy() {
    let d = derived(
        vec![mesh("A", &["Outfit_1", "Outfit_2"])],
        vec![file_set("Outfit_2"), file_set("Outfit_1")],
    );
    let r = assign(&d, &TextureConfig::default());
    assert_eq!(of(&r, "Outfit_1").texture_set.as_deref(), Some("Outfit_1"));
    assert_eq!(of(&r, "Outfit_2").texture_set.as_deref(), Some("Outfit_2"));
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

#[test]
fn one_set_can_feed_several_materials() {
    let d = derived(
        vec![mesh("A", &["Body", "Body.001"])],
        vec![file_set("Body")],
    );
    let r = assign(&d, &TextureConfig::default());
    assert_eq!(of(&r, "Body").confidence, 1.0);
    assert_eq!(of(&r, "Body.001").texture_set.as_deref(), Some("Body"));
}

#[test]
fn matches_by_mesh_name_when_the_mesh_has_one_material() {
    let d = derived(
        vec![
            mesh("Hair", &["Material.003"]),
            mesh("Body", &["Skin", "Cloth"]),
        ],
        vec![file_set("Hair"), file_set("Body")],
    );
    let r = assign(&d, &TextureConfig::default());
    let a = of(&r, "Material.003");
    assert_eq!(a.texture_set.as_deref(), Some("Hair"));
    assert_eq!(a.matched_by, MatchSource::MeshName);
    assert!((a.confidence - 0.8).abs() < 1e-6);
    // a mesh with several materials says nothing about which one
    assert_eq!(of(&r, "Skin").matched_by, MatchSource::None);
    assert!(codes_of(&r).contains(&codes::SET_UNUSED));
}

#[test]
fn ambiguous_sets_are_reported() {
    let mut painter = file_set("Body");
    painter.source = TextureSetSource::Painter {
        spp: "/p/a.spp".into(),
        export_preset: None,
        export_preset_installed: false,
    };
    painter
        .maps
        .push(map(Some(Emission), "/p/Body/Emission.png"));
    for m in &mut painter.maps[..2] {
        m.image.path = m.image.path.replace("/t/", "/p/");
    }
    let d = derived(vec![mesh("A", &["Body"])], vec![file_set("body"), painter]);
    let r = assign(&d, &TextureConfig::default());
    let a = of(&r, "Body");
    // the exact name wins over "body"
    assert!(a.maps[&BaseColor].starts_with("/p/"));
    assert_eq!(a.confidence, 1.0);

    let d = derived(
        vec![mesh("A", &["Body"])],
        vec![file_set("M_Body"), file_set("Body_mat")],
    );
    let r = assign(&d, &TextureConfig::default());
    let a = of(&r, "Body");
    assert_eq!(a.texture_set.as_deref(), Some("M_Body"));
    assert!((a.confidence - 0.85 * 0.75).abs() < 1e-6);
    assert!(codes_of(&r).contains(&codes::AMBIGUOUS));
    assert!(codes_of(&r).contains(&codes::SET_UNUSED));
}

#[test]
fn loose_files_fill_empty_roles() {
    let mut d = derived(vec![mesh("A", &["Body", "Hair"])], vec![file_set("Body")]);
    d.texture_files = vec![
        TextureFile {
            role: Some(Emission),
            image: image("/t/M_Body_Emission.png"),
        },
        // the set already has a normal map
        TextureFile {
            role: Some(Normal),
            image: image("/t/x/Body_Normal.png"),
        },
        TextureFile {
            role: Some(BaseColor),
            image: image("/t/Hair/BaseColor.png"),
        },
        TextureFile {
            role: Some(BaseColor),
            image: image("/t/Unrelated_BaseColor.png"),
        },
    ];
    let r = assign(&d, &TextureConfig::default());
    let body = of(&r, "Body");
    assert_eq!(body.maps[&Emission], "/t/M_Body_Emission.png");
    assert_eq!(body.maps[&Normal], "/t/Body_Normal.png");
    assert_eq!(body.matched_by, MatchSource::MaterialName);
    let hair = of(&r, "Hair");
    assert_eq!(hair.maps[&BaseColor], "/t/Hair/BaseColor.png");
    assert_eq!(hair.texture_set, None);
    assert_eq!(hair.matched_by, MatchSource::MaterialName);
    let unused: Vec<&str> = r
        .warnings
        .iter()
        .filter(|w| w.code == codes::FILE_UNUSED)
        .map(|w| w.args["file"].as_str())
        .collect();
    assert_eq!(unused, ["Body_Normal.png", "Unrelated_BaseColor.png"]);
}

#[test]
fn files_already_warned_about_are_not_warned_again() {
    let mut d = derived(vec![mesh("A", &["Body"])], Vec::new());
    d.texture_files = vec![TextureFile {
        role: None,
        image: image("/t/Weird.png"),
    }];
    d.warnings.push(Warning {
        severity: Severity::Warning,
        code: "warn-texture-unknown-role".into(),
        args: Default::default(),
        subject: Some(Subject::Texture {
            path: "/t/Weird.png".into(),
        }),
    });
    let r = assign(&d, &TextureConfig::default());
    assert_eq!(codes_of(&r), [codes::MATERIAL_NO_TEXTURES]);
}

#[test]
fn no_texture_inputs_is_only_info() {
    let d = derived(vec![mesh("A", &["Body"])], Vec::new());
    let r = assign(&d, &TextureConfig::default());
    assert_eq!(r.warnings.len(), 1);
    assert_eq!(r.warnings[0].severity, Severity::Info);
}

#[test]
fn empty_maps_are_not_assigned() {
    let mut set = file_set("Body");
    set.maps[1].image.has_content = false;
    let d = derived(vec![mesh("A", &["Body"])], vec![set]);
    let r = assign(&d, &TextureConfig::default());
    assert_eq!(of(&r, "Body").maps.keys().collect::<Vec<_>>(), [&BaseColor]);
}

fn with_unity(mut d: DerivedData, avatar: UnityAvatar) -> DerivedData {
    d.unity_project = Some(UnityProjectData {
        avatar: Some(avatar),
        ..Default::default()
    });
    d
}

fn unity_mat(guid: &str, name: &str, textures: &[(&str, &str)]) -> UnityMaterial {
    UnityMaterial {
        guid: guid.into(),
        name: name.into(),
        textures: textures
            .iter()
            .map(|(p, path)| {
                (
                    (*p).to_owned(),
                    UnityTexture {
                        guid: "t".into(),
                        path: Some((*path).to_owned()),
                    },
                )
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn unity_material_textures_are_found_by_file_name() {
    // the Unity material uses files whose names say nothing about the Blender material
    let mut d = derived(
        vec![mesh("Body", &["Material.001"])],
        vec![file_set("Skin"), file_set("Other")],
    );
    d.texture_files = vec![TextureFile {
        role: None,
        image: image("/t/glow.png"),
    }];
    let d = with_unity(
        d,
        UnityAvatar {
            materials: vec![unity_mat(
                "g1",
                "Skin Poiyomi",
                &[
                    ("_MainTex", "Assets/Tex/Skin_BaseColor.png"),
                    ("_EmissionMap", "Assets/Tex/glow.png"),
                    ("_SomethingElse", "Assets/Tex/Other_Normal.png"),
                ],
            )],
            renderer_slots: vec![UnityRendererSlot {
                renderer: Some("Body".into()),
                slot: 0,
                material: "g1".into(),
            }],
            ..Default::default()
        },
    );
    let r = assign(&d, &TextureConfig::default());
    let a = of(&r, "Material.001");
    assert_eq!(a.matched_by, MatchSource::UnityProject);
    assert_eq!(a.confidence, 1.0);
    assert_eq!(a.texture_set.as_deref(), Some("Skin"));
    assert_eq!(a.maps[&BaseColor], "/t/Skin_BaseColor.png");
    assert_eq!(a.maps[&Emission], "/t/glow.png");
    // filled from the set
    assert_eq!(a.maps[&Normal], "/t/Skin_Normal.png");
    assert_eq!(codes_of(&r), [codes::SET_UNUSED]);
}

#[test]
fn unity_material_name_helps_when_its_textures_are_not_given() {
    let d = with_unity(
        derived(vec![mesh("A", &["Material.001"])], vec![file_set("Skin")]),
        UnityAvatar {
            materials: vec![unity_mat(
                "g1",
                "Skin",
                &[("_MainTex", "Assets/Elsewhere/foo.png")],
            )],
            model_remaps: vec![UnityMaterialRemap {
                model: "Assets/a.fbx".into(),
                source: "Material.001".into(),
                material: "g1".into(),
            }],
            ..Default::default()
        },
    );
    let r = assign(&d, &TextureConfig::default());
    let a = of(&r, "Material.001");
    assert_eq!(a.texture_set.as_deref(), Some("Skin"));
    assert_eq!(a.matched_by, MatchSource::SimilarName);
    assert!((a.confidence - 0.9).abs() < 1e-6);
}

#[test]
fn user_overrides_win() {
    let mut d = derived(
        vec![mesh("A", &["Body", "Hair", "Face"])],
        vec![file_set("Body"), file_set("Hair"), file_set("Extra")],
    );
    d.texture_files = vec![TextureFile {
        role: Some(Emission),
        image: image("/t/glow_Emission.png"),
    }];
    let config = TextureConfig {
        assignments: BTreeMap::from([
            (
                "Body".to_owned(),
                TextureAssignment {
                    none: true,
                    ..Default::default()
                },
            ),
            (
                "Hair".to_owned(),
                TextureAssignment {
                    texture_set: "Extra".into(),
                    maps: BTreeMap::from([
                        (Emission, "/t/glow_Emission.png".to_owned()),
                        (Height, "/nowhere/h.png".to_owned()),
                    ]),
                    none: false,
                },
            ),
            (
                "Face".to_owned(),
                TextureAssignment {
                    texture_set: "Missing".into(),
                    ..Default::default()
                },
            ),
            ("Gone".to_owned(), TextureAssignment::default()),
        ]),
        ..Default::default()
    };
    let r = assign(&d, &config);
    let body = of(&r, "Body");
    assert!(body.maps.is_empty());
    assert_eq!(body.matched_by, MatchSource::User);
    let hair = of(&r, "Hair");
    assert_eq!(hair.texture_set.as_deref(), Some("Extra"));
    assert_eq!(hair.maps[&BaseColor], "/t/Extra_BaseColor.png");
    assert_eq!(hair.maps[&Emission], "/t/glow_Emission.png");
    assert!(!hair.maps.contains_key(&Height));
    assert_eq!(hair.matched_by, MatchSource::User);
    assert_eq!(hair.confidence, 1.0);
    let face = of(&r, "Face");
    assert_eq!(face.matched_by, MatchSource::None);
    let codes = codes_of(&r);
    for c in [
        codes::OVERRIDE_UNKNOWN_MATERIAL,
        codes::OVERRIDE_UNKNOWN_SET,
        codes::OVERRIDE_UNKNOWN_FILE,
        codes::MATERIAL_NO_TEXTURES,
    ] {
        assert!(codes.contains(&c), "{c}: {codes:?}");
    }
    // Body's and Hair's own sets are now unused; "Body" set only by the user's "none"
    let unused: Vec<&str> = r
        .warnings
        .iter()
        .filter(|w| w.code == codes::SET_UNUSED)
        .map(|w| w.args["set"].as_str())
        .collect();
    assert_eq!(unused, ["Body", "Hair"]);
}

#[test]
fn apply_replaces_earlier_results() {
    let mut d = derived(vec![mesh("A", &["Body"])], Vec::new());
    apply(&mut d, &TextureConfig::default());
    apply(&mut d, &TextureConfig::default());
    assert_eq!(d.assignments.len(), 1);
    assert_eq!(d.warnings.len(), 1);
}

fn painter_set(channels: Vec<PainterChannel>) -> TextureSet {
    let mut set = file_set("Body");
    set.source = TextureSetSource::Painter {
        spp: "/p/a.spp".into(),
        export_preset: Some("mine".into()),
        export_preset_installed: true,
    };
    for c in &channels {
        set.maps.push(TextureMap {
            role: None,
            channel: c.name.clone(),
            image: image(&format!("/p/Body/Channel_{}.png", c.name)),
        });
    }
    set.channels = channels;
    set
}

fn channel(name: &str, label: &str, preset: &[(&str, &str)]) -> PainterChannel {
    PainterChannel {
        name: name.into(),
        label: label.into(),
        format: "L8".into(),
        preset_maps: preset
            .iter()
            .map(|(f, d)| PresetMapUse {
                file_name: (*f).into(),
                dest_channels: (*d).into(),
            })
            .collect(),
    }
}

#[test]
fn painter_channel_roles_from_label_and_preset() {
    let mut sets = vec![painter_set(vec![
        channel("user0", "Outline Mask", &[]),
        channel("user1", "", &[("Resonite/$textureSet_ShadowRampMask", "L")]),
        // packed with other channels: says nothing
        channel("user2", "", &[("$textureSet_PoiyomiMasks", "R")]),
        channel("user3", "Glitter mask", &[]),
        // the set already has a normal-like role? emission is new, a second one is a duplicate
        channel("user4", "Glow", &[]),
        channel("user5", "emissive", &[]),
    ])];
    let warnings = resolve_channel_roles(&mut sets);
    let roles: Vec<Option<TextureRole>> = sets[0].maps[2..].iter().map(|m| m.role).collect();
    assert_eq!(
        roles,
        [
            Some(OutlineMask),
            Some(ShadowRampMask),
            None,
            None,
            Some(Emission),
            None
        ]
    );
    let w: Vec<(&str, &str)> = warnings
        .iter()
        .map(|w| (w.code.as_str(), w.args["channel"].as_str()))
        .collect();
    assert_eq!(
        w,
        [
            (codes::CHANNEL_UNKNOWN, "user2"),
            (codes::CHANNEL_UNKNOWN, "user3"),
            (codes::CHANNEL_DUPLICATE, "user5"),
        ]
    );
    // running again changes nothing
    let again = resolve_channel_roles(&mut sets);
    assert_eq!(again, warnings);

    // resolved channels are assigned; the rest is not warned twice
    let mut d = derived(vec![mesh("A", &["Body"])], sets);
    d.warnings = warnings;
    let r = assign(&d, &TextureConfig::default());
    let a = of(&r, "Body");
    assert_eq!(a.maps[&OutlineMask], "/p/Body/Channel_user0.png");
    assert_eq!(a.maps[&Emission], "/p/Body/Channel_user4.png");
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

#[test]
fn preset_file_stems() {
    assert_eq!(
        preset_file_stem("Resonite/$textureSet_OutlineMask"),
        "OutlineMask"
    );
    assert_eq!(preset_file_stem("$mesh_$textureSet_AO"), "AO");
    assert_eq!(preset_file_stem("T_$textureSet-Emissive"), "T__-Emissive");
}

#[test]
fn every_code_is_translated() {
    let ftl = include_str!("../../../../../locales/en/assign.ftl");
    for c in codes::ALL {
        assert!(ftl.lines().any(|l| l.starts_with(&format!("{c} ="))), "{c}");
    }
}
