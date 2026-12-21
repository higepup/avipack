//! The `.resonitepackage` writer (task 022) on a GLB the real Blender export wrote (plan/006's test model).
//! Skipped (passes with a note) when no supported Blender is installed; `AVIPACK_BLENDER` picks one.
//!
//! Checks against what Blender itself reported, independent of the writer's GLB reader: every mesh's bounds and
//! every bone's head, converted from Blender's axes to Resonite's (Blender `(x, y, z)` -> `(-x, z, -y)`), the
//! shape keys by name, the bones, and that each bind pose is the inverse of its bone slot's transform.

use crate::resonite;

use std::collections::BTreeMap;
use std::path::PathBuf;

use avipack_core::config::AvatarConfig;
use avipack_core::model::export::{self, Request, Target};
use avipack_core::model::{self};
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use resonite::{Bson, decode_data_tree, decode_meshx, read_package};
use serde::Deserialize;
use serde_json::json;

const MAKE_MODEL: Script<'static> = Script {
    name: "make_export_model.py",
    code: include_str!("blender/make_export_model.py"),
};

#[derive(Deserialize)]
struct Made {
    paths: BTreeMap<String, PathBuf>,
    #[serde(default)]
    bounds: BTreeMap<String, BTreeMap<String, [[f32; 3]; 2]>>,
}

fn blender() -> Option<Blender> {
    let override_path = std::env::var_os("AVIPACK_BLENDER").map(PathBuf::from);
    let exe = discover::discover(
        Tool::Blender,
        &SearchEnv::current(),
        override_path.as_deref(),
    )
    .chosen()
    .filter(|i| i.support == Support::Supported)
    .map(|i| i.exe.clone());
    if exe.is_none() {
        eprintln!("skipped: no Blender 5.x found");
    }
    exe.map(Blender::new)
}

/// Blender axes -> Resonite axes.
fn to_resonite(p: [f32; 3]) -> [f32; 3] {
    [-p[0], p[2], -p[1]]
}

type M4 = [[f32; 4]; 4];

fn mul(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum()))
}

/// Row-major TRS matrix (column vectors) of a slot.
fn trs(slot: &Bson) -> M4 {
    let f = |k: &str| -> Vec<f32> {
        slot.at(k)
            .data()
            .arr()
            .iter()
            .map(|v| match v {
                Bson::Double(d) => *d as f32,
                _ => panic!(),
            })
            .collect()
    };
    let (t, q, s) = (f("Position"), f("Rotation"), f("Scale"));
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let r = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    std::array::from_fn(|i| {
        if i == 3 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [r[i][0] * s[0], r[i][1] * s[1], r[i][2] * s[2], t[i]]
        }
    })
}

/// Slot name -> world matrix below the root (the root and `Model` are at the identity).
fn world(slot: &Bson, parent: M4, out: &mut BTreeMap<String, M4>) {
    let m = mul(&parent, &trs(slot));
    out.insert(slot.at("Name").data().str().to_owned(), m);
    for c in slot.at("Children").arr() {
        world(c, m, out);
    }
}

#[test]
fn blender_glb_becomes_a_package() {
    let Some(blender) = blender() else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let (models, work) = (root.path().join("models"), root.path().join("work"));
    std::fs::create_dir_all(&models).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    let made: Made = blender
        .run(
            &MAKE_MODEL,
            None,
            &json!({"dir": models}),
            &work,
            &RunOptions::default(),
        )
        .unwrap()
        .result;
    let input = &made.paths["blend"];
    std::fs::create_dir_all(work.join("derive")).unwrap();
    let derived = model::derive(
        &blender,
        input,
        &work.join("derive"),
        &RunOptions::default(),
    )
    .unwrap()
    .model;
    let config = AvatarConfig {
        name: "Rigged Avatar".into(),
        excluded_meshes: vec!["Excluded".into()],
        ..AvatarConfig::default()
    };
    let cache = root.path().join("cache");
    let out_dir = export::export_dir(&cache);
    let work_export = cache.join("work");
    std::fs::create_dir_all(&work_export).unwrap();
    let outcome = export::export(
        &blender,
        &Request {
            model: input,
            derived: &derived,
            config: &config,
            out_dir: &out_dir,
            targets: &[Target::Resonite],
            additional: &[],
        },
        &work_export,
        &RunOptions::default(),
    )
    .unwrap();
    let glb = &outcome.file(Target::Resonite).unwrap().path;

    let started = std::time::Instant::now();
    let full = avipack_core::derived::DerivedData {
        model: Some(derived.clone()),
        ..Default::default()
    };
    let repack = avipack_core::textures::repack::Repack::default();
    let written = avipack_core::resonite::write_all(
        glb,
        &config,
        avipack_core::resonite::Sources {
            derived: &full,
            repack: &repack,
        },
        &root.path().join("out"),
        "2026-11-29T00:00:00.0000000Z",
        None,
    )
    .unwrap()
    .paths;
    eprintln!("package written in {:?}", started.elapsed());
    assert_eq!(written.len(), 1);
    let pkg = read_package(&written[0]);
    let (_, _, tree) = decode_data_tree(&pkg.assets[&pkg.main_hash]);
    let types = tree.at("Types").arr();
    let root_slot = tree.at("Object");
    let mut worlds = BTreeMap::new();
    world(
        root_slot,
        std::array::from_fn(|i| std::array::from_fn(|j| f32::from(u8::from(i == j)))),
        &mut worlds,
    );

    // bones where Blender has their heads
    for b in &derived.armature.as_ref().unwrap().bones {
        let m = worlds[&b.name];
        let want = to_resonite(b.head);
        for i in 0..3 {
            assert!(
                (m[i][3] - want[i]).abs() < 1e-3,
                "{}: {:?} != {want:?}",
                b.name,
                [m[0][3], m[1][3], m[2][3]]
            );
        }
    }

    let model_slot = root_slot
        .at("Children")
        .arr()
        .iter()
        .find(|s| s.at("Name").data().str() == "Model")
        .unwrap();
    let mut meshes = BTreeMap::new();
    for s in model_slot.at("Children").arr() {
        let comps = s.at("Components").data().arr();
        let Some(mesh) = comps.iter().find(|c| {
            let Bson::Int32(t) = c.at("Type") else {
                panic!()
            };
            types[*t as usize].str().ends_with(".StaticMesh")
        }) else {
            continue;
        };
        let url = mesh.at("Data").at("URL").data().str();
        meshes.insert(
            s.at("Name").data().str().to_owned(),
            decode_meshx(&pkg.assets[url.strip_prefix("@packdb:///").unwrap()]),
        );
    }
    assert_eq!(
        meshes.keys().collect::<Vec<_>>(),
        ["Belt", "Body", "Hat", "Hidden", "Twin"]
    );
    let exported = &outcome.exported;
    for (name, m) in &meshes {
        let e = exported.mesh(name).unwrap();
        assert_eq!(
            m.submeshes.iter().map(|(_, i)| i.len() / 3).sum::<usize>(),
            e.triangles as usize,
            "{name}"
        );
        let keys: Vec<&str> = m.blendshapes.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(keys, e.shape_keys, "{name}");
        // Hat's colour attribute reaches the mesh, linear as in Blender; meshes without one have no colours
        if name == "Hat" {
            assert_eq!(m.flags & 4, 4, "{name}");
            assert_eq!(m.profile, "Linear");
            assert_eq!(m.colors.len(), m.positions.len());
            for c in &m.colors {
                let want = [0.8, 0.02, 0.02, 1.0];
                assert!(
                    c.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3),
                    "{c:?}"
                );
            }
        } else {
            assert!(m.colors.is_empty() && m.flags & 4 == 0, "{name}");
        }
        // bounds where Blender has them, in Resonite's axes
        let [lo, hi] = made.bounds["blend"][name];
        let (a, b) = (to_resonite(lo), to_resonite(hi));
        for i in 0..3 {
            let (want_lo, want_hi) = (a[i].min(b[i]), a[i].max(b[i]));
            let got_lo = m.positions.iter().map(|p| p[i]).fold(f32::MAX, f32::min);
            let got_hi = m.positions.iter().map(|p| p[i]).fold(f32::MIN, f32::max);
            assert!(
                (got_lo - want_lo).abs() < 1e-3 && (got_hi - want_hi).abs() < 1e-3,
                "{name} axis {i}"
            );
        }
        // deformed meshes are skinned (Belt and Twin are plain children of the armature: no bones), the bind
        // poses undo the bones' rest transforms
        let skinned = e.skinned;
        assert_eq!(
            m.bone_bindings.len(),
            if skinned { m.positions.len() } else { 0 },
            "{name}"
        );
        assert_eq!(m.bones.is_empty(), !skinned, "{name}");
        for (bone, pose) in &m.bones {
            let pose: M4 = std::array::from_fn(|r| std::array::from_fn(|c| pose[r * 4 + c]));
            let id = mul(&pose, &worlds[bone]);
            for (r, row) in id.iter().enumerate() {
                for (c, v) in row.iter().enumerate() {
                    let want = if r == c { 1.0 } else { 0.0 };
                    assert!((v - want).abs() < 1e-4, "{name} {bone}: {id:?}");
                }
            }
        }
    }
    // smile and Shirt_off move two vertices (glTF may split them at seams), the separator and flat none
    let body = &meshes["Body"];
    let moved: Vec<usize> = body
        .blendshapes
        .iter()
        .map(|b| {
            b.frames[0]
                .1
                .iter()
                .filter(|d| d.iter().any(|x| x.abs() > 1e-6))
                .count()
        })
        .collect();
    assert!(
        moved[0] == 0 && moved[1] >= 2 && moved[2] == 0 && moved[3] >= 2,
        "{moved:?}"
    );
}
