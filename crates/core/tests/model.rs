//! Config / derived data model: round trips, version check, checked-in JSON schema.
//!
//! Regenerate the schema files after changing the types:
//!   UPDATE_SCHEMA=1 cargo test -p avipack-core --test integration model::

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use avipack_core::config::*;
use avipack_core::derived::*;
use avipack_core::versioned::FormatError;

fn full_config() -> AvatarConfig {
    AvatarConfig {
        name: "Example".into(),
        targets: Targets::only(Platform::Resonite),
        excluded_meshes: vec!["Helper".into()],
        shape_keys: vec![
            ShapeKeyConfig {
                bake: false,
                default_value: 0.0,
                mesh: "Body".into(),
                key: "vrc.v_aa".into(),
                purpose: ShapeKeyPurpose::Viseme { viseme: Viseme::Aa },
            },
            ShapeKeyConfig {
                bake: false,
                default_value: 0.0,
                mesh: "Body".into(),
                key: "vrc.blink_left".into(),
                purpose: ShapeKeyPurpose::Eyelid {
                    eyelid: Eyelid::BlinkLeft,
                },
            },
            ShapeKeyConfig {
                bake: false,
                default_value: 0.0,
                mesh: "Body".into(),
                key: "Jacket_off".into(),
                purpose: ShapeKeyPurpose::Toggle,
            },
            ShapeKeyConfig {
                bake: false,
                default_value: 0.0,
                mesh: "Body".into(),
                key: "Chest".into(),
                purpose: ShapeKeyPurpose::Slider(Slider {
                    default_value: 0.5,
                    resonite_step: 0.25,
                    resonite: false,
                    ..Default::default()
                }),
            },
            ShapeKeyConfig {
                bake: false,
                default_value: 0.0,
                mesh: "Body".into(),
                key: "Unused".into(),
                purpose: ShapeKeyPurpose::Ignored,
            },
        ],
        toggles: vec![
            Toggle {
                label: "Hat".into(),
                menu: "Outfit".into(),
                default_on: false,
                exclusive_groups: vec!["head".into()],
                options: Vec::new(),
                start_option: 0,
                takeover: None,
                saved: true,
                unity: true,
                resonite: false,
                actions: vec![
                    ToggleAction::Mesh {
                        mesh: "Hat".into(),
                        on: true,
                    },
                    ToggleAction::ShapeKey {
                        mesh: "Hair".into(),
                        key: "Hat_squash".into(),
                        off_value: 0.0,
                        on_value: 1.0,
                        uv_discard: false,
                    },
                    ToggleAction::Material {
                        mesh: "Body".into(),
                        slot: 1,
                        material: "Skin_Alt".into(),
                    },
                ],
            },
            // a toggle on one shape key
            Toggle {
                label: "Jacket".into(),
                menu: String::new(),
                default_on: true,
                exclusive_groups: Vec::new(),
                options: Vec::new(),
                start_option: 0,
                takeover: None,
                saved: true,
                unity: false,
                resonite: true,
                actions: vec![ToggleAction::ShapeKey {
                    mesh: "Body".into(),
                    key: "Jacket_off".into(),
                    off_value: 1.0,
                    on_value: 0.0,
                    uv_discard: true,
                }],
            },
        ],
        decimation: BTreeMap::from([("Hair".into(), Decimation { ratio: 0.8 })]),
        clones: vec![MeshClone {
            name: "Body_low".into(),
            source: "Body".into(),
            decimation: Some(Decimation { ratio: 0.3 }),
            enabled: false,
        }],
        variants: vec![Variant {
            name: "Low".into(),
            removed: BTreeSet::from(["Body".into()]),
            toggle_defaults: BTreeMap::from([("Hat".into(), true)]),
            unity: true,
            resonite: false,
            quest: false,
        }],
        physbones: PhysBoneConfig {
            chains: vec![PhysBoneChain {
                root_bone: "Tail".into(),
                ignored_bones: vec!["Tail_end".into()],
                kind: ChainKind::Tail,
                origin: ChainOrigin::Guessed,
                settings: PhysBoneSettings {
                    gravity: 0.1,
                    ..Default::default()
                },
                colliders: vec!["Leg_L".into()],
                resonite_per_child: false,
                dynamic_bone: Some(avipack_core::config::DynamicBoneSettings {
                    elasticity: 80.0,
                    ..Default::default()
                }),
                dynamic_bone_off: true,
            }],
            colliders: vec![
                PhysBoneCollider {
                    name: "Leg_L".into(),
                    bone: "UpperLeg.L".into(),
                    shape: ColliderShape::Capsule {
                        radius: 0.05,
                        height: 0.4,
                    },
                    offset: [0.0, 0.2, 0.0],
                    resonite_spheres: None,
                    resonite_spheres_off: false,
                },
                PhysBoneCollider {
                    name: "Floor".into(),
                    bone: "Hips".into(),
                    shape: ColliderShape::Plane,
                    offset: [0.0; 3],
                    resonite_spheres: None,
                    resonite_spheres_off: false,
                },
            ],
        },
        textures: TextureConfig {
            assignments: BTreeMap::from([(
                "Body".into(),
                TextureAssignment {
                    texture_set: "Body".into(),
                    maps: BTreeMap::from([(TextureRole::Emission, "C:/tex/glow.png".into())]),
                    none: false,
                },
            )]),
            output: TextureOutput {
                max_size: 1024,
                max_size_per_texture: BTreeMap::from([("Body_BaseMap.png".into(), 4096)]),
                compression: TextureQuality::HighQuality,
                compression_per_texture: BTreeMap::from([(
                    "Body_Normal.png".into(),
                    TextureQuality::Uncompressed,
                )]),
                crunch: true,
                write_loose_files: true,
                quest_max_size: 1024,
            },
        },
        resonite: ResoniteConfig {
            shader: ResoniteShader::XiexeToon,
            material_shaders: BTreeMap::from([("Eyes".into(), ResoniteShader::PbsSpecular)]),
            menu_page_size: 6,
            avatar_protection: false,
            first_person: BTreeMap::from([("Glasses".into(), FirstPerson::Show)]),
            standard: AvatarStandard {
                bones: false,
                off: BTreeSet::from(["Renderer.Glasses".into()]),
                placement: BTreeMap::from([(
                    "bones".into(),
                    avipack_core::config::SlotPick::root("Bones"),
                )]),
                ..Default::default()
            },
            custom_spaces: vec![avipack_core::config::CustomSpace {
                name: "AvatarExt".into(),
                placement: Some(avipack_core::config::SlotPick::root("Ext")),
                variables: vec![
                    avipack_core::config::CustomVariable {
                        name: "Attach.Wrist".into(),
                        value: avipack_core::config::CustomValue::NewSlot {
                            slot: avipack_core::config::SlotRef::Bone {
                                bone: "Hips".into(),
                            },
                            suffix: "Attach/Wrist".into(),
                            color: Some("#ff8000".into()),
                            position: [0.0, 0.1, 0.0],
                            rotation: [0.0, 90.0, 0.0],
                        },
                    },
                    avipack_core::config::CustomVariable {
                        name: "Tint".into(),
                        value: avipack_core::config::CustomValue::Color {
                            value: "#ff8000".into(),
                        },
                    },
                ],
            }],
            assets: avipack_core::config::AssetSlots {
                proxies: SlotPick::root(""),
                ..Default::default()
            },
        },
        ..Default::default()
    }
}

fn image(path: &str) -> TextureImage {
    TextureImage {
        path: path.into(),
        format: ImageFormat::Png,
        width: 2048,
        height: 2048,
        bit_depth: 8,
        color_space: ColorSpace::Srgb,
        has_content: true,
        flat_color: None,
        alpha_used: true,
        values_above_one: false,
    }
}

fn full_derived() -> DerivedData {
    DerivedData {
        model: Some(ModelData {
            glb: None,
            kind: ModelKind::Blend,
            armature: Some(Armature {
                added_bones: Default::default(),
                name: "Armature".into(),
                bones: vec![
                    Bone {
                        name: "Hips".into(),
                        parent: None,
                        head: [0.0, 0.0, 1.0],
                        axes: None,
                    },
                    Bone {
                        name: "Tail".into(),
                        parent: Some("Hips".into()),
                        head: [0.0, -0.1, 0.95],
                        axes: None,
                    },
                ],
            }),
            meshes: vec![Mesh {
                name: "Body".into(),
                parent: Some("Armature".into()),
                hidden: false,
                material_slots: vec![Some("Body".into()), None],
                shape_keys: vec![
                    ShapeKey {
                        name: "----- Outfit -----".into(),
                        separator: true,
                        section: Some("Outfit".into()),
                        moves_vertices: false,
                    },
                    ShapeKey {
                        name: "Jacket_off".into(),
                        separator: false,
                        section: Some("Outfit".into()),
                        moves_vertices: true,
                    },
                ],
                uv_layers: vec!["UVMap".into()],
                vertices: 12000,
                triangles: 20000,
            }],
            materials: vec![Material {
                name: "Body".into(),
                double_sided: true,
                render_method: RenderMethod::Dithered,
            }],
            skipped_objects: vec![SkippedObject {
                name: "Icosphere".into(),
                reason: SkipReason::Helper,
            }],
            collections: Vec::new(),
        }),
        texture_sets: vec![TextureSet {
            name: "Body".into(),
            source: TextureSetSource::Painter {
                spp: "C:/avatar/body.spp".into(),
                export_preset: Some("resource://your_assets/poiyomi".into()),
                export_preset_installed: true,
            },
            resolution: 2048,
            channels: vec![PainterChannel {
                name: "user0".into(),
                label: "Outline".into(),
                format: "L8".into(),
                preset_maps: vec![PresetMapUse {
                    file_name: "$textureSet_PoiyomiMasks".into(),
                    dest_channels: "R".into(),
                }],
            }],
            maps: vec![TextureMap {
                role: Some(TextureRole::BaseColor),
                channel: "basecolor".into(),
                image: image("C:/cache/Body_BaseMap.png"),
            }],
        }],
        texture_files: vec![TextureFile {
            role: None,
            image: image("C:/tex/mystery.png"),
        }],
        assignments: vec![MaterialAssignment {
            material: "Body".into(),
            texture_set: Some("Body".into()),
            maps: BTreeMap::from([(TextureRole::BaseColor, "C:/cache/Body_BaseMap.png".into())]),
            matched_by: MatchSource::MaterialName,
            confidence: 0.9,
        }],
        warnings: vec![Warning {
            severity: Severity::Warning,
            code: "warn-assign-file-unused".into(),
            args: BTreeMap::from([("file".into(), "mystery.png".into())]),
            subject: Some(Subject::Texture {
                path: "C:/tex/mystery.png".into(),
            }),
        }],
        decimation: vec![MeshDecimation {
            mesh: "Body_LOD1".into(),
            source: Some("Body".into()),
            ratio: 0.5,
            triangles_before: 1000,
            triangles_after: 500,
        }],
        ..Default::default()
    }
}

#[test]
fn config_round_trip() {
    let config = full_config();
    let json = config.to_json();
    assert_eq!(AvatarConfig::from_json(&json).unwrap(), config);
    assert_eq!(
        AvatarConfig::from_json(&AvatarConfig::default().to_json()).unwrap(),
        AvatarConfig::default()
    );
}

#[test]
fn variant_removes_meshes_and_clones_stand_in() {
    let config = full_config();
    let low = &config.clones[0];
    let base_clone_shown = config.clone_shown(low, None);
    assert!(!base_clone_shown);
    // "Low" removes Body and keeps Body_low, so the clone is shown in Body's place.
    let v = &config.variants[0];
    assert!(!v.keeps("Body") && v.keeps("Hair") && v.keeps("Body_low"));
    assert!(config.clone_shown(low, Some(v)));
    // Removing the clone too removes it, whatever its source does.
    let mut gone = v.clone();
    gone.removed.insert("Body_low".into());
    assert!(!config.clone_shown(low, Some(&gone)));
    // The source kept: the clone keeps its base state.
    let keep = Variant {
        removed: BTreeSet::new(),
        ..v.clone()
    };
    assert!(!config.clone_shown(low, Some(&keep)));
    // `removed` is a sorted list in JSON; the old shown/hidden map is not read.
    let json = config.to_json();
    assert!(
        json.contains(
            "\"removed\": [
        \"Body\"
      ]"
        ),
        "{json}"
    );
    let old = json.replace(
        "\"removed\": [
        \"Body\"
      ]",
        "\"meshes\": {}",
    );
    assert!(AvatarConfig::from_json(&old).is_err());
}

#[test]
fn derived_round_trip() {
    let derived = full_derived();
    let json = derived.to_json();
    assert_eq!(DerivedData::from_json(&json).unwrap(), derived);
    assert_eq!(
        DerivedData::from_json(&DerivedData::default().to_json()).unwrap(),
        DerivedData::default()
    );
}

#[test]
fn minimal_config_gets_defaults() {
    let config = AvatarConfig::from_json(r#"{"formatVersion": 1, "name": "A"}"#).unwrap();
    assert_eq!(config.name, "A");
    assert_eq!(config.textures.output.max_size, 2048);
    assert_eq!(config.resonite.shader, ResoniteShader::XiexeToon);
    // Built for both, every toggle on both.
    assert_eq!(config.targets, Targets::BOTH);
    let toggle: Toggle = serde_json::from_str(r#"{"label": "Hat", "actions": []}"#).unwrap();
    assert!(toggle.unity && toggle.resonite);
    // An older file without the Resonite avatar settings (task 040): protection on, first person by the
    // rule.
    let config = AvatarConfig::from_json(
        r#"{"formatVersion": 1, "resonite": {"shader": "pbsMetallic", "menuPageSize": 8}}"#,
    )
    .unwrap();
    assert!(config.resonite.avatar_protection);
    assert!(config.resonite.first_person.is_empty());
}

/// Task 147: the asset slots are in the file only where changed; a file without them has the defaults.
#[test]
fn asset_slots_are_left_out_while_default() {
    let mut config = AvatarConfig::from_json(r#"{"formatVersion": 1}"#).unwrap();
    let json = |c: &AvatarConfig| -> serde_json::Value {
        serde_json::from_str::<serde_json::Value>(&c.to_json()).unwrap()["resonite"].take()
    };
    assert!(json(&config).get("assets").is_none());
    let textures = config.resonite.assets.textures.clone();
    assert_eq!(textures, SlotPick::root("Assets/Textures"));
    // the picked slot itself, without a path
    config.resonite.assets.toggles = SlotPick {
        slot: SlotRef::Systems,
        ..Default::default()
    };
    let assets = json(&config)["assets"].take();
    assert_eq!(
        assets,
        serde_json::json!({"toggles": {"slot": {"type": "systems"}}})
    );
    let again = AvatarConfig::from_json(&config.to_json()).unwrap();
    assert_eq!(again.resonite.assets, config.resonite.assets);
}

/// Task 157: a placement is always a new slot. "Each on its part" of older files is the default one (not listed), a
/// slot of the avatar keeps its slot, name and colour and is named `Variables` without a name; the new form has no
/// `type`.
#[test]
fn older_placements_read_as_new_slots() {
    let read = |placement: serde_json::Value| {
        let json = serde_json::json!({"formatVersion": 1, "resonite": {
            "standard": {"placement": {"bones": placement}, "base": "Base"},
            "customSpaces": [{"name": "Ext", "placement": placement}]
        }});
        let config = AvatarConfig::from_json(&json.to_string()).unwrap();
        assert_eq!(config.resonite.standard.base, "Base");
        let bones = config.resonite.standard.placement.get("bones").cloned();
        assert_eq!(config.resonite.custom_spaces[0].placement, bones);
        // written in the new form, which reads the same
        let written = config.to_json();
        assert_eq!(AvatarConfig::from_json(&written).unwrap(), config);
        let written: serde_json::Value = serde_json::from_str(&written).unwrap();
        let written = &written["resonite"]["customSpaces"][0]["placement"];
        assert!(written.get("type").is_none(), "{written}");
        bones
    };
    let systems = |suffix: &str, color: Option<&str>| {
        Some(SlotPick {
            slot: SlotRef::Systems,
            suffix: suffix.into(),
            color: color.map(str::to_owned),
        })
    };
    assert_eq!(read(serde_json::json!({"type": "own"})), None);
    let slot = serde_json::json!({"type": "systems"});
    assert_eq!(
        read(serde_json::json!({"type": "slot", "slot": slot})),
        systems("Variables", None)
    );
    assert_eq!(
        read(serde_json::json!({"type": "slot", "slot": slot, "suffix": " / ", "color": "purple"})),
        systems("Variables", Some("purple"))
    );
    assert_eq!(
        read(
            serde_json::json!({"type": "slot", "slot": slot, "suffix": "A/B", "color": "#ff8000"})
        ),
        systems("A/B", Some("#ff8000"))
    );
    assert_eq!(
        read(serde_json::json!({"type": "newSlot", "slot": slot, "suffix": "A"})),
        systems("A", None)
    );
    // a name being typed stays empty: the page says it is required
    assert_eq!(
        read(serde_json::json!({"type": "newSlot"})),
        Some(SlotPick::root(""))
    );
}

/// Task 127: the places that pick a new slot or a target read files written before the slot picker unchanged: a
/// slot is the slot with no path below it, a new slot by name a path below the root, a standard slot variable's or
/// a custom variable's new slot its parent with the old name (or the variable's) as its path.
#[test]
fn older_slot_places_read_into_the_slot_picker() {
    let config = AvatarConfig::from_json(
        r#"{"formatVersion": 1, "resonite": {
            "standard": {
                "placement": {
                    "bones": {"type": "newSlot", "name": "Bone Vars"}
                },
                "slots": {
                    "Booper": {"type": "newSlot", "parent": {"type": "bone", "bone": "Head"},
                               "position": [0, 0.1, 0]},
                    "MenuToggles": {"type": "newSlot", "name": "Toggles", "parent": {"type": "root"}}
                }
            },
            "customSpaces": [{
                "name": "AvatarExt",
                "placement": {"type": "newSlot", "name": "Ext"},
                "variables": [{"name": "Attach.Wrist", "value":
                    {"type": "newSlot", "parent": {"type": "bone", "bone": "Hand"}, "rotation": [0, 90, 0]}}]
            }]
        }}"#,
    )
    .unwrap();
    let s = &config.resonite.standard;
    assert_eq!(s.placement["bones"], SlotPick::root("Bone Vars"));
    assert_eq!(
        s.slots["Booper"],
        SlotTarget::NewSlot {
            slot: SlotRef::Bone {
                bone: "Head".into()
            },
            suffix: "Booper".into(),
            color: None,
            position: [0.0, 0.1, 0.0],
            rotation: [0.0; 3],
        }
    );
    assert!(matches!(
        &s.slots["MenuToggles"],
        SlotTarget::NewSlot { slot: SlotRef::Root, suffix, .. } if suffix == "Toggles"
    ));
    let space = &config.resonite.custom_spaces[0];
    assert_eq!(space.placement, Some(SlotPick::root("Ext")));
    assert_eq!(
        space.variables[0].value,
        CustomValue::NewSlot {
            slot: SlotRef::Bone {
                bone: "Hand".into()
            },
            suffix: "Attach.Wrist".into(),
            color: None,
            position: [0.0; 3],
            rotation: [0.0, 90.0, 0.0],
        }
    );
    // written in the new form, read back the same
    let again = AvatarConfig::from_json(&config.to_json()).unwrap();
    assert_eq!(again.resonite, config.resonite);
    let json = config.to_json();
    assert!(json.contains(r#""suffix": "Bone Vars""#), "{json}");
    assert!(!json.contains(r#""parent""#), "{json}");
    // the colour as Resonite's rich text tag; a path found by the name without it
    assert_eq!(
        colored_name("Vars", Some("#FF8000")),
        "<color=#ff8000>Vars</color>"
    );
    // a colour Resonite knows by name keeps its name (task 144), an unknown one is no colour
    assert_eq!(
        colored_name("Vars", Some("Hero.Cyan")),
        "<color=hero.cyan>Vars</color>"
    );
    assert_eq!(colored_name("Vars", Some("teal")), "Vars");
    assert_eq!(colored_name("Vars", None), "Vars");
    assert_eq!(plain_name("<color=#ff8000>Vars</color>"), "Vars");
    assert_eq!(plain_name("<color=hero.cyan>Vars</color>"), "Vars");
    // the names are Resonite's: a menu or variable colour (also Unity's) takes hex only
    assert_eq!(parse_rgb("orange"), None);
    assert_eq!(suffix_parts(" a / b /"), ["a", "b"]);
}

#[test]
fn a_copy_follows_its_source_in_first_person() {
    let mut config = AvatarConfig::default();
    config.clones.push(MeshClone {
        name: "Body_Light".into(),
        source: "Body".into(),
        decimation: None,
        enabled: false,
    });
    let stored = |c: &AvatarConfig| {
        c.resonite
            .first_person
            .clone()
            .into_iter()
            .collect::<Vec<_>>()
    };
    assert!(!config.shown_in_first_person("Body_Light"));
    config.show_in_first_person("Body", true);
    assert!(config.shown_in_first_person("Body_Light"));
    assert!(!config.shown_in_first_person("Hair"));
    assert_eq!(stored(&config), [("Body".into(), FirstPerson::Show)]);
    // the copy's own box, off while the original's is on: stored, and back
    config.show_in_first_person("Body_Light", false);
    assert!(config.shown_in_first_person("Body") && !config.shown_in_first_person("Body_Light"));
    assert_eq!(
        config.resonite.first_person["Body_Light"],
        FirstPerson::Hide
    );
    config.show_in_first_person("Body_Light", true);
    assert_eq!(stored(&config), [("Body".into(), FirstPerson::Show)]);
    // the original gets the copy's value: nothing left to store
    config.show_in_first_person("Body_Light", false);
    config.show_in_first_person("Body", false);
    assert_eq!(stored(&config), []);
    // a copy alone
    config.show_in_first_person("Body_Light", true);
    assert!(!config.shown_in_first_person("Body"));
    assert_eq!(stored(&config), [("Body_Light".into(), FirstPerson::Show)]);
}

/// Files from before task 158, with Auto / Hide / Show per mesh.
#[test]
fn an_older_first_person_choice_loads() {
    let mut config = AvatarConfig::from_json(
        r#"{"formatVersion": 1, "resonite": {"firstPerson": {"Body": "hide", "Hat": "show"}}}"#,
    )
    .unwrap();
    assert!(!config.shown_in_first_person("Body"));
    assert!(config.shown_in_first_person("Hat"));
    config.show_in_first_person("Body", true);
    config.show_in_first_person("Body", false);
    assert!(!config.resonite.first_person.contains_key("Body"));
}

#[test]
fn config_rejects_unknown_fields() {
    // Typos in a hand-edited config must not be ignored silently.
    assert!(matches!(
        AvatarConfig::from_json(r#"{"formatVersion": 1, "nmae": "A"}"#),
        Err(FormatError::Json(_))
    ));
}

#[test]
fn derived_ignores_unknown_fields_and_values() {
    let json = r#"{"formatVersion": 1, "later": 1, "model": {"kind": "fbx",
        "materials": [{"name": "M", "renderMethod": "somethingNew"}]}}"#;
    let derived = DerivedData::from_json(json).unwrap();
    assert_eq!(
        derived.model.unwrap().materials[0].render_method,
        RenderMethod::Unknown
    );
}

#[test]
fn version_is_checked() {
    assert!(matches!(
        AvatarConfig::from_json(r#"{"name": "A"}"#),
        Err(FormatError::MissingVersion)
    ));
    assert!(matches!(
        DerivedData::from_json(r#"{"formatVersion": 999}"#),
        Err(FormatError::TooNew { found: 999, .. })
    ));
}

/// Task 129: a config saved before it reads task 080's formats (or none) as the legacy intents, and is saved with
/// the new keys only; the legacy intents survive a save.
#[test]
fn old_texture_formats_read_as_legacy_intents() {
    let read = |output: &str| {
        let json = format!(r#"{{"formatVersion": 1, "textures": {{"output": {output}}}}}"#);
        AvatarConfig::from_json(&json).unwrap()
    };
    let c = read(r#"{"maxSize": 1024}"#);
    assert_eq!(
        c.textures.output.compression,
        TextureQuality::CompressedAsBefore
    );
    let c = read(
        r#"{"format": "highQuality", "formatPerTexture": {"a.png": "uncompressed", "b.png": "compressed"}}"#,
    );
    let out = &c.textures.output;
    assert_eq!(out.compression, TextureQuality::HighQualityAsBefore);
    assert_eq!(
        out.compression_per_texture["a.png"],
        TextureQuality::Uncompressed
    );
    assert_eq!(
        out.compression_per_texture["b.png"],
        TextureQuality::CompressedAsBefore
    );
    assert!(out.has_legacy());
    let saved = c.to_json();
    assert!(!saved.contains(r#""format""#) && !saved.contains("formatPerTexture"));
    assert!(saved.contains(r#""compression": "highQualityAsBefore""#));
    assert_eq!(AvatarConfig::from_json(&saved).unwrap(), c);
    // the new keys win; a new project starts at Auto
    let c = read(r#"{"compression": "small", "format": "uncompressed"}"#);
    assert_eq!(c.textures.output.compression, TextureQuality::Small);
    assert!(c.textures.output.compression_per_texture.is_empty());
    assert_eq!(
        AvatarConfig::default().textures.output.compression,
        TextureQuality::Auto
    );
    assert!(!AvatarConfig::default().textures.output.has_legacy());
}

#[test]
fn json_uses_camel_case_and_type_tags() {
    let json = full_config().to_json();
    assert!(json.contains(r#""formatVersion": 1"#));
    assert!(json.contains(r#""maxSize": 1024"#));
    assert!(json.contains(r#""compression": "highQuality""#));
    assert!(json.contains(r#""crunch": true"#));
    assert!(!json.contains(r#""format""#));
    assert!(json.contains(r#""type": "viseme""#));
    assert!(json.contains(r#""viseme": "aa""#));
    assert!(json.contains(r#""eyelid": "blinkLeft""#));
    assert!(json.contains(
        r#""targets": {
    "unity": false,
    "resonite": true
  }"#
    ));
    // fields of tagged enum variants (ToggleAction::ShapeKey) are camelCase too
    assert!(json.contains(r#""offValue":"#));
    assert!(json.contains(r#""onValue":"#));
    assert!(json.contains(r#""uvDiscard":"#));
    assert!(
        !json.contains("off_value") && !json.contains("on_value") && !json.contains("uv_discard")
    );
    let derived = serde_json::to_string(&full_derived()).unwrap();
    assert!(derived.contains(r#""exportPreset":"#));
    assert!(derived.contains(r#""exportPresetInstalled":"#));
    assert!(!derived.contains("export_preset"));
}

fn check_schema(file: &str, schema: schemars::Schema) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../schema")
        .join(file);
    let generated = serde_json::to_string_pretty(&schema).unwrap() + "\n";
    if std::env::var_os("UPDATE_SCHEMA").is_some() {
        std::fs::write(&path, &generated).unwrap();
        return;
    }
    let checked_in = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        checked_in == generated,
        "schema/{file} is out of date; run `UPDATE_SCHEMA=1 cargo test -p avipack-core --test integration model::`"
    );
}

/// Exclusive groups (task 148): a list, or one text in older files, where a comma parted several for VRCFury.
#[test]
fn exclusive_groups_read_from_older_files() {
    let read = |field: &str| {
        let json = format!(r#"{{ "label": "Dress", "actions": [], {field} }}"#);
        serde_json::from_str::<Toggle>(&json).unwrap()
    };
    let none: [&str; 0] = [];
    for (field, groups) in [
        (r#""exclusiveGroup": "outfit""#, &["outfit"][..]),
        (r#""exclusiveGroup": "" "#, &none),
        (
            r#""exclusiveGroup": "Tops, Bottoms,Tops,""#,
            &["Tops", "Bottoms"],
        ),
        (
            r#""exclusiveGroups": [" Tops ", "", "Bottoms", "Tops"]"#,
            &["Tops", "Bottoms"],
        ),
        (r#""saved": true"#, &none),
    ] {
        let t = read(field);
        assert_eq!(t.exclusive_groups, groups, "{field}");
        let written = serde_json::to_value(&t).unwrap();
        assert!(written.get("exclusiveGroup").is_none());
        assert_eq!(written.get("exclusiveGroups").is_some(), !groups.is_empty());
        assert_eq!(serde_json::from_value::<Toggle>(written).unwrap(), t);
    }
}

#[test]
fn config_schema_is_up_to_date() {
    check_schema("avatar.schema.json", schemars::schema_for!(AvatarConfig));
}

#[test]
fn derived_schema_is_up_to_date() {
    check_schema("derived.schema.json", schemars::schema_for!(DerivedData));
}

#[test]
fn the_menu_round_trips() {
    use avipack_core::config::{AvatarConfig, MenuConfig, MenuLook, Submenu, parse_rgb};
    let mut c = AvatarConfig::default();
    assert!(
        !c.to_json().contains("\"menu\""),
        "an untouched menu is not written"
    );
    c.menu = MenuConfig {
        top: MenuLook {
            label: "Bee".into(),
            icon: "C:/icons/bee.png".into(),
            color: "#ffcc00".into(),
        },
        submenus: vec![Submenu {
            path: "Appearance/Accessories".into(),
            icon: String::new(),
            color: "#00ff00".into(),
        }],
    };
    let back = AvatarConfig::from_json(&c.to_json()).unwrap();
    assert_eq!(back, c);
    assert_eq!(c.menu.top.rgb(), Some([255, 204, 0]));
    assert_eq!(parse_rgb("00ff00"), Some([0, 255, 0]));
    assert_eq!(parse_rgb("#fff"), None);
    assert_eq!(parse_rgb(""), None);
}
