use serde_json::{Value, json};

use super::*;

fn derived() -> DerivedData {
    let mesh = |name: &str, keys: Value| {
        json!({"name": name, "materialSlots": ["Skin"], "vertices": 3, "triangles": 1,
            "uvLayers": ["UVMap"], "shapeKeys": keys})
    };
    let key = |name: &str| json!({"name": name, "movesVertices": true});
    let d = json!({
        "formatVersion": 1,
        "model": {
            "kind": "blend",
            "armature": {"name": "Armature", "bones": [
                {"name": "Hips", "head": [0, 0, 1], "axes": [[1, 0, 0], [0, 0, 1]]},
            ]},
            "meshes": [
                mesh("Body", json!([{"name": "-- Face --", "separator": true}, key("Smile")])),
                mesh("Jacket", json!([key("Zip")])),
            ],
            "materials": [{"name": "Skin"}],
        },
    });
    DerivedData::from_json(&d.to_string()).expect("derived data")
}

fn config(toggles: Value) -> AvatarConfig {
    AvatarConfig {
        toggles: serde_json::from_value(toggles).expect("toggles"),
        ..Default::default()
    }
}

/// `(entry, action, code, rest)` of each problem.
fn problems(c: &AvatarConfig) -> Vec<(Entry, ActionAt, String, String)> {
    toggle_problems(c, derived().model.as_ref().unwrap())
        .into_iter()
        .map(|p| {
            let rest = p.warning.args["rest"].clone();
            (p.entry, p.action, p.warning.code, rest)
        })
        .collect()
}

fn on(mesh: &str) -> Value {
    json!({"type": "mesh", "mesh": mesh, "on": true})
}

fn key(mesh: &str, key: &str) -> Value {
    json!({"type": "shapeKey", "mesh": mesh, "key": key})
}

#[test]
fn every_kind_of_entry_is_checked() {
    let mut c = config(json!([
        {"label": "Fine", "actions": [on("Body"), key("Body", "Smile")]},
        {"label": "Half", "actions": [key("Body", "Gone"), on("Jacket")]},
        {"label": "Dead", "actions": [on("Scarf")]},
        {"label": "Header", "actions": [key("Body", "-- Face --")]},
        {"label": "Swap", "actions": [
            {"type": "material", "mesh": "Body", "slot": 3, "material": "Skin"},
            {"type": "material", "mesh": "Body", "slot": 0, "material": "Gold"},
            {"type": "material", "mesh": "Body", "slot": 0, "material": "Skin"},
        ]},
        {"label": "Cycler", "actions": [], "options": [
            {"name": "Off", "actions": []},
            {"name": "A", "actions": [
                {"type": "mesh", "mesh": "Body", "shown": true},
                {"type": "shapeKey", "mesh": "Jacket", "key": "Gone", "value": 1.0},
            ]},
        ]},
        {"label": "Takeover", "actions": [], "takeover": {"takes": [
            {"type": "toggle", "toggle": "Fine", "on": false},
            {"type": "mesh", "mesh": "Scarf", "shown": true},
        ]}},
    ]));
    c.shape_keys = serde_json::from_value(json!([
        {"mesh": "Body", "key": "Smile", "purpose": {"type": "slider"}},
        {"mesh": "Body", "key": "Frown", "purpose": {"type": "slider"}},
    ]))
    .expect("shape keys");
    let row = |entry, action, code: &str, rest: &str| (entry, action, code.into(), rest.into());
    assert_eq!(
        problems(&c),
        [
            row(
                Entry::Toggle(1),
                ActionAt::Action(0),
                codes::KEY_MISSING,
                "works"
            ),
            row(
                Entry::Toggle(2),
                ActionAt::Action(0),
                codes::MESH_MISSING,
                "none"
            ),
            row(
                Entry::Toggle(3),
                ActionAt::Action(0),
                codes::KEY_MISSING,
                "none"
            ),
            row(
                Entry::Toggle(4),
                ActionAt::Action(0),
                codes::MATERIAL_MISSING,
                "works"
            ),
            row(
                Entry::Toggle(4),
                ActionAt::Action(1),
                codes::MATERIAL_MISSING,
                "works"
            ),
            row(
                Entry::Toggle(5),
                ActionAt::Option(1, 1),
                codes::KEY_MISSING,
                "works"
            ),
            row(
                Entry::Toggle(6),
                ActionAt::Take(1),
                codes::MESH_MISSING,
                "works"
            ),
            row(
                Entry::Slider(1),
                ActionAt::Slider,
                codes::KEY_MISSING,
                "none"
            ),
        ]
    );
}

#[test]
fn what_is_left_out_on_purpose_is_no_problem() {
    let mut c = config(json!([
        // not picked yet
        {"label": "New", "actions": [on(""), key("Body", "")]},
        // a mesh that is Off, alone and beside one that works
        {"label": "Off", "actions": [on("Jacket"), key("Jacket", "Gone")]},
        {"label": "Both", "actions": [on("Jacket"), on("Body")]},
        // made for no platform
        {"label": "Nowhere", "unity": false, "resonite": false, "actions": [on("Scarf")]},
        // a copy has the keys of its mesh; a variant removes the mesh
        {"label": "Copy", "actions": [key("Body_Light", "Smile"), on("Body")]},
    ]));
    c.excluded_meshes = vec!["Jacket".into()];
    c.clones =
        serde_json::from_value(json!([{"name": "Body_Light", "source": "Body"}])).expect("a copy");
    c.variants =
        serde_json::from_value(json!([{"name": "Light", "removed": ["Body"]}])).expect("a variant");
    assert_eq!(problems(&c), []);
    // the other action of a toggle with one on an Off mesh is still checked; the Off one is no working one
    c.toggles[2].actions[1] = serde_json::from_value(on("Scarf")).unwrap();
    let found = problems(&c);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (&found[0].1, found[0].3.as_str()),
        (&ActionAt::Action(1), "none")
    );
    // a copy of a mesh the model lost is gone with it, and a key the copy's mesh doesn't have is missing
    c.toggles[2].actions.clear();
    c.clones[0].source = "Scarf".into();
    assert_eq!(problems(&c)[0].2, codes::MESH_MISSING);
    // a toggle for a platform that is no target counts only for the other
    c.clones.clear();
    c.toggles.truncate(4);
    c.toggles[3].unity = true;
    assert_eq!(problems(&c).len(), 1);
    c.targets = crate::config::Targets::only(Platform::Resonite);
    assert_eq!(problems(&c), []);
}

fn built(code: &str, args: &[(&str, &str)]) -> Warning {
    Warning {
        severity: Severity::Warning,
        code: code.into(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        subject: None,
    }
}

#[test]
fn a_builds_warnings_go_once_they_are_fixed() {
    let d = derived();
    let mut c = config(json!([
        {"label": "A", "actions": [on("Body")]},
        {"label": "B", "actions": [on("Body"), key("Body", "Gone")]},
    ]));
    c.physbones = serde_json::from_value(json!({
        "chains": [{"rootBone": "Tail", "colliders": ["Floor", "Lost"]}],
        "colliders": [{"name": "Floor", "bone": "Hips", "shape": {"type": "plane"}}],
    }))
    .expect("bones");
    let build = [
        built(
            resonite::KEY_MISSING,
            &[("toggle", "B"), ("mesh", "Body"), ("key", "Gone")],
        ),
        built(
            resonite::DRIVEN_TWICE,
            &[
                ("toggle", "B"),
                ("mesh", "Body"),
                ("target", ""),
                ("kind", "mesh"),
            ],
        ),
        built(resonite::BONE_MISSING, &[("bone", "Tail")]),
        built(resonite::COLLIDER_PLANE, &[("collider", "Floor")]),
        built(resonite::COLLIDER_MISSING, &[("collider", "Lost")]),
        built(resonite::NO_HUMANOID, &[]),
    ];
    let codes = |c: &AvatarConfig| -> Vec<String> {
        let mut v: Vec<String> = still_true(c, &d, &build)
            .into_iter()
            .map(|w| w.code)
            .collect();
        v.sort();
        v
    };
    // the missing key is the live check's
    assert_eq!(
        codes(&c),
        [
            resonite::BONE_MISSING,
            resonite::COLLIDER_MISSING,
            resonite::COLLIDER_PLANE,
            resonite::DRIVEN_TWICE,
            resonite::NO_HUMANOID,
        ]
    );
    // renamed: still twice, under its name of now
    c.toggles[1].label = "Shirt".into();
    let twice = still_true(&c, &d, &build);
    let twice = twice.iter().find(|w| w.code == resonite::DRIVEN_TWICE);
    assert_eq!(twice.unwrap().args["toggle"], "Shirt");
    // fixed one after the other
    c.toggles.remove(0);
    c.physbones.chains[0].root_bone = "Hips".into();
    c.physbones.chains[0].colliders.pop();
    c.physbones.colliders[0].shape = ColliderShape::Sphere { radius: 0.1 };
    assert_eq!(codes(&c), [resonite::NO_HUMANOID]);
}

#[test]
fn the_exports_warnings_are_asked_again() {
    let d = derived();
    let model = d.model.as_ref().unwrap();
    let mut c = config(json!([
        {"label": "Zip", "actions": [
            {"type": "shapeKey", "mesh": "Body", "key": "Gone", "uvDiscard": true},
        ]},
    ]));
    c.decimation = serde_json::from_value(json!({"Scarf": {"ratio": 0.5}})).expect("decimation");
    let mut build = decimate::plan(model, &c).1;
    build.extend(uv_discard::plan(model, &c).1);
    assert_eq!(build.len(), 2);
    assert_eq!(still_true(&c, &d, &build), build);
    c.decimation.clear();
    c.toggles.clear();
    assert_eq!(still_true(&c, &d, &build), []);
}
