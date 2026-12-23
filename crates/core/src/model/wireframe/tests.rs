use std::collections::BTreeMap;

use super::*;
use crate::derived::{AdditionalModel, ModelData, ModelKind};
use crate::storage::InputRecord;

fn cube(name: &str, offset: f32) -> MaterialWire {
    let mut positions = Vec::new();
    for i in 0..8u32 {
        positions.push([
            offset + (i & 1) as f32,
            ((i >> 1) & 1) as f32,
            ((i >> 2) & 1) as f32,
        ]);
    }
    let mut edges = Vec::new();
    for a in 0..8u32 {
        for bit in [1, 2, 4] {
            let b = a | bit;
            if b != a {
                edges.push([a, b]);
            }
        }
    }
    // the bottom face as two triangles with UVs
    let surface = Surface {
        positions: vec![
            [offset, 0.0, 0.0],
            [offset + 1.0, 0.0, 0.0],
            [offset + 1.0, 1.0, 0.0],
            [offset, 1.0, 0.0],
        ],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        // smooth over the front edge
        normals: vec![
            [0, -23170, -23170],
            [0, -23170, -23170],
            [0, 0, -32767],
            [0, 0, -32767],
        ],
    };
    // one mesh, named after the material with "Mesh" after it
    let parts = vec![MeshPart {
        mesh: format!("{name}Mesh"),
        edges: 12,
        triangles: 2,
    }];
    MaterialWire {
        name: name.into(),
        positions,
        edges,
        surface,
        parts,
        weights: Weights::default(),
    }
}

/// `cube`'s points weighted: the bottom four all to `bottom`, the top four half `bottom`, half `top`.
fn weighted(name: &str, offset: f32, bottom: &str, top: &str) -> MaterialWire {
    let mut c = cube(name, offset);
    c.weights = Weights {
        bones: vec![bottom.into(), top.into()],
        points: (0..8)
            .map(|i| {
                if i & 4 == 0 {
                    [(0, 255), (NO_BONE, 0), (NO_BONE, 0), (NO_BONE, 0)]
                } else {
                    [(0, 128), (1, 127), (NO_BONE, 0), (NO_BONE, 0)]
                }
            })
            .collect(),
    };
    c
}

#[test]
fn weights_round_trip_append_and_thin() {
    let w = Wireframe {
        keys: Vec::new(),
        materials: vec![weighted("Body", 0.0, "Hips", "Tail"), cube("Hair", 3.0)],
    };
    assert_eq!(parse(&encode(&w)).unwrap(), w);
    // joined: the unweighted cube gets empty points, a second weighted one its bones joined by name
    let mut a = cube("A", 0.0);
    a.append(&weighted("A", 2.0, "Tail", "Tail2"));
    assert_eq!(a.weights.points.len(), a.positions.len());
    assert_eq!(a.weights.bones, ["Tail", "Tail2"]);
    assert_eq!(a.weights.of(0, &a.weights.pick(|b| b == "Tail")), 0.0);
    a.append(&weighted("A", 4.0, "Hips", "Tail"));
    assert_eq!(a.weights.bones, ["Tail", "Tail2", "Hips"]);
    let tail = a.weights.pick(|b| b == "Tail");
    // the third cube's top points: half Hips, half Tail
    assert!((a.weights.of(16 + 4, &tail) - 127.0 / 255.0).abs() < 1e-6);
    assert_eq!(a.weights.of(8, &tail), 1.0);
    // thinned and picked meshes keep each point's weights
    let t = a.thinned(10);
    assert_eq!(t.weights.points.len(), t.positions.len());
    let m = a.of_meshes(|_| true).unwrap();
    assert_eq!(m.weights.points.len(), m.positions.len());
    let sum = |w: &MaterialWire| -> f32 {
        let tail = w.weights.pick(|b| b == "Tail");
        (0..w.positions.len()).map(|i| w.weights.of(i, &tail)).sum()
    };
    assert!((sum(&m) - sum(&a)).abs() < 1e-4);
}

#[test]
fn version_1_files_read_without_surfaces_and_are_not_current() {
    let dir = tempfile::tempdir().unwrap();
    // version 1: the same bytes without the surface part
    let mut w = sample();
    for m in &mut w.materials {
        m.surface = Surface::default();
        m.parts.clear();
    }
    let mut old = Vec::new();
    old.extend_from_slice(MAGIC);
    old.extend_from_slice(&1u32.to_le_bytes());
    old.extend_from_slice(&(w.materials.len() as u32).to_le_bytes());
    for m in &w.materials {
        old.extend_from_slice(&(m.name.len() as u32).to_le_bytes());
        old.extend_from_slice(m.name.as_bytes());
        old.extend_from_slice(&(m.positions.len() as u32).to_le_bytes());
        old.extend_from_slice(&(m.edges.len() as u32).to_le_bytes());
        for c in m.positions.iter().flatten() {
            old.extend_from_slice(&c.to_le_bytes());
        }
        for i in m.edges.iter().flatten() {
            old.extend_from_slice(&i.to_le_bytes());
        }
    }
    assert_eq!(parse(&old).unwrap(), w);
    let path = dir.path().join("old.wire");
    std::fs::write(&path, &old).unwrap();
    assert!(!is_current(&path));
    write(&path, &sample()).unwrap();
    assert!(is_current(&path));
    assert!(!is_current(&dir.path().join("missing.wire")));
}

/// Task 165: a version 8 file (no normals) still reads, its faces without normals.
#[test]
fn version_8_files_read_without_normals() {
    let mut w = sample();
    w.materials.truncate(1);
    let sf = &mut w.materials[0].surface;
    sf.normals.clear();
    let mut old = encode(&w);
    old[4..8].copy_from_slice(&8u32.to_le_bytes());
    // the count of normals (0) comes after the triangles
    let last: Vec<u8> = w.materials[0].surface.triangles[1]
        .iter()
        .flat_map(|i| i.to_le_bytes())
        .collect();
    let at = old.windows(12).position(|b| b == last).unwrap() + 12;
    old.drain(at..at + 4);
    assert_eq!(parse(&old).unwrap(), w);
}

/// Task 165: the normals stay with their vertices when surfaces are put together (one without gets none) and picked.
#[test]
fn normals_stay_with_their_vertices() {
    let with = cube("A", 0.0);
    let mut without = cube("A", 2.0);
    without.surface.normals.clear();
    without.parts[0].mesh = "Other".into();
    let four = with.surface.normals.clone();
    let none = vec![[0; 3]; 4];
    let mut a = with.clone();
    a.append(&without);
    assert_eq!(a.surface.normals, [four.clone(), none.clone()].concat());
    let mut b = without.clone();
    b.append(&with);
    assert_eq!(b.surface.normals, [none, four.clone()].concat());
    let picked = b.of_meshes(|m| m == "AMesh").unwrap();
    assert_eq!(picked.surface.normals, four);
    without.append(&without.clone());
    assert!(without.surface.normals.is_empty());
}

#[test]
fn surfaces_append_translate_and_thin_away() {
    let mut a = cube("A", 0.0);
    a.append(&cube("A", 2.0));
    assert_eq!(a.surface.triangles.len(), 4);
    assert_eq!(a.surface.triangles[2], [4, 5, 6]);
    a.translate([0.0, 0.0, 1.0]);
    assert_eq!(a.surface.positions[0], [0.0, 0.0, 1.0]);
    assert!(a.thinned(5).surface.is_empty());
    assert!(a.thinned(1000).surface.is_empty());
}

fn sample() -> Wireframe {
    Wireframe {
        keys: Vec::new(),
        materials: vec![cube("Body", 0.0), cube("Hair ✂", 3.0)],
    }
}

#[test]
fn encode_and_parse_round_trip() {
    let w = sample();
    let bytes = encode(&w);
    assert_eq!(&bytes[..4], MAGIC);
    assert_eq!(parse(&bytes).unwrap(), w);
    assert_eq!(
        parse(&encode(&Wireframe::default())).unwrap(),
        Wireframe::default()
    );
}

#[test]
fn broken_files_are_refused() {
    let bytes = encode(&sample());
    assert!(matches!(parse(b"nope"), Err(FormatError::Magic)));
    assert!(matches!(parse(b""), Err(FormatError::Magic)));
    for cut in [5, 12, 20, bytes.len() - 1] {
        assert!(
            matches!(parse(&bytes[..cut]), Err(FormatError::Truncated)),
            "cut at {cut}"
        );
    }
    let mut newer = bytes.clone();
    newer[4] = VERSION as u8 + 1;
    assert!(matches!(parse(&newer), Err(FormatError::Version(v)) if v == VERSION + 1));
    // a triangle pointing past the surface's vertices
    let mut bad = cube("x", 0.0);
    bad.surface.triangles.push([0, 1, 4]);
    let w = Wireframe {
        keys: Vec::new(),
        materials: vec![bad],
    };
    assert!(matches!(parse(&encode(&w)), Err(FormatError::Index)));
    // an edge pointing past the positions
    let mut bad = cube("x", 0.0);
    bad.edges.push([0, 8]);
    let w = Wireframe {
        keys: Vec::new(),
        materials: vec![bad],
    };
    assert!(matches!(parse(&encode(&w)), Err(FormatError::Index)));
    // a huge count can't allocate
    let mut huge = encode(&Wireframe::default());
    huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(parse(&huge), Err(FormatError::Truncated)));
}

#[test]
fn files_are_named_by_the_input_hash() {
    let p = file_path(Path::new("cache"), "blake3:ab12../cd");
    assert_eq!(p, Path::new("cache").join("preview").join("ab12cd.wire"));
}

#[test]
fn write_read_and_prune() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("avatar.fbx");
    std::fs::write(&model, b"model").unwrap();
    let mut inputs = Inputs::default();
    inputs.upsert(InputRecord::from_path(&model).unwrap());
    let kept = file_path(dir.path(), &inputs.inputs[0].hash);
    write(&kept, &sample()).unwrap();
    assert_eq!(read(&kept).unwrap(), sample());
    let old = file_path(dir.path(), "blake3:0000");
    write(&old, &Wireframe::default()).unwrap();
    prune(dir.path(), &inputs);
    assert!(kept.is_file());
    assert!(!old.exists());
    // no temp file is left
    assert_eq!(
        std::fs::read_dir(dir.path().join(FOLDER)).unwrap().count(),
        1
    );
}

#[test]
fn bounds_and_radius() {
    let b = cube("x", 0.0).bounds().unwrap();
    assert_eq!(b.min, [0.0; 3]);
    assert_eq!(b.max, [1.0; 3]);
    assert_eq!(b.center(), [0.5; 3]);
    assert!((b.radius() - 3f32.sqrt() / 2.0).abs() < 1e-6);
    assert!(MaterialWire::default().bounds().is_none());
    // positions no edge uses don't count
    let mut m = cube("x", 0.0);
    m.positions.push([100.0, 0.0, 0.0]);
    assert_eq!(m.bounds().unwrap().max, [1.0; 3]);
}

#[test]
fn thinning_keeps_an_even_spread() {
    let mut m = MaterialWire::default();
    for i in 0..1000u32 {
        m.positions.push([i as f32, 0.0, 0.0]);
        m.positions.push([i as f32, 1.0, 0.0]);
        m.edges.push([2 * i, 2 * i + 1]);
    }
    let t = m.thinned(100);
    assert_eq!(t.edges.len(), 100);
    // only the positions the kept edges use, in order
    assert_eq!(t.positions.len(), 200);
    assert_eq!(t.edges[0], [0, 1]);
    assert_eq!(t.edges[99], [198, 199]);
    assert_eq!(t.positions[198], [990.0, 0.0, 0.0]);
    assert_eq!(m.thinned(5000), m);
}

#[test]
fn files_merge_under_the_merged_names() {
    let main = sample();
    let extra = Wireframe {
        keys: Vec::new(),
        materials: vec![cube("Body", 10.0), cube("Strap", 20.0)],
    };
    let renames = BTreeMap::from([("Body".to_owned(), "Body_outfit".to_owned())]);
    let w = ModelWireframe::from_files(vec![(main, BTreeMap::new()), (extra, renames)]);
    let names: Vec<&str> = w.materials.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Body", "Hair ✂", "Body_outfit", "Strap"]);
    assert_eq!(
        w.material("Body_outfit").unwrap().bounds().unwrap().min[0],
        10.0
    );
    assert_eq!(w.context.edges.len(), 48);
    // a name that comes twice gets both parts
    let twice = ModelWireframe::from_files(vec![
        (sample(), BTreeMap::new()),
        (
            Wireframe {
                keys: Vec::new(),
                materials: vec![cube("Body", 5.0)],
            },
            BTreeMap::new(),
        ),
    ]);
    let body = twice.material("Body").unwrap();
    assert_eq!(body.edges.len(), 24);
    assert_eq!(body.bounds().unwrap().max[0], 6.0);
}

#[test]
fn the_context_is_capped() {
    let mut big = MaterialWire {
        name: "Big".into(),
        ..Default::default()
    };
    for i in 0..(CONTEXT_EDGES as u32 + 500) {
        big.positions.push([i as f32, 0.0, 0.0]);
        big.edges.push([i, i]);
    }
    let w = ModelWireframe::from_files(vec![(
        Wireframe {
            keys: Vec::new(),
            materials: vec![big],
        },
        BTreeMap::new(),
    )]);
    assert_eq!(w.context.edges.len(), CONTEXT_EDGES);
    assert_eq!(w.materials[0].edges.len(), CONTEXT_EDGES + 500);
}

#[test]
fn for_model_reads_main_and_additional_files() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("cache");
    let model = dir.path().join("avatar.blend");
    let hat = dir.path().join("hat.fbx");
    std::fs::write(&model, b"m").unwrap();
    std::fs::write(&hat, b"h").unwrap();
    let mut inputs = Inputs::default();
    inputs.upsert(InputRecord::from_path(&model).unwrap());
    inputs.upsert(InputRecord::from_path(&hat).unwrap());
    let derived = DerivedData {
        additional_models: vec![AdditionalModel {
            path: hat.to_string_lossy().into_owned(),
            mode: Default::default(),
            bone: None,
            attached_to: None,
            offset: [0.0; 3],
            scene: None,
            data: ModelData {
                glb: None,
                kind: ModelKind::Fbx,
                armature: None,
                meshes: vec![],
                materials: vec![],
                skipped_objects: vec![],
                collections: Vec::new(),
            },
            warnings: vec![],
            meshes: Default::default(),
            materials: BTreeMap::from([("Body".to_owned(), "Body_hat".to_owned())]),
            bones: Default::default(),
            humanoid_bones: Default::default(),
            placed_bones: Default::default(),
            added_bones: vec![],
        }],
        ..Default::default()
    };
    // nothing written yet: no preview
    assert!(for_model(&cache, &inputs, &model, &derived).is_none());
    write(&file_path(&cache, &inputs.inputs[0].hash), &sample()).unwrap();
    // the additional model's file is missing: the main model alone
    let w = for_model(&cache, &inputs, &model, &derived).unwrap();
    assert_eq!(w.materials.len(), 2);
    write(
        &file_path(&cache, &inputs.inputs[1].hash),
        &Wireframe {
            keys: Vec::new(),
            materials: vec![cube("Body", 4.0)],
        },
    )
    .unwrap();
    let w = for_model(&cache, &inputs, &model, &derived).unwrap();
    assert!(w.material("Body_hat").is_some());
    assert_eq!(w.material("Body").unwrap().edges.len(), 12);
    let hat_min = |w: &ModelWireframe| w.material("Body_hat").unwrap().bounds().unwrap().min;
    assert_eq!(hat_min(&w), [4.0, 0.0, 0.0]);
    // the hat's mesh keeps its name; a renamed one gets the merged name (task 062)
    assert_eq!(w.material("Body_hat").unwrap().parts[0].mesh, "BodyMesh");
    let mut renamed = derived.clone();
    renamed.additional_models[0].meshes =
        BTreeMap::from([("BodyMesh".to_owned(), "BodyMesh.001".to_owned())]);
    let w2 = for_model(&cache, &inputs, &model, &renamed).unwrap();
    assert_eq!(
        w2.material("Body_hat").unwrap().parts[0].mesh,
        "BodyMesh.001"
    );
    assert_eq!(w2.material("Body").unwrap().parts[0].mesh, "BodyMesh");

    // the offset moves the additional model's part (task 050), not the main model's
    let mut moved = derived.clone();
    moved.additional_models[0].offset = [0.0, 0.5, -1.0];
    let w = for_model(&cache, &inputs, &model, &moved).unwrap();
    assert_eq!(hat_min(&w), [4.0, 0.5, -1.0]);
    assert_eq!(w.material("Body").unwrap().bounds().unwrap().min, [0.0; 3]);

    // one file alone, not moved
    let hat_wire = for_input(&cache, &inputs, &hat).unwrap();
    assert_eq!(hat_wire.materials[0].name, "Body");
    assert_eq!(hat_wire.whole(5).edges.len(), 5);
    assert!(for_input(&cache, &inputs, &dir.path().join("other.fbx")).is_none());
}

const LENSES: [Lens; 2] = [Lens::Perspective, Lens::Orthographic];

fn unit_view() -> View {
    View::framed(Bounds {
        min: [-1.0; 3],
        max: [1.0; 3],
    })
}

#[test]
fn framing_centres_the_material() {
    let v = View::framed(cube("x", 3.0).bounds().unwrap());
    assert_eq!(v.center, [3.5, 0.5, 0.5]);
    let p = v.project(v.center, [200.0, 100.0]);
    assert!((p.x - 100.0).abs() < 1e-4 && (p.y - 50.0).abs() < 1e-4);
    assert!(p.depth.abs() < 1e-6);
}

#[test]
fn a_framed_material_fits_at_any_angle() {
    let m = cube("x", 0.0);
    let mut v = View::framed(m.bounds().unwrap());
    let size = [300.0, 160.0];
    for step in 0..40 {
        v.orbit(37.0, if step % 2 == 0 { 23.0 } else { -31.0 });
        let pr = v.projector(size);
        for p in &m.positions {
            let q = pr.project(*p);
            assert!(q.x >= 0.0 && q.x <= size[0], "{q:?} at {v:?}");
            assert!(q.y >= 0.0 && q.y <= size[1], "{q:?} at {v:?}");
            assert!((-1.0..=1.0).contains(&q.depth));
        }
    }
}

#[test]
fn the_axes_turn_as_expected() {
    let mut v = unit_view();
    v.yaw = 0.0;
    v.pitch = 0.0;
    let size = [100.0, 100.0];
    // front view: +X right, +Z up, -Y nearest
    let right = v.project([1.0, 0.0, 0.0], size);
    let up = v.project([0.0, 0.0, 1.0], size);
    let near = v.project([0.0, -1.0, 0.0], size);
    assert!(right.x > 50.0 && (right.y - 50.0).abs() < 1e-4);
    assert!(up.y < 50.0 && (up.x - 50.0).abs() < 1e-4);
    assert!(near.depth < 0.0);
    // a quarter turn: +X goes into the depth
    v.yaw = std::f32::consts::FRAC_PI_2;
    let turned = v.project([1.0, 0.0, 0.0], size);
    assert!((turned.x - 50.0).abs() < 1e-3);
    assert!(turned.depth > 0.5);
    // from above, a far point rises
    v.yaw = 0.0;
    v.pitch = 0.5;
    assert!(v.project([0.0, 1.0, 0.0], size).y < 50.0);
}

#[test]
fn zoom_pan_and_limits() {
    let mut v = unit_view();
    let size = [100.0, 100.0];
    let before = v.scale(size);
    v.zoom_by(100.0);
    assert!(v.scale(size) > before);
    v.zoom_by(-1e6);
    assert_eq!(v.zoom, 0.2);
    v.zoom_by(1e6);
    assert_eq!(v.zoom, 50.0);
    v.orbit(0.0, 1e6);
    assert!(v.pitch <= 1.55);
    let mut v = unit_view();
    let c = v.project(v.center, size);
    v.pan_by(10.0, -5.0, size);
    let moved = v.project(v.center, size);
    assert!((moved.x - c.x - 10.0).abs() < 1e-3);
    assert!((moved.y - c.y + 5.0).abs() < 1e-3);
}

/// Task 062: the parts say which mesh each stretch of edges and triangles is from; appending keeps them in step.
#[test]
fn meshes_are_picked_out_of_a_material() {
    let mut a = cube("A", 0.0);
    let mut b = cube("A", 2.0);
    b.parts[0].mesh = "Other".into();
    a.append(&b);
    assert_eq!(
        a.parts
            .iter()
            .map(|p| (p.mesh.as_str(), p.edges, p.triangles))
            .collect::<Vec<_>>(),
        [("AMesh", 12, 2), ("Other", 24, 4)]
    );
    let other = a.of_meshes(|m| m == "Other").unwrap();
    assert_eq!(other.edges.len(), 12);
    assert_eq!(other.positions.len(), 8);
    assert_eq!(other.surface.triangles.len(), 2);
    assert_eq!(other.surface.positions.len(), 4);
    assert_eq!(other.bounds().unwrap().min[0], 2.0);
    assert_eq!(other.surface.positions[0], [2.0, 0.0, 0.0]);
    assert_eq!(a.of_meshes(|_| true).unwrap().edges.len(), 24);
    assert!(a.of_meshes(|_| false).is_none());
    // a picked mesh keeps its part, so it can be picked again
    assert_eq!(
        other
            .parts
            .iter()
            .map(|p| (p.mesh.as_str(), p.edges, p.triangles))
            .collect::<Vec<_>>(),
        [("Other", 12, 2)]
    );
    assert_eq!(other.of_meshes(|m| m == "Other").unwrap(), other);
    // the file keeps them
    let w = Wireframe {
        keys: Vec::new(),
        materials: vec![a.clone()],
    };
    assert_eq!(parse(&encode(&w)).unwrap(), w);
    // thinned (the faint context) they are gone, as the surface is
    assert!(a.thinned(5).parts.is_empty());
}

#[test]
fn a_model_shows_the_meshes_asked_for() {
    let w = ModelWireframe::from_files(vec![(sample(), BTreeMap::new())]);
    let names = |list: Vec<MaterialWire>| list.into_iter().map(|m| m.name).collect::<Vec<_>>();
    assert_eq!(names(w.meshes(None, |m| m == "BodyMesh")), ["Body"]);
    assert_eq!(names(w.meshes(None, |_| true)), ["Body", "Hair ✂"]);
    // a file before version 3: by the meshes' material slots
    let mut old = sample();
    for m in &mut old.materials {
        m.parts.clear();
    }
    let w = ModelWireframe::from_files(vec![(old, BTreeMap::new())]);
    let model: ModelData = serde_json::from_str(
        r#"{"kind": "blend", "meshes": [
            {"name": "Head", "materialSlots": ["Body", "Hair ✂"]},
            {"name": "Legs", "materialSlots": ["Body", null]}
        ]}"#,
    )
    .unwrap();
    assert_eq!(names(w.meshes(Some(&model), |m| m == "Legs")), ["Body"]);
    assert_eq!(
        names(w.meshes(Some(&model), |m| m == "Head")),
        ["Body", "Hair ✂"]
    );
    assert!(w.meshes(None, |_| true).is_empty());
}

/// The previews leave meshes that are Off out (doc/ui/previews.md, previews leave Off meshes out): their edges, faces and the
/// faint context.
#[test]
fn off_meshes_are_left_out() {
    let mut body = cube("Body", 0.0);
    let mut jacket = cube("Body", 5.0);
    jacket.parts[0].mesh = "Jacket".into();
    body.append(&jacket);
    let file = Wireframe {
        keys: Vec::new(),
        materials: vec![body, cube("Hair ✂", 3.0)],
    };
    let w = ModelWireframe::from_files(vec![(file.clone(), BTreeMap::new())]);
    let off = |m: &str| m == "Jacket" || m == "Hair ✂Mesh";
    let shown = w.without_meshes(None, off);
    assert_eq!(shown.materials.len(), 1);
    let body = shown.material("Body").unwrap();
    assert_eq!(body.edges.len(), 12);
    assert!(body.bounds().unwrap().max[0] <= 1.0);
    assert_eq!(shown.context.edges.len(), 12);
    assert!(shown.context.bounds().unwrap().max[0] <= 1.0);
    // picked again by mesh, as the mesh preview does
    assert_eq!(shown.meshes(None, |m| m == "BodyMesh").len(), 1);
    assert!(shown.meshes(None, |m| m == "Jacket").is_empty());
    let all = w.without_meshes(None, |_| false);
    assert_eq!(all.materials.len(), 2);
    assert_eq!(all.context.edges.len(), w.context.edges.len());
    // one file on its own (the Inputs page's placement preview)
    let file = file.without_meshes(off);
    assert_eq!(file.materials.len(), 1);
    assert_eq!(file.materials[0].edges.len(), 12);
}

/// Task 103: the shape keys go through the file, and a key mesh is shaped at its keys' values with the edges they
/// move apart.
#[test]
fn key_meshes_round_trip_and_shape() {
    let mesh = KeyMesh {
        mesh: "Body".into(),
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
        edges: vec![[0, 1], [1, 2]],
        keys: vec![
            KeyShape {
                name: "Up".into(),
                moved: vec![(2, [0.0, 0.0, 1.0])],
            },
            KeyShape {
                name: "None".into(),
                moved: Vec::new(),
            },
        ],
    };
    let w = Wireframe {
        keys: vec![mesh.clone()],
        ..sample()
    };
    assert_eq!(parse(&encode(&w)).unwrap(), w);
    let shaped = mesh.shaped(&[("Up", 0.5), ("Missing", 1.0)]);
    assert_eq!(shaped[2], [1.0, 1.0, 0.5]);
    assert_eq!(shaped[0], [0.0, 0.0, 0.0]);
    let (all, moved) = mesh.wires(shaped, &["Up"]);
    assert_eq!(all.edges.len(), 2);
    assert_eq!(moved.edges, vec![[1, 2]]);
}

/// Task 118: a view turning about another pivot shows the same picture, then turns about the pivot (its place on
/// the screen stays).
#[test]
fn turning_keeps_the_pivot_in_place() {
    let size = [300.0, 200.0];
    let mut v = unit_view();
    v.pan_by(40.0, -25.0, size);
    v.zoom_at(1.7, [90.0, 60.0], size);
    let pivot = [0.6, -0.3, 0.8];
    let other = [-0.4, 0.9, -0.2];
    let p = v.with_pivot(pivot);
    for q in [pivot, other] {
        let (a, b) = (v.project(q, size), p.project(q, size));
        assert!(
            (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3,
            "{a:?} {b:?}"
        );
    }
    let before = p.project(pivot, size);
    let mut turned = p;
    turned.orbit(55.0, -30.0);
    let after = turned.project(pivot, size);
    assert!((before.x - after.x).abs() < 1e-3 && (before.y - after.y).abs() < 1e-3);
    // another point did move
    let o = turned.project(other, size);
    assert!((o.x - p.project(other, size).x).abs() > 1.0);
}

/// Task 118: zooming about the pointer keeps what is under it under it, also against the limits.
#[test]
fn zooming_keeps_the_point_under_the_pointer() {
    let size = [300.0, 200.0];
    let mut v = unit_view();
    v.orbit(20.0, 10.0);
    v.pan_by(-15.0, 8.0, size);
    for lens in LENSES {
        let mut v = View { lens, ..v };
        // at the centre's depth, where both lenses are exact
        let q = v.projector(size).across(0.6, -0.4);
        let at = {
            let s = v.project(q, size);
            [s.x, s.y]
        };
        for factor in [1.3, 0.6, 1e6, 1e-6] {
            v.zoom_at(factor, at, size);
            let s = v.project(q, size);
            assert!(
                (s.x - at[0]).abs() < 1e-2 && (s.y - at[1]).abs() < 1e-2,
                "{lens:?} {factor}: {s:?} {at:?}"
            );
        }
        assert_eq!(v.zoom, MIN_ZOOM);
        // moving: the point goes with the pointer
        let s = v.project(q, size);
        v.pan_by(12.0, 7.0, size);
        let m = v.project(q, size);
        assert!((m.x - s.x - 12.0).abs() < 1e-2 && (m.y - s.y - 7.0).abs() < 1e-2);
    }
}

/// Task 118: a glide starts where it was, eases out (more than half way at half time) and ends exactly at its target,
/// turning the short way round.
#[test]
fn a_glide_reaches_its_target() {
    let from = unit_view();
    let mut to = View::framed(Bounds {
        min: [2.0, 0.0, 0.0],
        max: [3.0, 1.0, 1.0],
    });
    to.zoom = 4.0;
    to.yaw = from.yaw - 0.3 + std::f32::consts::TAU;
    let g = Glide {
        from,
        to,
        start: 10.0,
    };
    assert_eq!(g.at(10.0), from);
    assert!(!g.done(10.1));
    let half = g.at(10.0 + GLIDE_SECONDS as f64 / 2.0);
    let share = (half.center[0] - from.center[0]) / (to.center[0] - from.center[0]);
    assert!(share > 0.5 && share < 1.0, "{share}");
    assert!(half.zoom > from.zoom && half.zoom < to.zoom);
    // the short way: between the two angles, not round the long way
    assert!(
        half.yaw < from.yaw && half.yaw > from.yaw - 0.3,
        "{}",
        half.yaw
    );
    assert!(g.done(10.0 + GLIDE_SECONDS as f64));
    assert_eq!(g.at(11.0), to);
}

/// Task 152: a place on the screen and its depth lead back to the point, in both lenses, turned, moved and zoomed.
#[test]
fn a_projected_point_leads_back_to_itself() {
    let size = [300.0, 200.0];
    for lens in LENSES {
        for zoom in [0.3, 1.0, 5.0, 40.0] {
            let mut v = View {
                lens,
                ..unit_view()
            };
            v.orbit(130.0, 40.0);
            v.pan_by(-25.0, 12.0, size);
            v.zoom = zoom;
            let pr = v.projector(size);
            for p in [[0.5, 0.2, -0.4], [-0.6, 0.7, 0.3], [0.1, -0.9, 0.2]] {
                let view = pr.to_view(p);
                let [x, y] = pr.to_screen(view);
                let s = pr.scale_at(view[2]);
                let right = (x - size[0] / 2.0) / s - v.pan[0];
                let up = (size[1] / 2.0 - y) / s - v.pan[1];
                let across = pr.across(right, up);
                // what is left is along the line of sight: none of it across
                let left = [0, 1, 2].map(|i| p[i] - v.center[i] - across[i]);
                for side in [pr.across(1.0, 0.0), pr.across(0.0, 1.0)] {
                    let off: f32 = (0..3).map(|i| left[i] * side[i]).sum();
                    assert!(off.abs() < 1e-3, "{lens:?} {zoom}: {off}");
                }
                let depth = left.iter().map(|x| x * x).sum::<f32>().sqrt();
                assert!((depth - view[2].abs()).abs() < 1e-3, "{depth} {view:?}");
            }
        }
    }
}

/// Task 152: the lens keeps the scale at the centre, near parts are larger in perspective, and however far the view
/// is zoomed in what is framed stays in front of the camera.
#[test]
fn perspective_enlarges_near_parts_and_stays_outside() {
    let size = [300.0, 200.0];
    let mut v = unit_view();
    (v.yaw, v.pitch) = (0.0, 0.0);
    let ortho = View {
        lens: Lens::Orthographic,
        ..v
    };
    let x = |v: &View, y: f32| v.project([0.5, y, 0.0], size).x - 150.0;
    assert!((x(&v, 0.0) - x(&ortho, 0.0)).abs() < 1e-3);
    assert!(x(&v, -1.0) > x(&ortho, -1.0) * 1.2);
    assert!(x(&v, 1.0) < x(&ortho, 1.0) * 0.9);
    let mut before = 0.0;
    for step in 0..100 {
        v.zoom_at(1.08, [150.0, 100.0], size);
        let pr = v.projector(size);
        assert!(pr.in_front([0.0, -v.radius, 0.0]), "zoom {}", v.zoom);
        let now = x(&v, -1.0);
        assert!(now > before || v.zoom == MAX_ZOOM, "step {step}");
        before = now;
    }
}

/// Task 152: a point behind the camera is not drawn mirrored; a line to it ends at the near plane.
#[test]
fn a_line_past_the_camera_is_cut() {
    let size = [300.0, 200.0];
    let mut v = unit_view();
    (v.yaw, v.pitch) = (0.0, 0.0);
    let pr = v.projector(size);
    let (far, behind) = ([0.5, 0.0, 0.5], [0.5, -20.0, 0.5]);
    assert!(pr.in_front(far) && !pr.in_front(behind));
    let (a, b) = pr
        .clip(pr.to_view(behind), pr.to_view(far))
        .expect("partly in front");
    assert!((a[2] - pr.near()).abs() < 1e-3);
    assert_eq!(b, pr.to_view(far));
    for q in [pr.project(behind), {
        let [x, y] = pr.to_screen(a);
        Projected { x, y, depth: 0.0 }
    }] {
        assert!(q.x > 150.0 && q.y < 100.0, "{q:?}");
    }
    let b = pr.to_view(behind);
    assert!(pr.clip(b, b).is_none());
    // orthographic: nothing is ever behind
    v.lens = Lens::Orthographic;
    assert!(v.projector(size).in_front(behind));
}

/// Task 152: a drag moves a point by the distance that keeps it under the pointer, off the middle and at any depth,
/// and never through the camera.
#[test]
fn a_point_dragged_along_a_direction_follows_the_pointer() {
    let size = [300.0, 200.0];
    for lens in LENSES {
        let mut v = View {
            lens,
            ..unit_view()
        };
        v.orbit(30.0, 15.0);
        v.zoom = 2.0;
        let pr = v.projector(size);
        for p in [[0.7, -0.6, 0.5], [-0.8, 0.9, -0.3]] {
            for d in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                for by in [0.25, -0.15] {
                    let to = [0, 1, 2].map(|i| p[i] + d[i] * by);
                    let (a, b) = (pr.project(p), pr.project(to));
                    let t = pr.slide(p, d, [b.x - a.x, b.y - a.y]);
                    assert!((t - by).abs() < 1e-3, "{lens:?} {p:?} {d:?}: {t} for {by}");
                }
            }
        }
    }
    let mut v = unit_view();
    (v.yaw, v.pitch) = (0.0, 0.0);
    let pr = v.projector(size);
    let (p, toward) = ([0.5, 0.0, 0.0], [0.0, 1.0, 0.0]);
    for drag in [-1e4, 1e4] {
        let t = pr.slide(p, toward, [drag, 0.0]);
        assert!(t.is_finite() && pr.in_front([p[0], p[1] + t, p[2]]), "{t}");
    }
}
