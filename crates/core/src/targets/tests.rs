use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::config::{
    MeshClone, ShapeKeyConfig, ShapeKeyPurpose, Slider, Targets, Toggle, ToggleAction, Variant,
};
use crate::derived::Severity;

fn toggle(label: &str, default_on: bool, actions: Vec<ToggleAction>) -> Toggle {
    Toggle {
        label: label.into(),
        menu: String::new(),
        default_on,
        exclusive_group: String::new(),
        options: Vec::new(),
        start_option: 0,
        takeover: None,
        saved: true,
        unity: true,
        resonite: true,
        actions,
    }
}

fn show(mesh: &str) -> ToggleAction {
    ToggleAction::Mesh {
        mesh: mesh.into(),
        on: true,
    }
}

fn key_action(mesh: &str, key: &str, uv_discard: bool) -> ToggleAction {
    ToggleAction::ShapeKey {
        mesh: mesh.into(),
        key: key.into(),
        off_value: 0.0,
        on_value: 1.0,
        uv_discard,
    }
}

fn variant(name: &str, removed: &[&str], defaults: &[(&str, bool)]) -> Variant {
    Variant {
        name: name.into(),
        removed: removed.iter().map(|s| (*s).to_owned()).collect(),
        toggle_defaults: defaults
            .iter()
            .map(|(k, v)| ((*k).to_owned(), *v))
            .collect(),
        unity: true,
        resonite: true,
        quest: false,
    }
}

/// A hat toggle (starts off), a jacket shape key toggle (`_off` style: starts on at 0), a chest slider and a
/// glasses toggle that swaps a material and is built for Resonite only.
fn config() -> AvatarConfig {
    let mut hat = toggle(
        "Hat",
        false,
        vec![show("Hat"), key_action("Hair", "Hat_squash", false)],
    );
    hat.unity = false;
    let mut glasses = toggle(
        "Glasses",
        true,
        vec![ToggleAction::Material {
            mesh: "Body".into(),
            slot: 1,
            material: "Lens".into(),
        }],
    );
    glasses.unity = false;
    // a toggle on one shape key
    let mut jacket = crate::config::key_toggles::new_toggle("Body", "Jacket_off", None, &[]);
    jacket.resonite = false;
    jacket.actions = vec![ToggleAction::ShapeKey {
        mesh: "Body".into(),
        key: "Jacket_off".into(),
        off_value: 1.0,
        on_value: 0.0,
        uv_discard: true,
    }];
    AvatarConfig {
        name: "A".into(),
        toggles: vec![hat, glasses, jacket],
        shape_keys: vec![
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
                    default_value: 0.4,
                    unity: false,
                    ..Default::default()
                }),
            },
            ShapeKeyConfig {
                bake: false,
                default_value: 0.0,
                mesh: "Body".into(),
                key: "vrc.v_aa".into(),
                purpose: ShapeKeyPurpose::Viseme {
                    viseme: crate::config::Viseme::Aa,
                },
            },
        ],
        ..Default::default()
    }
}

fn ids(list: &[ToggleRef<'_>]) -> Vec<String> {
    list.iter().map(ToggleRef::id).collect()
}

#[test]
fn targets_keep_one_platform_on() {
    let mut t = Targets::BOTH;
    assert!(t.set(Platform::Unity, false));
    assert_eq!(t, Targets::only(Platform::Resonite));
    // The last one can't be turned off.
    assert!(!t.set(Platform::Resonite, false));
    assert_eq!(t, Targets::only(Platform::Resonite));
    assert!(t.set(Platform::Unity, true));
    assert_eq!(t, Targets::BOTH);
    assert_eq!(Targets::new(false, false), None);
    assert_eq!(
        Targets::only(Platform::Unity)
            .platforms()
            .collect::<Vec<_>>(),
        [Platform::Unity]
    );
}

#[test]
fn config_without_targets_is_refused() {
    let err = AvatarConfig::from_json(
        r#"{"formatVersion": 1, "targets": {"unity": false, "resonite": false}}"#,
    )
    .unwrap_err();
    assert!(matches!(err, crate::versioned::FormatError::Json(_)));
    assert!(err.to_string().contains(crate::config::NO_TARGET), "{err}");
    // A field left out is on.
    let c =
        AvatarConfig::from_json(r#"{"formatVersion": 1, "targets": {"unity": false}}"#).unwrap();
    assert_eq!(c.targets, Targets::only(Platform::Resonite));
    let c = AvatarConfig::from_json(r#"{"formatVersion": 1}"#).unwrap();
    assert_eq!(c.targets, Targets::BOTH);
    // Typos are errors here too.
    assert!(
        AvatarConfig::from_json(r#"{"formatVersion": 1, "targets": {"untiy": false}}"#).is_err()
    );
}

/// A file from before task 137 with "I set up the toggles myself" on: read without the field, its toggles built.
#[test]
fn an_old_own_toggles_field_is_read_over() {
    let c = config();
    let mut old: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
    old["ownToggles"] = serde_json::json!({"unity": true, "resonite": true});
    let read = AvatarConfig::from_json(&old.to_string()).unwrap();
    assert_eq!(read, c);
    for p in Platform::ALL {
        assert!(!read.built_toggles(p).is_empty(), "{p:?}");
    }
    assert!(!read.to_json().contains("ownToggles"));
}

#[test]
fn toggles_are_built_per_platform() {
    let c = config();
    assert_eq!(
        ids(&c.all_toggles()),
        ["Hat", "Glasses", "Jacket", "Body/Chest"]
    );
    // Hat and Glasses are left out of Unity, the slider too; the jacket is left out of Resonite.
    assert_eq!(ids(&c.built_toggles(Platform::Unity)), ["Jacket"]);
    assert_eq!(
        ids(&c.built_toggles(Platform::Resonite)),
        ["Hat", "Glasses", "Body/Chest"]
    );

    // A platform that is not a target builds nothing and bakes nothing.
    let mut unity_only = c.clone();
    unity_only.targets = Targets::only(Platform::Unity);
    assert!(unity_only.built_toggles(Platform::Resonite).is_empty());
    assert_eq!(unity_only.baked(Platform::Resonite, None), Baked::default());
}

#[test]
fn left_out_toggles_keep_their_start_state() {
    let c = config();
    let unity = c.baked(Platform::Unity, None);
    // The hat starts hidden and nothing built shows it: gone from the Unity output. Its shape key stays at the
    // off value; the Resonite-only glasses start on, so the lens material stays in its slot.
    assert_eq!(unity.removed, BTreeSet::from(["Hat".to_owned()]));
    assert_eq!(
        unity.shape_keys,
        BTreeMap::from([
            (("Hair".into(), "Hat_squash".into()), 0.0),
            (("Body".into(), "Chest".into()), 0.4),
        ])
    );
    assert_eq!(
        unity.materials,
        BTreeMap::from([(("Body".into(), 1), "Lens".to_owned())])
    );
    // The jacket is built for Unity: not baked there, and no discard.
    assert!(unity.discarded.is_empty());
    assert_eq!(c.removed_for(Platform::Unity, None), unity.removed);

    // Resonite: only the jacket key is left out; it starts on, i.e. at its on value 0 (the key as modelled).
    let resonite = c.baked(Platform::Resonite, None);
    assert!(resonite.removed.is_empty() && resonite.materials.is_empty());
    assert_eq!(
        resonite.shape_keys,
        BTreeMap::from([(("Body".into(), "Jacket_off".into()), 0.0)])
    );
    // Resonite has no tile discard.
    assert!(resonite.discarded.is_empty());
}

#[test]
fn a_mesh_something_else_shows_is_not_removed() {
    let mut c = config();
    // Another left-out toggle shows the hat at start.
    let mut cap = toggle("Cap", true, vec![show("Hat")]);
    cap.unity = false;
    c.toggles.push(cap);
    assert!(c.baked(Platform::Unity, None).removed.is_empty());
    // A built toggle turns it on and off: it must stay.
    c.toggles.pop();
    c.toggles.push(toggle("Hat 2", false, vec![show("Hat")]));
    assert!(c.baked(Platform::Unity, None).removed.is_empty());
}

#[test]
fn uv_discard_of_a_left_out_key_is_baked_for_unity() {
    let mut c = config();
    let t = &mut c.toggles[2];
    // Left out of Unity, and starts applied (value 1): its faces stay discarded.
    t.unity = false;
    let ToggleAction::ShapeKey { on_value, .. } = &mut t.actions[0] else {
        panic!()
    };
    *on_value = 1.0;
    let unity = c.baked(Platform::Unity, None);
    assert_eq!(
        unity.discarded,
        BTreeSet::from([("Body".to_owned(), "Jacket_off".to_owned())])
    );
    assert_eq!(unity.shape_keys[&("Body".into(), "Jacket_off".into())], 1.0);
}

#[test]
fn variant_start_states_only_apply_where_the_toggle_is_built() {
    let mut c = config();
    c.variants = vec![variant("Hatted", &[], &[("Hat", true)])];
    let v = &c.variants[0];
    let hat = c.all_toggles()[0];
    // Resonite builds the hat: the variant's start state applies there.
    assert_eq!(c.starts_on(hat, Some(v), Platform::Resonite), Some(true));
    assert_eq!(c.starts_on(hat, None, Platform::Resonite), Some(false));
    // Unity leaves it out: the base avatar's start state is kept, so it is still removed.
    assert_eq!(c.starts_on(hat, Some(v), Platform::Unity), Some(false));
    assert!(
        c.removed_for(Platform::Unity, Some(v)).contains("Hat"),
        "{:?}",
        c.baked(Platform::Unity, Some(v))
    );
    // A slider has a start value, not a state.
    let chest = c.all_toggles()[3];
    assert_eq!(c.starts_on(chest, Some(v), Platform::Resonite), None);
}

#[test]
fn baked_states_follow_the_variant_clone_in_place() {
    let mut c = config();
    c.clones = vec![MeshClone {
        name: "Hair_low".into(),
        source: "Hair".into(),
        decimation: None,
        enabled: false,
    }];
    c.variants = vec![variant("Low", &["Hair"], &[])];
    let v = &c.variants[0];
    let unity = c.baked(Platform::Unity, Some(v));
    // The hat's shape key action on Hair acts on the copy shown in its place.
    assert!(
        unity
            .shape_keys
            .contains_key(&("Hair_low".into(), "Hat_squash".into()))
    );
    assert!(
        !unity
            .shape_keys
            .contains_key(&("Hair".into(), "Hat_squash".into()))
    );
    let removed = c.removed_for(Platform::Unity, Some(v));
    assert_eq!(
        removed,
        BTreeSet::from(["Hair".to_owned(), "Hat".to_owned()])
    );
    // Without a copy, an action on a removed mesh does nothing.
    c.clones.clear();
    let v = &c.variants[0];
    assert!(
        c.baked(Platform::Unity, Some(v))
            .shape_keys
            .keys()
            .all(|(m, _)| m != "Hair")
    );
}

#[test]
fn variants_are_built_only_for_targets() {
    let mut c = config();
    let mut r = variant("Resonite only", &[], &[]);
    r.unity = false;
    c.variants = vec![variant("Both", &[], &[]), r];
    let names = |c: &AvatarConfig, p| {
        c.variants_for(p)
            .map(|v| v.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&c, Platform::Unity), ["Both"]);
    assert_eq!(names(&c, Platform::Resonite), ["Both", "Resonite only"]);
    c.targets = Targets::only(Platform::Unity);
    assert!(names(&c, Platform::Resonite).is_empty());
}

#[test]
fn warnings_belong_to_a_platform_by_code() {
    let w = |code: &str| Warning {
        severity: Severity::Info,
        code: code.into(),
        args: Default::default(),
        subject: None,
    };
    for code in [
        "warn-unity-avatar-not-found",
        "warn-unity-project-unreadable",
        crate::derive::WARN_NO_UNITY_PROJECT,
        "warn-humanoid-missing-bone",
        "warn-uv-discard-tile",
        "warn-export-uv-discard",
        crate::rules::codes::NO_VIEW_POSITION,
    ] {
        assert_eq!(warning_platform(&w(code)), Some(Platform::Unity), "{code}");
    }
    for code in [
        // visemes, eyelids and eye bones are used by both (Resonite: lip sync, blinking, eye look; task 039)
        crate::rules::codes::NO_VISEMES,
        crate::rules::codes::VISEMES_PARTIAL,
        crate::rules::codes::DUPLICATE_KEY,
        crate::rules::codes::NO_EYE_BONES,
        "warn-blender-no-armature",
        "warn-export-shape-keys",
        "warn-assign-set-unused",
        "warn-painter-skipped",
        crate::rules::codes::PHYSBONES_GUESSED,
    ] {
        assert_eq!(warning_platform(&w(code)), None, "{code}");
    }
    assert_eq!(
        warning_platform(&w("warn-resonite-something")),
        Some(Platform::Resonite)
    );
    let resonite_only = Targets::only(Platform::Resonite);
    assert!(!resonite_only.shows_warning(&w("warn-unity-avatar-not-found")));
    assert!(resonite_only.shows_warning(&w("warn-blender-no-armature")));
    assert!(Targets::only(Platform::Unity).shows_warning(&w("warn-unity-avatar-not-found")));
}

/// A glove cycler (task 078): `glove` sets Claw to 1, `claw_off` sets it to 0.2 and hides Claws, `over_claw`
/// swaps Body's slot 0. Claw's default value is 0.5.
fn cycler(start: usize) -> AvatarConfig {
    use crate::config::{CyclerAction, CyclerOption};
    let option = |name: &str, actions: Vec<CyclerAction>| CyclerOption {
        name: name.into(),
        actions,
    };
    let claw = |value: f32| CyclerAction::ShapeKey {
        mesh: "Body".into(),
        key: "Claw".into(),
        value,
    };
    let mut glove = toggle("Glove", false, vec![]);
    glove.options = vec![
        option("glove", vec![claw(1.0)]),
        option(
            "claw_off",
            vec![
                claw(0.2),
                CyclerAction::Mesh {
                    mesh: "Claws".into(),
                    shown: false,
                },
            ],
        ),
        option(
            "over_claw",
            vec![CyclerAction::Material {
                mesh: "Body".into(),
                slot: 0,
                material: "Glove".into(),
            }],
        ),
    ];
    glove.start_option = start;
    AvatarConfig {
        name: "A".into(),
        toggles: vec![glove],
        shape_keys: vec![ShapeKeyConfig {
            bake: false,
            default_value: 0.5,
            mesh: "Body".into(),
            key: "Claw".into(),
            purpose: ShapeKeyPurpose::Unassigned,
        }],
        clones: vec![MeshClone {
            name: "Body Light".into(),
            source: "Body".into(),
            decimation: None,
            enabled: false,
        }],
        ..Default::default()
    }
}

#[test]
fn a_cycler_drives_each_field_once_with_a_value_per_option() {
    let c = cycler(0);
    assert!(matches!(c.all_toggles()[..], [ToggleRef::Cycler(_)]));
    assert_eq!(c.all_toggles()[0].default_on(), None);
    let fields = c.cycler_fields(&c.toggles[0], None);
    assert_eq!(
        fields,
        [
            // over_claw doesn't set Claw, which the others raise: the opposite, 0
            CyclerField::Key {
                mesh: "Body".into(),
                key: "Claw".into(),
                values: vec![1.0, 0.2, 0.0],
            },
            // only claw_off hides Claws: the others show it
            CyclerField::Mesh {
                mesh: "Claws".into(),
                shown: vec![Some(true), Some(false), Some(true)],
            },
            CyclerField::Material {
                mesh: "Body".into(),
                slot: 0,
                materials: vec![None, None, Some("Glove".into())],
            },
        ]
    );
    // a variant without Body: the clone stands in; every option keeps its place
    let v = variant("Light", &["Body"], &[]);
    let fields = c.cycler_fields(&c.toggles[0], Some(&v));
    assert!(matches!(&fields[0], CyclerField::Key { mesh, values, .. }
        if mesh == "Body Light" && values.len() == 3));
    // a variant without Claws and no stand-in: its field is gone, the options stay
    let v = variant("No claws", &["Claws"], &[]);
    let fields = c.cycler_fields(&c.toggles[0], Some(&v));
    assert_eq!(fields.len(), 2);
    assert!(!fields.iter().any(|f| matches!(f, CyclerField::Mesh { .. })));
    let v = variant("No body", &["Body", "Body Light"], &[]);
    assert!(matches!(
        &c.cycler_fields(&c.toggles[0], Some(&v))[..],
        [CyclerField::Mesh { .. }]
    ));
}

/// What an option doesn't set is the opposite of what the others set (decided 2026-12-17): shown meshes are hidden,
/// a key the others set to 0 is at 1. When the others don't agree, the mesh keeps its start state and the key its
/// default value.
#[test]
fn a_cycler_option_takes_the_opposite_of_what_the_others_set() {
    use crate::config::{CyclerAction, CyclerOption};
    let shows = |name: &str, mesh: &str| CyclerOption {
        name: name.into(),
        actions: vec![CyclerAction::Mesh {
            mesh: mesh.into(),
            shown: true,
        }],
    };
    let mut c = cycler(0);
    let hair = &mut c.toggles[0];
    hair.options = vec![shows("cap", "Cap"), shows("long", "Long")];
    hair.options[1].actions.push(CyclerAction::ShapeKey {
        mesh: "Body".into(),
        key: "Claw".into(),
        value: 0.0,
    });
    let fields = c.cycler_fields(&c.toggles[0], None);
    assert_eq!(
        fields,
        [
            CyclerField::Mesh {
                mesh: "Cap".into(),
                shown: vec![Some(true), Some(false)],
            },
            CyclerField::Mesh {
                mesh: "Long".into(),
                shown: vec![Some(false), Some(true)],
            },
            CyclerField::Key {
                mesh: "Body".into(),
                key: "Claw".into(),
                values: vec![1.0, 0.0],
            },
        ]
    );
    // the options disagree: an option that sets neither keeps the start state / default value
    let hair = &mut c.toggles[0];
    hair.options[0].actions.push(CyclerAction::Mesh {
        mesh: "Long".into(),
        shown: false,
    });
    hair.options[0].actions.push(CyclerAction::ShapeKey {
        mesh: "Body".into(),
        key: "Claw".into(),
        value: 1.0,
    });
    hair.options.push(shows("none", "Hat"));
    let fields = c.cycler_fields(&c.toggles[0], None);
    assert!(fields.contains(&CyclerField::Mesh {
        mesh: "Long".into(),
        shown: vec![Some(false), Some(true), None],
    }));
    assert!(fields.contains(&CyclerField::Key {
        mesh: "Body".into(),
        key: "Claw".into(),
        values: vec![1.0, 0.0, 0.5],
    }));
}

#[test]
fn a_left_out_cycler_bakes_its_start_option() {
    let mut c = cycler(1);
    c.toggles[0].resonite = false;
    let baked = c.baked(Platform::Resonite, None);
    assert_eq!(baked.shape_keys[&("Body".into(), "Claw".into())], 0.2);
    assert_eq!(baked.removed, BTreeSet::from(["Claws".to_owned()]));
    assert!(baked.materials.is_empty());
    // built for Unity: nothing baked there
    let baked = c.baked(Platform::Unity, None);
    assert!(baked.shape_keys.is_empty() && baked.removed.is_empty());
    // starting with over_claw: the swap, and Claw at the opposite of what the others set
    let mut c = cycler(2);
    c.toggles[0].resonite = false;
    let baked = c.baked(Platform::Resonite, None);
    assert_eq!(baked.shape_keys[&("Body".into(), "Claw".into())], 0.0);
    assert_eq!(baked.materials[&("Body".into(), 0)], "Glove");
    // a start option past the end is the first
    let mut c = cycler(7);
    c.toggles[0].resonite = false;
    assert_eq!(
        c.baked(Platform::Resonite, None).shape_keys[&("Body".into(), "Claw".into())],
        1.0
    );
}

#[test]
fn a_toggle_without_options_writes_no_cycler_fields() {
    let json = config().to_json();
    assert!(!json.contains("\"options\"") && !json.contains("startOption"));
    let c = cycler(1);
    let back = AvatarConfig::from_json(&c.to_json()).unwrap();
    assert_eq!(back, c);
    assert!(c.to_json().contains("\"startOption\": 1"));
}
