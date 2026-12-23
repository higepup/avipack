//! Reads generated test models (.blend, FBX, glTF, GLB) through the real Blender (plan/005). Skipped (passes with
//! a note) when no supported Blender is installed; `AVIPACK_BLENDER` points the tests at a specific executable.
//!
//! The models are made once per test run by `tests/blender/make_model.py` in Cargo's test temp folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use avipack_core::derive::{self, DeriveError, Request, Step};
use avipack_core::derived::{ModelData, ModelKind, RenderMethod, SkipReason};
use avipack_core::model::{self, ModelDerive, wireframe};
use avipack_core::storage::InputRecord;
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use serde_json::json;

const MAKE_MODEL: Script<'static> = Script {
    name: "make_model.py",
    code: include_str!("blender/make_model.py"),
};

fn blender_exe() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let exe = FOUND.get_or_init(|| {
        let override_path = std::env::var_os("AVIPACK_BLENDER").map(PathBuf::from);
        discover::discover(
            Tool::Blender,
            &SearchEnv::current(),
            override_path.as_deref(),
        )
        .chosen()
        .filter(|i| i.support == Support::Supported)
        .map(|i| i.exe.clone())
    });
    if exe.is_none() {
        eprintln!("skipped: no Blender 5.x found");
    }
    exe.clone()
}

/// The generated models: kind -> path. Made once; every test copies what it uses.
fn models() -> Option<&'static BTreeMap<String, PathBuf>> {
    static MODELS: OnceLock<BTreeMap<String, PathBuf>> = OnceLock::new();
    static LOCK: Mutex<()> = Mutex::new(());
    let exe = blender_exe()?;
    let _guard = LOCK.lock().unwrap();
    Some(MODELS.get_or_init(|| {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blender_derive");
        let _ = std::fs::remove_dir_all(&root);
        let (out, work) = (root.join("models"), root.join("work"));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        let blender = Blender::new(exe);
        let mut paths: BTreeMap<String, PathBuf> = blender
            .run(
                &MAKE_MODEL,
                None,
                &json!({"dir": out}),
                &work,
                &RunOptions::default(),
            )
            .unwrap()
            .result;
        let stat: BTreeMap<String, PathBuf> = blender
            .run(
                &MAKE_MODEL,
                None,
                &json!({"dir": out, "static": true}),
                &work,
                &RunOptions::default(),
            )
            .unwrap()
            .result;
        paths.insert("static".into(), stat["blend"].clone());
        paths
    }))
}

/// A copy of a generated model in its own folder (so a test can check nothing is written next to it).
fn copy_model(kind: &str) -> Option<(tempfile::TempDir, PathBuf)> {
    let src = models()?.get(kind).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let dst = dir.path().join(src.file_name().unwrap());
    std::fs::copy(src, &dst).unwrap();
    if kind == "gltf" {
        // the .gltf's buffer file
        let bin = src.with_extension("bin");
        std::fs::copy(&bin, dir.path().join(bin.file_name().unwrap())).unwrap();
    }
    Some((dir, dst))
}

fn derive_model(path: &Path) -> ModelDerive {
    let work = tempfile::tempdir().unwrap();
    model::derive(
        &Blender::new(blender_exe().unwrap()),
        path,
        work.path(),
        &RunOptions::default(),
    )
    .unwrap()
}

fn mesh<'a>(m: &'a ModelData, name: &str) -> &'a avipack_core::derived::Mesh {
    m.meshes
        .iter()
        .find(|x| x.name == name)
        .unwrap_or_else(|| panic!("no mesh {name} in {:?}", m.meshes))
}

fn mesh_names(m: &ModelData) -> Vec<&str> {
    let mut v: Vec<&str> = m.meshes.iter().map(|x| x.name.as_str()).collect();
    v.sort();
    v
}

fn skipped(m: &ModelData, name: &str) -> Option<SkipReason> {
    m.skipped_objects
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.reason)
}

fn codes(d: &ModelDerive) -> Vec<&str> {
    d.warnings.iter().map(|w| w.code.as_str()).collect()
}

/// What every input kind must agree on.
fn check_common(m: &ModelData) {
    assert_eq!(mesh_names(m), ["Body", "Hat", "Hidden"]);
    let arm = m.armature.as_ref().unwrap();
    assert_eq!(arm.name, "Armature");
    let bones: Vec<(&str, Option<&str>)> = arm
        .bones
        .iter()
        .map(|b| (b.name.as_str(), b.parent.as_deref()))
        .collect();
    assert_eq!(
        bones,
        [
            ("Hips", None),
            ("Spine", Some("Hips")),
            ("Head", Some("Spine"))
        ]
    );
    let head = arm.bones[2].head;
    assert!((head[2] - 1.5).abs() < 1e-3, "{head:?}");
    // task 081: every bone's rest axes, unit length and at right angles
    for b in &arm.bones {
        let [x, y] = b.axes.unwrap_or_else(|| panic!("{} has no axes", b.name));
        let dot = |a: [f32; 3], c: [f32; 3]| a[0] * c[0] + a[1] * c[1] + a[2] * c[2];
        assert!(
            (dot(x, x) - 1.0).abs() < 1e-3 && (dot(y, y) - 1.0).abs() < 1e-3,
            "{b:?}"
        );
        assert!(dot(x, y).abs() < 1e-3, "{b:?}");
    }

    let body = mesh(m, "Body");
    assert_eq!(
        body.material_slots,
        [Some("Skin".to_owned()), Some("Cloth".to_owned())]
    );
    let keys: Vec<(&str, bool, Option<&str>, bool)> = body
        .shape_keys
        .iter()
        .map(|k| {
            (
                k.name.as_str(),
                k.separator,
                k.section.as_deref(),
                k.moves_vertices,
            )
        })
        .collect();
    assert_eq!(
        keys,
        [
            ("---- Face ----", true, Some("Face"), false),
            ("smile", false, Some("Face"), true),
            ("flat", false, Some("Face"), false),
            ("Shirt_off", false, Some("Face"), true),
        ]
    );
    assert_eq!(body.triangles, 12);
    assert_eq!(body.uv_layers.len(), 2);
    assert_eq!(body.parent.as_deref(), Some("Armature"));
    assert_eq!(mesh(m, "Hat").material_slots, [Some("Skin".to_owned())]);

    let mut materials: Vec<&str> = m.materials.iter().map(|x| x.name.as_str()).collect();
    materials.sort();
    assert_eq!(materials, ["Cloth", "Skin"]);
    assert_eq!(skipped(m, "Other"), Some(SkipReason::OtherArmature));
    assert_eq!(skipped(m, "Prop"), Some(SkipReason::UnrelatedMesh));
}

fn material<'a>(m: &'a ModelData, name: &str) -> &'a avipack_core::derived::Material {
    m.materials.iter().find(|x| x.name == name).unwrap()
}

fn fingerprint(path: &Path) -> (String, SystemTime, Vec<PathBuf>) {
    let hash = InputRecord::from_path(path).unwrap().hash;
    let mtime = std::fs::metadata(path).unwrap().modified().unwrap();
    let mut files: Vec<PathBuf> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    (hash, mtime, files)
}

#[test]
fn blend_and_its_material_preview_are_read_and_it_is_never_saved() {
    let Some((_dir, blend)) = copy_model("blend") else {
        return;
    };
    let before = fingerprint(&blend);
    let (d, _cache, preview) = derive_with_preview(&blend);
    // Same bytes, same mtime, and nothing new next to it (no .blend1 backup, no autosave).
    assert_eq!(fingerprint(&blend), before);
    check_preview("blend", &blend, &preview);

    let m = &d.model;
    assert_eq!(m.kind, ModelKind::Blend);
    check_common(m);
    // the bones point up the model as they were made (Y along the bone)
    for b in &m.armature.as_ref().unwrap().bones {
        let y = b.axes.unwrap()[1];
        assert!((y[2] - 1.0).abs() < 1e-3, "{b:?}");
    }
    assert_eq!(mesh(m, "Body").uv_layers, ["UVMap", "UVSecond"]);
    assert_eq!(mesh(m, "Body").vertices, 8);
    assert!(mesh(m, "Hidden").hidden);
    assert!(!mesh(m, "Body").hidden);
    assert_eq!(mesh(m, "Hat").parent.as_deref(), Some("Armature"));
    assert!(!material(m, "Skin").double_sided);
    assert_eq!(material(m, "Skin").render_method, RenderMethod::Dithered);
    assert!(material(m, "Cloth").double_sided);
    assert_eq!(material(m, "Cloth").render_method, RenderMethod::Blended);
    assert_eq!(skipped(m, "WGT_head"), Some(SkipReason::Helper));
    assert_eq!(skipped(m, "Camera"), Some(SkipReason::NotExportable));
    assert_eq!(skipped(m, "Point"), Some(SkipReason::NotExportable));
    assert_eq!(codes(&d), ["warn-blender-several-armatures"]);
    assert_eq!(d.warnings[0].args["armature"], "Armature");
}

#[test]
fn fbx_and_its_material_preview_are_read_on_an_empty_scene() {
    let Some((_dir, fbx)) = copy_model("fbx") else {
        return;
    };
    let before = fingerprint(&fbx);
    let (d, _cache, preview) = derive_with_preview(&fbx);
    assert_eq!(fingerprint(&fbx), before);
    check_preview("fbx", &fbx, &preview);
    let m = &d.model;
    assert_eq!(m.kind, ModelKind::Fbx);
    // Nothing of the factory scene (Cube, its material) is left.
    assert!(skipped(m, "Cube").is_none());
    check_common(m);
    assert_eq!(mesh(m, "Body").uv_layers, ["UVMap", "UVSecond"]);
    // FBX has no culling / blend information: single-sided, unknown, with a notice.
    assert!(m.materials.iter().all(|x| !x.double_sided));
    assert!(
        m.materials
            .iter()
            .all(|x| x.render_method == RenderMethod::Unknown)
    );
    // The light in the file imports despite Blender 5.1's importer bug (see derive.py).
    assert_eq!(skipped(m, "Point"), Some(SkipReason::NotExportable));
    assert!(codes(&d).contains(&"warn-blender-fbx-material-settings"));
}

fn check_gltf(kind: &str, expected: ModelKind) {
    let Some((_dir, path)) = copy_model(kind) else {
        return;
    };
    let d = derive_model(&path);
    let m = &d.model;
    assert_eq!(m.kind, expected);
    check_common(m);
    let body = mesh(m, "Body");
    // UV names are not stored: the importer's own names, matched by order.
    assert_eq!(body.uv_layers, ["UVMap", "UVMap.001"]);
    // Vertices are split at seams; triangles are what to compare.
    assert!(body.vertices > 8, "{}", body.vertices);
    assert_eq!(body.triangles, 12);
    // The importer's helper in glTF_not_exported is not exported.
    let helpers: Vec<&str> = m
        .skipped_objects
        .iter()
        .filter(|s| s.reason == SkipReason::Helper)
        .map(|s| s.name.as_str())
        .collect();
    assert!(
        !helpers.is_empty() && helpers.iter().all(|h| h.starts_with("Icosphere")),
        "{helpers:?}"
    );
    assert!(material(m, "Cloth").double_sided);
    assert!(!material(m, "Skin").double_sided);
    assert!(codes(&d).contains(&"warn-blender-gltf-uv-names"));
}

#[test]
fn gltf_quirks() {
    check_gltf("gltf", ModelKind::Gltf);
}

#[test]
fn glb_quirks() {
    check_gltf("glb", ModelKind::Glb);
}

#[test]
fn model_without_armature_exports_every_mesh() {
    let Some((_dir, blend)) = copy_model("static") else {
        return;
    };
    let d = derive_model(&blend);
    assert!(d.model.armature.is_none());
    assert_eq!(mesh_names(&d.model), ["Prop"]);
    assert_eq!(
        codes(&d),
        ["warn-blender-no-armature", "warn-blender-mesh-no-material"]
    );
}

/// The derive of `path` that also writes the material preview (into a cache folder of its own, not next to the
/// input): one Blender run checks both the model data and the preview (task 133).
fn derive_with_preview(path: &Path) -> (ModelDerive, tempfile::TempDir, PathBuf) {
    let cache = tempfile::tempdir().unwrap();
    let file = cache.path().join("preview").join("x.wire");
    let work = tempfile::tempdir().unwrap();
    let d = model::derive_with_preview(
        &Blender::new(blender_exe().unwrap()),
        path,
        work.path(),
        &RunOptions::default(),
        Some(&file),
        &Default::default(),
    )
    .unwrap();
    (d, cache, file)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let len = dot(v, v).sqrt();
    v.map(|c| c / len)
}

/// Task 049: the material preview the derive script writes: per material the edges of its faces, in world space
/// (metres), from every exported mesh with that material; nothing of skipped objects.
fn check_preview(kind: &str, path: &Path, file: &Path) {
    let w = wireframe::read(file).unwrap();
    let mut names: Vec<&str> = w.materials.iter().map(|m| m.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["Cloth", "Skin"], "{kind}");
    let get = |n: &str| w.materials.iter().find(|m| m.name == n).unwrap();
    // Cloth: half the faces of Body (a 0.5 m cube at 1.2 m: three faces with 9 or 10 edges) and all of Hidden
    // (a 0.3 m cube at 1 m, 12 edges)
    let cloth = get("Cloth");
    assert!(
        (21..=22).contains(&cloth.edges.len()),
        "{kind}: {} edges",
        cloth.edges.len()
    );
    let b = cloth.bounds().unwrap();
    let near = |a: [f32; 3], e: [f32; 3]| a.iter().zip(e).all(|(x, y)| (x - y).abs() < 1e-3);
    assert!(near(b.min, [-0.25, -0.25, 0.85]), "{kind}: {b:?}");
    assert!(near(b.max, [0.25, 0.25, 1.45]), "{kind}: {b:?}");
    // Skin: the other half of Body and the whole Hat (the Prop and the bone shape are not exported)
    let skin = get("Skin");
    assert!(
        skin.edges.len() >= 9 + 12,
        "{kind}: {} edges",
        skin.edges.len()
    );
    let s = skin.bounds().unwrap();
    assert!(s.max[0] < 0.3 && s.min[0] > -0.3, "{kind}: {s:?}");
    // every edge joins two different points
    for m in &w.materials {
        assert!(m.edges.iter().all(|[a, b]| a != b));
    }
    // the surface (task 051): the same faces as triangles with a UV per corner, in the same place
    let sf = &cloth.surface;
    assert!(
        sf.triangles.len() >= 3 * 2 + 12,
        "{kind}: {}",
        sf.triangles.len()
    );
    assert_eq!(sf.positions.len(), sf.uvs.len());
    let sb = wireframe::Bounds::of(&sf.positions).unwrap();
    assert!(near(sb.min, b.min) && near(sb.max, b.max), "{kind}: {sb:?}");
    assert!(sf.uvs.iter().flatten().all(|v| v.is_finite()));
    assert!(wireframe::is_current(file));
    // the normals (task 165): Body's faces flat, the mirrored Hat smooth, Hidden smooth with a sharp top; always on
    // the side the triangle's winding gives
    let corners = |material: &wireframe::MaterialWire, mesh: &str| {
        let sf = material.of_meshes(|m| m == mesh).unwrap().surface;
        assert_eq!(sf.normals.len(), sf.positions.len(), "{kind}: {mesh}");
        let centre = wireframe::Bounds::of(&sf.positions).unwrap().center();
        let mut out = Vec::new();
        for t in &sf.triangles {
            let [a, b, c] = t.map(|i| sf.positions[i as usize]);
            let (u, v) = (
                [0, 1, 2].map(|i| b[i] - a[i]),
                [0, 1, 2].map(|i| c[i] - a[i]),
            );
            let face = unit([
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ]);
            for i in t {
                let n = sf.normals[*i as usize].map(|c| f32::from(c) / 32767.0);
                let p = sf.positions[*i as usize];
                let out_ = unit([0, 1, 2].map(|i| p[i] - centre[i]));
                assert!(dot(n, face) > 0.5, "{kind}: {mesh} {n:?} {face:?}");
                out.push((n, face, out_));
            }
        }
        assert!(!out.is_empty());
        out
    };
    let same = |a: [f32; 3], b: [f32; 3]| dot(a, b) > 0.999;
    for m in [cloth, skin] {
        for (n, face, _) in corners(m, "Body") {
            assert!(same(n, face), "{kind}: flat {n:?} {face:?}");
        }
    }
    for (n, _, out) in corners(skin, "Hat") {
        // from the centre, or to it where the mirrored faces wind that way
        assert!(dot(n, out).abs() > 0.999, "{kind}: smooth {n:?} {out:?}");
    }
    for (n, face, out) in corners(cloth, "Hidden") {
        let want = if face[2] > 0.9 {
            face
        } else if out[2] > 0.0 {
            // the sides meet smoothly under the sharp rim
            unit([out[0], out[1], 0.0])
        } else {
            out
        };
        assert!(same(n, want), "{kind}: sharp {n:?} {want:?}");
    }
    // the bone weights (task 114): Body is all Spine, Hidden all Hips, the Hat (bone-parented) has none
    let cw = &cloth.weights;
    assert_eq!(cw.points.len(), cloth.positions.len(), "{kind}");
    let (spine, hips) = (cw.pick(|b| b == "Spine"), cw.pick(|b| b == "Hips"));
    for (i, p) in cloth.positions.iter().enumerate() {
        let w = if p[0].abs() < 0.2 { &hips } else { &spine };
        assert!((cw.of(i, w) - 1.0).abs() < 1e-3, "{kind}: point {i} {p:?}");
    }
    let sw = &skin.weights;
    let spine = sw.pick(|b| b == "Spine");
    let unweighted = (0..skin.positions.len())
        .filter(|&i| sw.of(i, &spine) == 0.0)
        .count();
    assert_eq!(unweighted, 8, "{kind}: the hat's corners");
    // the shape keys (task 103): Body's own vertices, `smile` moves vertex 0 up 0.1 m, `Shirt_off` vertex 1 by
    // -0.05 m in x, `flat` moves nothing
    let body = w
        .keys
        .iter()
        .find(|k| k.mesh == "Body")
        .expect("Body's keys");
    let key = |n: &str| body.keys.iter().find(|k| k.name == n).unwrap();
    let smile = key("smile");
    assert_eq!(smile.moved.len(), 1, "{kind}");
    assert!(
        near(smile.moved[0].1, [0.0, 0.0, 0.1]),
        "{kind}: {:?}",
        smile.moved
    );
    let shirt = key("Shirt_off");
    assert_eq!(shirt.moved.len(), 1, "{kind}");
    assert!(
        near(shirt.moved[0].1, [-0.05, 0.0, 0.0]),
        "{kind}: {:?}",
        shirt.moved
    );
    assert!(key("flat").moved.is_empty());
    assert!(!w.keys.iter().any(|k| k.mesh == "Hat"));
    // the basis in world space, as the wire
    let kb = wireframe::Bounds::of(&body.positions).unwrap();
    assert!(
        near(kb.min, [-0.25, -0.25, 0.95]) && near(kb.max, [0.25, 0.25, 1.45]),
        "{kind}: {kb:?}"
    );
    // nothing is written next to the input
    assert!(!path.with_extension("wire").exists());
}

#[test]
fn material_preview_applies_modifiers_but_not_the_armature() {
    let Some((dir, blend)) = copy_model("blend") else {
        return;
    };
    // a copy of the model with a Mirror on Hat (mirrored at x = 0.5 in world space: it doubles) and the
    // armature posed (the preview stays in rest pose)
    let made = dir.path().join("mirrored.blend");
    let work = tempfile::tempdir().unwrap();
    Blender::new(blender_exe().unwrap())
        .run::<_, serde_json::Value>(
            &Script {
                name: "mirror.py",
                code: r#"
import bpy
def main(args):
    hat = bpy.data.objects["Hat"]
    empty = bpy.data.objects.new("MirrorAt", None)
    bpy.context.scene.collection.objects.link(empty)
    empty.location = (0.5, 0, 0)
    mod = hat.modifiers.new("Mirror", "MIRROR")
    mod.mirror_object = empty
    arm = bpy.data.objects["Armature"]
    arm.pose.bones["Spine"].location = (0, 0, 0.5)
    bpy.ops.wm.save_as_mainfile(filepath=args["out"])
    return None
"#,
            },
            Some(&blend),
            &json!({"out": made}),
            work.path(),
            &RunOptions::default(),
        )
        .unwrap();
    let file = dir.path().join("mirrored.wire");
    let work = tempfile::tempdir().unwrap();
    model::derive_with_preview(
        &Blender::new(blender_exe().unwrap()),
        &made,
        work.path(),
        &RunOptions::default(),
        Some(&file),
        &Default::default(),
    )
    .unwrap();
    let w = wireframe::read(&file).unwrap();
    let skin = w.materials.iter().find(|m| m.name == "Skin").unwrap();
    let b = skin.bounds().unwrap();
    // the hat's mirrored copy reaches past x = 0.5; Body (deformed by Spine) stays at rest (top at 1.45 m)
    assert!(b.max[0] > 0.7, "{b:?}");
    let cloth = w.materials.iter().find(|m| m.name == "Cloth").unwrap();
    assert!((cloth.bounds().unwrap().max[2] - 1.45).abs() < 1e-3);
}

fn request(model: &Path, cache: &Path) -> Request {
    Request {
        model: Some(model.to_owned()),
        blender: blender_exe(),
        cache_dir: cache.to_owned(),
        avatar_name: "Avatar".into(),
        ..Request::default()
    }
}

#[test]
fn unchanged_model_is_not_read_again() {
    let Some((dir, blend)) = copy_model("blend") else {
        return;
    };
    let cache = dir.path().join("cache");
    let cancel = Arc::new(AtomicBool::new(false));
    let mut steps = Vec::new();
    let first = derive::run(&request(&blend, &cache), &cancel, &mut |f, s| {
        assert!((0.0..=1.0).contains(&f));
        steps.push(s);
    })
    .unwrap();
    assert!(first.model_read);
    assert!(
        steps
            .iter()
            .any(|s| matches!(s, Step::Model(p, _) if *p == blend))
    );
    assert!(
        !cache.join("derive").exists(),
        "work folder removed after a run"
    );
    let codes: Vec<&str> = first
        .derived
        .warnings
        .iter()
        .map(|w| w.code.as_str())
        .filter(|c| *c != avipack_core::textures::assign::codes::MATERIAL_NO_TEXTURES)
        .collect();
    assert_eq!(
        codes,
        ["warn-blender-several-armatures", "warn-no-unity-project"]
    );
    // no texture inputs: every material is listed without textures
    let model = first.derived.model.as_ref().unwrap();
    assert_eq!(first.derived.assignments.len(), model.materials.len());

    let mut req = request(&blend, &cache);
    req.previous_inputs = first.inputs.clone();
    req.previous = Some(first.derived.clone());
    req.blender = Some(dir.path().join("not-used.exe")); // Blender must not even be looked for
    let mut steps = Vec::new();
    let second = derive::run(&req, &cancel, &mut |_, s| steps.push(s)).unwrap();
    assert!(!second.model_read);
    assert!(
        steps
            .iter()
            .any(|s| matches!(s, Step::ModelUnchanged(p, _) if *p == blend))
    );
    assert!(!steps.contains(&Step::FindingBlender));
    assert_eq!(second.derived.model, first.derived.model);
    assert_eq!(second.derived.warnings, first.derived.warnings);
    assert_eq!(second.inputs, first.inputs);

    // A changed file is read again.
    std::fs::copy(models().unwrap()["static"].as_path(), &blend).unwrap();
    req.blender = blender_exe();
    let third = derive::run(&req, &cancel, &mut |_, _| {}).unwrap();
    assert!(third.model_read);
    assert_eq!(mesh_names(third.derived.model.as_ref().unwrap()), ["Prop"]);
}

#[test]
fn cancel_stops_a_running_blender() {
    let Some((dir, fbx)) = copy_model("fbx") else {
        return;
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let start = Instant::now();
    let r = derive::run(
        &request(&fbx, &dir.path().join("cache")),
        &cancel,
        &mut |_, s| {
            if matches!(s, Step::Model(..)) {
                // Cancel shortly after Blender started.
                let flag = flag.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(300));
                    flag.store(true, Ordering::Relaxed);
                });
            }
        },
    );
    assert!(matches!(r, Err(DeriveError::Cancelled)), "{r:?}");
    assert!(start.elapsed() < Duration::from_secs(60));
}

#[test]
fn open_blend_is_noticed() {
    let Some((_dir, blend)) = copy_model("blend") else {
        return;
    };
    assert!(!model::open_in_blender(&blend));
    let mut child = std::process::Command::new(blender_exe().unwrap())
        .args(["-b", "--factory-startup", "-Y"])
        .arg(&blend)
        .args(["--python-expr", "import time; time.sleep(60)"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let mut found = false;
    while start.elapsed() < Duration::from_secs(20) {
        if model::open_in_blender(&blend) {
            found = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let while_open = found.then(|| derive_model(&blend));
    let _ = child.kill();
    let _ = child.wait();
    assert!(found, "a Blender with the file on its command line");
    assert_eq!(codes(&while_open.unwrap())[0], model::WARN_FILE_OPEN);
    assert!(!model::open_in_blender(&blend));
}

/// A material over `MAX_TRIANGLES` is simplified, not thinned: its surface stays closed (no holes), while a small
/// material on the same object keeps every triangle.
#[test]
fn a_dense_material_preview_is_simplified_without_holes() {
    let Some(exe) = blender_exe() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let made = dir.path().join("dense.blend");
    let work = tempfile::tempdir().unwrap();
    let small: u64 = Blender::new(exe.clone())
        .run::<_, u64>(
            &Script {
                name: "dense.py",
                code: r#"
import bpy
def main(args):
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=320, ring_count=160, radius=1.0)
    o = bpy.context.active_object
    o.name = "Ball"
    o.data.shade_smooth()
    for n in ("Dense", "Cap"):
        o.data.materials.append(bpy.data.materials.new(n))
    small = 0
    for p in o.data.polygons:
        if p.center.z > 0.98:
            p.material_index = 1
            small += len(p.vertices) - 2
    bpy.ops.wm.save_as_mainfile(filepath=args["out"])
    return small
"#,
            },
            None,
            &json!({"out": made}),
            work.path(),
            &RunOptions::default(),
        )
        .unwrap()
        .result;
    let file = dir.path().join("dense.wire");
    model::derive_with_preview(
        &Blender::new(exe),
        &made,
        work.path(),
        &RunOptions::default(),
        Some(&file),
        &Default::default(),
    )
    .unwrap();
    let w = wireframe::read(&file).unwrap();
    let dense = &w
        .materials
        .iter()
        .find(|m| m.name == "Dense")
        .unwrap()
        .surface;
    let n = dense.triangles.len();
    assert!(
        n <= wireframe::MAX_TRIANGLES && n > wireframe::MAX_TRIANGLES / 2,
        "{n}"
    );
    // still smooth (task 165): the normals of a ball point from its centre
    for (p, n) in dense.positions.iter().zip(&dense.normals) {
        assert!(dot(unit(*p), unit(n.map(f32::from))) > 0.99, "{p:?} {n:?}");
    }
    assert_eq!(dense.normals.len(), dense.positions.len());
    // welded by place, every edge has two triangles except along the cap's border
    let key = |i: u32| dense.positions[i as usize].map(|c| (c * 1e4).round() as i64);
    let mut edges: BTreeMap<_, u32> = BTreeMap::new();
    for t in &dense.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (a, b) = (key(a), key(b));
            *edges
                .entry(if a < b { (a, b) } else { (b, a) })
                .or_default() += 1;
        }
    }
    let open = edges.values().filter(|c| **c == 1).count();
    assert!(open < 2_000, "{open} open edges of {}", edges.len());
    let cap = &w
        .materials
        .iter()
        .find(|m| m.name == "Cap")
        .unwrap()
        .surface;
    assert_eq!(cap.triangles.len() as u64, small);
}
