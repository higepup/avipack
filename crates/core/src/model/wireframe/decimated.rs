//! A mesh's preview faces as they look after decimation (task 079, doc/generation/material_preview.md, material preview: decimated).
//!
//! The export decimates in Blender (collapse decimation, [`crate::model::decimate`]); running Blender again for each
//! ratio the user tries would take seconds. The preview instead simplifies its own faces in the app with
//! meshoptimizer's quadric edge collapse, the same family of algorithm as Blender's collapse: the triangles left
//! are about the share asked for and show where the mesh gets coarse, but are not Blender's exact triangles.
//!
//! All materials of the mesh are simplified together (so the triangles are spread over them as in Blender, which
//! decimates the whole mesh). A face corner is welded to the others at the same place with the same UV and material,
//! so UV seams and material borders stay as seams. The result is triangles (Blender's collapse triangulates too):
//! the edges are the triangles' edges, welded by place alone so a seam draws one line.

use std::collections::HashMap;

use super::{MAX_EDGES, MaterialWire, MeshPart};

/// `wires` (one mesh's part of each material, as [`super::ModelWireframe::meshes`] picks it) with the faces simplified
/// to `ratio` of their triangles, under the mesh name `mesh`. A ratio of 1 or more, or wires without faces (a file
/// before version 2), give the wires unchanged. A material left with no triangle is left out.
pub fn decimated(wires: &[MaterialWire], mesh: &str, ratio: f32) -> Vec<MaterialWire> {
    let total: usize = wires.iter().map(|w| w.surface.triangles.len()).sum();
    if ratio >= 1.0 || total == 0 {
        return wires.to_vec();
    }
    // Weld the face corners: same material, place and UV.
    let mut welded: HashMap<(usize, [u32; 5]), u32> = HashMap::new();
    let (mut positions, mut uvs, mut material) = (Vec::new(), Vec::new(), Vec::new());
    let mut indices = Vec::with_capacity(total * 3);
    for (m, w) in wires.iter().enumerate() {
        let s = &w.surface;
        for t in &s.triangles {
            for &v in t {
                let (p, uv) = (s.positions[v as usize], s.uvs[v as usize]);
                let key = (m, [p[0], p[1], p[2], uv[0], uv[1]].map(f32::to_bits));
                let i = *welded.entry(key).or_insert_with(|| {
                    positions.push(p);
                    uvs.push(uv);
                    material.push(m);
                    positions.len() as u32 - 1
                });
                indices.push(i);
            }
        }
    }
    let target = ((total as f32 * ratio.max(0.0)).round() as usize).max(1) * 3;
    let kept = meshopt::simplify_decoder(
        &indices,
        &positions,
        target,
        // relative to the mesh's size: no error limit, the triangle count decides
        1.0,
        meshopt::SimplifyOptions::None,
        None,
    );
    let mut out: Vec<MaterialWire> = wires
        .iter()
        .map(|w| MaterialWire {
            name: w.name.clone(),
            ..Default::default()
        })
        .collect();
    // Per material: its surface vertices and its edge points (welded by place alone), compacted.
    let mut surface_index: Vec<HashMap<u32, u32>> = vec![HashMap::new(); wires.len()];
    let mut point_index: Vec<HashMap<[u32; 3], u32>> = vec![HashMap::new(); wires.len()];
    let mut edges: Vec<std::collections::BTreeSet<[u32; 2]>> =
        vec![Default::default(); wires.len()];
    for &t in kept.as_chunks::<3>().0 {
        let m = material[t[0] as usize];
        let w = &mut out[m];
        let tri = t.map(|v| {
            *surface_index[m].entry(v).or_insert_with(|| {
                w.surface.positions.push(positions[v as usize]);
                w.surface.uvs.push(uvs[v as usize]);
                w.surface.positions.len() as u32 - 1
            })
        });
        w.surface.triangles.push(tri);
        let points = t.map(|v| {
            let p = positions[v as usize];
            *point_index[m]
                .entry(p.map(f32::to_bits))
                .or_insert_with(|| {
                    w.positions.push(p);
                    w.positions.len() as u32 - 1
                })
        });
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (points[a], points[b]);
            if a != b {
                edges[m].insert([a.min(b), a.max(b)]);
            }
        }
    }
    for (w, e) in out.iter_mut().zip(edges) {
        w.edges = e.into_iter().collect();
        if w.edges.len() > MAX_EDGES {
            let thin = w.thinned(MAX_EDGES);
            w.positions = thin.positions;
            w.edges = thin.edges;
        }
        w.parts = vec![MeshPart {
            mesh: mesh.to_owned(),
            edges: w.edges.len() as u32,
            triangles: w.surface.triangles.len() as u32,
        }];
    }
    out.retain(|w| !w.surface.is_empty());
    out
}

/// The triangle count of `wires`' faces.
pub fn triangles(wires: &[MaterialWire]) -> usize {
    wires.iter().map(|w| w.surface.triangles.len()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::wireframe::Surface;

    /// A bumpy `n` x `n` grid of quads as triangles, one vertex per face corner (as the derive writes it): the left
    /// half in material "A", the right half in "B".
    fn grid(n: u32) -> Vec<MaterialWire> {
        let mut out = vec![
            MaterialWire {
                name: "A".into(),
                ..Default::default()
            },
            MaterialWire {
                name: "B".into(),
                ..Default::default()
            },
        ];
        let at = |x: u32, y: u32| {
            let (fx, fy) = (x as f32 / n as f32, y as f32 / n as f32);
            (
                [fx, fy, (fx * 7.0).sin() * (fy * 5.0).cos() * 0.1],
                [fx, fy],
            )
        };
        for y in 0..n {
            for x in 0..n {
                let w = &mut out[usize::from(x >= n / 2)];
                let s: &mut Surface = &mut w.surface;
                let base = s.positions.len() as u32;
                for (cx, cy) in [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)] {
                    let (p, uv) = at(cx, cy);
                    s.positions.push(p);
                    s.uvs.push(uv);
                }
                s.triangles.push([base, base + 1, base + 2]);
                s.triangles.push([base, base + 2, base + 3]);
            }
        }
        for w in &mut out {
            w.parts = vec![MeshPart {
                mesh: "Body".into(),
                edges: 0,
                triangles: w.surface.triangles.len() as u32,
            }];
        }
        out
    }

    #[test]
    fn keeps_about_the_share_asked_for() {
        let wires = grid(30); // 1800 triangles
        let out = decimated(&wires, "Body", 0.25);
        let n = triangles(&out);
        assert!((300..=560).contains(&n), "{n} triangles");
        // both materials are still there, the mesh named, the counts in the part
        assert_eq!(
            out.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(),
            ["A", "B"]
        );
        for w in &out {
            assert_eq!(w.parts.len(), 1);
            assert_eq!(w.parts[0].mesh, "Body");
            assert_eq!(w.parts[0].triangles as usize, w.surface.triangles.len());
            assert_eq!(w.parts[0].edges as usize, w.edges.len());
            assert_eq!(w.surface.uvs.len(), w.surface.positions.len());
            assert!(
                w.surface
                    .triangles
                    .iter()
                    .flatten()
                    .all(|&v| (v as usize) < w.surface.positions.len())
            );
            assert!(
                w.edges
                    .iter()
                    .flatten()
                    .all(|&v| (v as usize) < w.positions.len())
            );
            // the edges are the triangles' edges: a closed-up grid has about 1.5 edges per triangle
            let t = w.surface.triangles.len();
            assert!(
                w.edges.len() >= t && w.edges.len() <= 2 * t + 3,
                "{} edges, {t} triangles",
                w.edges.len()
            );
        }
    }

    #[test]
    fn fewer_triangles_for_a_lower_ratio() {
        let wires = grid(30);
        let half = triangles(&decimated(&wires, "Body", 0.5));
        let tenth = triangles(&decimated(&wires, "Body", 0.1));
        assert!(tenth < half && half < 1800, "{tenth} < {half} < 1800");
    }

    #[test]
    fn a_ratio_of_one_or_no_faces_changes_nothing() {
        let wires = grid(4);
        assert_eq!(decimated(&wires, "Body", 1.0), wires);
        let edges_only = vec![MaterialWire {
            name: "A".into(),
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0]],
            edges: vec![[0, 1]],
            ..Default::default()
        }];
        assert_eq!(decimated(&edges_only, "Body", 0.5), edges_only);
    }
}
