//! The `UVDiscard` UV layer for Poiyomi UV tile discard (doc/generation.md, UV discard layer).
//!
//! A shape key toggle with `uvDiscard` (on the key's [`ShapeKeyToggle`] or on a toggle's shape key action) hides
//! the faces that key moves with Poiyomi's UV tile discard: every such key gets its own UDIM tile in an extra UV
//! layer, and the Poiyomi material (task 018) discards that tile while the toggle is on.
//!
//! The mapping is worked out here, in Rust, from the derived data and the config ([`plan`]): which keys, in which
//! order, on which tile, and which UV channel the layer becomes. It is recomputed whenever needed (like the avatar
//! descriptor setup), never stored, so it can't go stale when the user edits a toggle. The export script
//! (`scripts/blender/avipack_uv_discard.py`) only decides which faces belong to which key on the prepared mesh and
//! reports how many ([`MeshStats`]); [`warnings`] turns those numbers into warnings for the UI.
//!
//! Rules (from the reference script): tile (0, 0) is never discarded, so the usable tiles are the other 15 of the
//! 4 x 4 grid Poiyomi offers, numbered row by row (key `i` gets tile `i + 1`: row `(i + 1) / 4`, column
//! `(i + 1) % 4`). A face belongs to a key when the key moves every vertex of the face; a face moved by several
//! keys goes to the key that moves the fewest faces (the first one on a tie). Only the Unity FBX carries the layer:
//! Resonite has no tile discard (doc/mapping.md, toggles).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::export::meshes_to_export;
use crate::config::{AvatarConfig, ShapeKeyPurpose, ToggleAction};
use crate::derived::{ModelData, Severity, Subject, Warning};
use crate::tools::Script;

/// The export script's module that builds the layer (GPL-2.0-or-later, see `scripts/blender/README.md`).
pub const MODULE: Script<'static> = Script {
    name: "avipack_uv_discard.py",
    code: include_str!("../../../../scripts/blender/avipack_uv_discard.py"),
};

/// Name of the UV layer.
pub const LAYER: &str = "UVDiscard";
/// Usable tiles per mesh: Poiyomi's 4 x 4 grid without tile (0, 0).
pub const MAX_TILES: usize = 15;
/// Poiyomi reads the discard UVs from UV0-UV3.
pub const MAX_UV_CHANNEL: u32 = 3;

/// A discard key with no face to discard (it moves nothing, or no face completely).
pub const WARN_EMPTY: &str = "warn-uv-discard-empty";
/// One discard part: how many faces go to its tile (info).
pub const WARN_TILE: &str = "warn-uv-discard-tile";
/// Faces moved by several discard keys (info).
pub const WARN_OVERLAP: &str = "warn-uv-discard-overlap";
/// Faces only partly moved by a discard key: they stay visible (info).
pub const WARN_PARTIAL: &str = "warn-uv-discard-partial";
/// More than [`MAX_TILES`] discard keys on one mesh.
pub const WARN_TOO_MANY: &str = "warn-uv-discard-too-many";
/// A discard key that is not on the mesh (or the mesh is not exported).
pub const WARN_KEY_MISSING: &str = "warn-uv-discard-key-missing";
/// The layer would be a UV channel Poiyomi can't read.
pub const WARN_UV_CHANNEL: &str = "warn-uv-discard-uv-channel";
/// The mesh has no UV map of its own: the layer becomes UV0, which its textures also read.
pub const WARN_NO_UV: &str = "warn-uv-discard-no-uv";

/// Every warning code of this module (keys in `locales/en/model.ftl`).
pub const WARNING_CODES: &[&str] = &[
    WARN_EMPTY,
    WARN_TILE,
    WARN_OVERLAP,
    WARN_PARTIAL,
    WARN_TOO_MANY,
    WARN_KEY_MISSING,
    WARN_UV_CHANNEL,
    WARN_NO_UV,
];

/// One discard part: a shape key and its tile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tile {
    /// The shape key whose moved faces are discarded.
    pub key: String,
    /// Tile row (V), 0-3.
    pub row: u32,
    /// Tile column (U), 0-3.
    pub column: u32,
}

impl Tile {
    fn nth(i: usize, key: &str) -> Self {
        let n = (i + 1) as u32;
        Self {
            key: key.to_owned(),
            row: n / 4,
            column: n % 4,
        }
    }
}

/// The discard layer of one exported mesh.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeshPlan {
    /// Exported mesh (or clone) name.
    pub mesh: String,
    /// Index of the layer among the mesh's UV layers in the FBX: Unity's UV channel, which Poiyomi's tile discard
    /// is set to. The source's own `UVDiscard` layer is reused (overwritten), otherwise the layer is added last.
    pub uv_channel: u32,
    /// The discard parts, in config order.
    pub tiles: Vec<Tile>,
}

/// The discard keys per mesh, from the config: shape key toggles first (in `shapeKeys` order), then the shape key
/// actions of `toggles`, each key once per mesh.
fn wanted(config: &AvatarConfig) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut add = |mesh: &str, key: &str| {
        if !out.iter().any(|(m, k)| m == mesh && k == key) {
            out.push((mesh.to_owned(), key.to_owned()));
        }
    };
    for s in &config.shape_keys {
        if let ShapeKeyPurpose::Toggle(t) = &s.purpose
            && t.uv_discard
        {
            add(&s.mesh, &s.key);
        }
    }
    // a cycler has no UV tile discard
    for t in config.toggles.iter().filter(|t| !t.is_cycler()) {
        for a in &t.actions {
            if let ToggleAction::ShapeKey {
                mesh,
                key,
                uv_discard: true,
                ..
            } = a
            {
                add(mesh, key);
            }
        }
    }
    out
}

fn warning(severity: Severity, code: &str, subject: Subject, args: &[(&str, String)]) -> Warning {
    Warning {
        severity,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
        subject: Some(subject),
    }
}

fn key_subject(mesh: &str, key: &str) -> Subject {
    Subject::ShapeKey {
        mesh: mesh.to_owned(),
        key: key.to_owned(),
    }
}

fn mesh_subject(mesh: &str) -> Subject {
    Subject::Mesh {
        name: mesh.to_owned(),
    }
}

/// The discard layers to build, one per exported mesh with discard keys (clones of such a mesh get the same
/// tiles), and the warnings about keys that can't get a tile.
pub fn plan(derived: &ModelData, config: &AvatarConfig) -> (Vec<MeshPlan>, Vec<Warning>) {
    let exported = meshes_to_export(derived, config);
    let wanted = wanted(config);
    let mut plans = Vec::new();
    let mut warnings = Vec::new();
    for mesh in derived
        .meshes
        .iter()
        .filter(|m| exported.contains(&m.name.as_str()))
    {
        let mut keys: Vec<&str> = Vec::new();
        for (_, key) in wanted.iter().filter(|(m, _)| *m == mesh.name) {
            match mesh
                .shape_keys
                .iter()
                .find(|k| k.name == *key && !k.separator)
            {
                None => warnings.push(warning(
                    Severity::Warning,
                    WARN_KEY_MISSING,
                    key_subject(&mesh.name, key),
                    &[("mesh", mesh.name.clone()), ("key", key.clone())],
                )),
                Some(k) if !k.moves_vertices => warnings.push(warning(
                    Severity::Warning,
                    WARN_EMPTY,
                    key_subject(&mesh.name, key),
                    &[("mesh", mesh.name.clone()), ("key", key.clone())],
                )),
                Some(_) => keys.push(key),
            }
        }
        if keys.is_empty() {
            continue;
        }
        if keys.len() > MAX_TILES {
            let dropped = keys.split_off(MAX_TILES);
            warnings.push(warning(
                Severity::Warning,
                WARN_TOO_MANY,
                mesh_subject(&mesh.name),
                &[
                    ("mesh", mesh.name.clone()),
                    ("count", (MAX_TILES + dropped.len()).to_string()),
                    ("max", MAX_TILES.to_string()),
                    ("keys", dropped.join(", ")),
                ],
            ));
        }
        let uv_channel = mesh
            .uv_layers
            .iter()
            .position(|l| l == LAYER)
            .unwrap_or(mesh.uv_layers.len()) as u32;
        if uv_channel == 0 {
            warnings.push(warning(
                Severity::Warning,
                WARN_NO_UV,
                mesh_subject(&mesh.name),
                &[("mesh", mesh.name.clone())],
            ));
        }
        if uv_channel > MAX_UV_CHANNEL {
            warnings.push(warning(
                Severity::Error,
                WARN_UV_CHANNEL,
                mesh_subject(&mesh.name),
                &[
                    ("mesh", mesh.name.clone()),
                    ("channel", uv_channel.to_string()),
                ],
            ));
        }
        let tiles: Vec<Tile> = keys
            .iter()
            .enumerate()
            .map(|(i, k)| Tile::nth(i, k))
            .collect();
        let clones = config.clones.iter().filter(|c| c.source == mesh.name);
        let names = std::iter::once(mesh.name.clone()).chain(clones.map(|c| c.name.clone()));
        for name in names.collect::<Vec<_>>() {
            plans.push(MeshPlan {
                mesh: name,
                uv_channel,
                tiles: tiles.clone(),
            });
        }
    }
    (plans, warnings)
}

/// Faces moved by the same several discard keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overlap {
    /// The keys, in plan order.
    pub keys: Vec<String>,
    /// How many faces.
    pub faces: u32,
    /// The key they were given (the one with the fewest faces).
    pub part: String,
}

/// Faces of a mesh's `UVDiscard` layer in one tile (from the first corner of each face).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TileCount {
    pub row: u32,
    pub column: u32,
    pub faces: u32,
}

/// What the script did on one mesh.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MeshStats {
    pub mesh: String,
    /// The layer was added (the source had no `UVDiscard` layer); only then it is left out of the GLB.
    pub created: bool,
    /// Faces per key that go to its tile.
    pub faces: BTreeMap<String, u32>,
    /// Faces moved by several keys.
    pub overlaps: Vec<Overlap>,
    /// Faces per key that the key moves only partly (they stay visible).
    pub partial: BTreeMap<String, u32>,
}

/// The warnings for the script's statistics: one info per part (its faces and tile), a warning for a part without
/// faces, an info for overlaps and for partly moved faces.
pub fn warnings(plans: &[MeshPlan], stats: &[MeshStats]) -> Vec<Warning> {
    let mut out = Vec::new();
    for s in stats {
        let Some(plan) = plans.iter().find(|p| p.mesh == s.mesh) else {
            continue;
        };
        for t in &plan.tiles {
            let faces = s.faces.get(&t.key).copied().unwrap_or(0);
            let args = [
                ("mesh", s.mesh.clone()),
                ("key", t.key.clone()),
                ("faces", faces.to_string()),
                ("row", t.row.to_string()),
                ("column", t.column.to_string()),
            ];
            let subject = key_subject(&s.mesh, &t.key);
            out.push(if faces == 0 {
                warning(Severity::Warning, WARN_EMPTY, subject, &args[..2])
            } else {
                warning(Severity::Info, WARN_TILE, subject, &args)
            });
            if let Some(n) = s.partial.get(&t.key).filter(|n| **n > 0) {
                out.push(warning(
                    Severity::Info,
                    WARN_PARTIAL,
                    key_subject(&s.mesh, &t.key),
                    &[
                        ("mesh", s.mesh.clone()),
                        ("key", t.key.clone()),
                        ("faces", n.to_string()),
                    ],
                ));
            }
        }
        for o in &s.overlaps {
            out.push(warning(
                Severity::Info,
                WARN_OVERLAP,
                key_subject(&s.mesh, &o.part),
                &[
                    ("mesh", s.mesh.clone()),
                    ("keys", o.keys.join(", ")),
                    ("faces", o.faces.to_string()),
                    ("key", o.part.clone()),
                ],
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{MeshClone, ShapeKeyConfig, ShapeKeyToggle, Toggle};
    use crate::derived::{Mesh, ModelKind, ShapeKey};

    fn key(name: &str, moves: bool) -> ShapeKey {
        ShapeKey {
            name: name.into(),
            separator: name.starts_with("---"),
            section: None,
            moves_vertices: moves,
        }
    }

    fn mesh(name: &str, keys: Vec<ShapeKey>, uv: &[&str]) -> Mesh {
        Mesh {
            name: name.into(),
            parent: None,
            hidden: false,
            material_slots: vec![],
            shape_keys: keys,
            uv_layers: uv.iter().map(|s| (*s).to_owned()).collect(),
            vertices: 8,
            triangles: 12,
        }
    }

    fn derived(meshes: Vec<Mesh>) -> ModelData {
        ModelData {
            kind: ModelKind::Blend,
            armature: None,
            meshes,
            materials: vec![],
            skipped_objects: vec![],
            collections: Vec::new(),
        }
    }

    fn toggle(mesh: &str, key: &str, discard: bool) -> ShapeKeyConfig {
        ShapeKeyConfig {
            default_value: 0.0,
            mesh: mesh.into(),
            key: key.into(),
            purpose: ShapeKeyPurpose::Toggle(ShapeKeyToggle {
                uv_discard: discard,
                ..ShapeKeyToggle::default()
            }),
        }
    }

    fn action(mesh: &str, key: &str, discard: bool) -> ToggleAction {
        ToggleAction::ShapeKey {
            mesh: mesh.into(),
            key: key.into(),
            off_value: 0.0,
            on_value: 1.0,
            uv_discard: discard,
        }
    }

    fn codes(w: &[Warning]) -> Vec<&str> {
        w.iter().map(|w| w.code.as_str()).collect()
    }

    #[test]
    fn tiles_follow_the_config_order_and_skip_tile_zero() {
        let d = derived(vec![
            mesh(
                "Body",
                vec![key("a", true), key("b", true), key("c", true)],
                &["UVMap"],
            ),
            mesh("Shoes", vec![key("s", true)], &["UVMap", "UVDiscard", "x"]),
        ]);
        let config = AvatarConfig {
            shape_keys: vec![
                toggle("Body", "b", true),
                toggle("Body", "c", false),
                toggle("Shoes", "s", true),
            ],
            toggles: vec![Toggle {
                label: "Outfit".into(),
                menu: String::new(),
                default_on: false,
                exclusive_group: String::new(),
                options: Vec::new(),
                start_option: 0,
                saved: true,
                unity: true,
                resonite: true,
                actions: vec![
                    action("Body", "a", true),
                    action("Body", "b", true),
                    action("Body", "c", false),
                ],
            }],
            clones: vec![MeshClone {
                name: "Body Low".into(),
                source: "Body".into(),
                decimation: None,
                enabled: false,
            }],
            ..AvatarConfig::default()
        };
        let (plans, w) = plan(&d, &config);
        assert!(w.is_empty(), "{w:#?}");
        let tiles = |p: &MeshPlan| -> Vec<(String, u32, u32)> {
            p.tiles
                .iter()
                .map(|t| (t.key.clone(), t.row, t.column))
                .collect()
        };
        assert_eq!(plans.len(), 3);
        assert_eq!(plans[0].mesh, "Body");
        assert_eq!(plans[0].uv_channel, 1);
        assert_eq!(tiles(&plans[0]), [("b".into(), 0, 1), ("a".into(), 0, 2)]);
        // A clone gets the same tiles, so variants can switch to it.
        assert_eq!(plans[1].mesh, "Body Low");
        assert_eq!(plans[1].tiles, plans[0].tiles);
        // The source's own UVDiscard layer is reused.
        assert_eq!(plans[2].mesh, "Shoes");
        assert_eq!(plans[2].uv_channel, 1);
    }

    #[test]
    fn keys_that_cant_get_a_tile_are_reported() {
        let mut keys: Vec<ShapeKey> = (0..17).map(|i| key(&format!("k{i}"), true)).collect();
        keys.push(key("still", false));
        keys.push(key("---- Sep ----", false));
        let d = derived(vec![
            mesh("Body", keys, &["a", "b", "c", "d"]),
            mesh("Gone", vec![key("g", true)], &[]),
        ]);
        let mut shape_keys: Vec<ShapeKeyConfig> = (0..17)
            .map(|i| toggle("Body", &format!("k{i}"), true))
            .collect();
        shape_keys.push(toggle("Body", "still", true));
        shape_keys.push(toggle("Body", "missing", true));
        shape_keys.push(toggle("Body", "---- Sep ----", true));
        shape_keys.push(toggle("Gone", "g", true));
        let config = AvatarConfig {
            shape_keys,
            excluded_meshes: vec!["Gone".into()],
            ..AvatarConfig::default()
        };
        let (plans, w) = plan(&d, &config);
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].tiles.len(), MAX_TILES);
        let last = plans[0].tiles.last().unwrap();
        assert_eq!((last.row, last.column), (3, 3));
        assert_eq!(
            codes(&w),
            [
                WARN_EMPTY,
                WARN_KEY_MISSING,
                WARN_KEY_MISSING,
                WARN_TOO_MANY,
                WARN_UV_CHANNEL
            ]
        );
        assert_eq!(w[3].args["keys"], "k15, k16");
        assert_eq!(w[3].args["count"], "17");
        assert_eq!(w[4].args["channel"], "4");
        assert_eq!(w[4].severity, Severity::Error);
    }

    #[test]
    fn a_mesh_without_uvs_is_reported() {
        let d = derived(vec![mesh("Body", vec![key("a", true)], &[])]);
        let config = AvatarConfig {
            shape_keys: vec![toggle("Body", "a", true)],
            ..AvatarConfig::default()
        };
        let (plans, w) = plan(&d, &config);
        assert_eq!(plans[0].uv_channel, 0);
        assert_eq!(codes(&w), [WARN_NO_UV]);
        assert_eq!(w[0].args["mesh"], "Body");
    }

    #[test]
    fn nothing_to_discard_gives_no_layer() {
        let d = derived(vec![mesh("Body", vec![key("a", true)], &["UVMap"])]);
        let config = AvatarConfig {
            shape_keys: vec![toggle("Body", "a", false)],
            ..AvatarConfig::default()
        };
        assert_eq!(plan(&d, &config), (vec![], vec![]));
    }

    #[test]
    fn statistics_become_warnings() {
        let plans = vec![MeshPlan {
            mesh: "Body".into(),
            uv_channel: 1,
            tiles: vec![Tile::nth(0, "a"), Tile::nth(1, "b")],
        }];
        let stats = vec![MeshStats {
            mesh: "Body".into(),
            created: true,
            faces: [("a".to_owned(), 4)].into(),
            overlaps: vec![Overlap {
                keys: vec!["a".into(), "b".into()],
                faces: 1,
                part: "a".into(),
            }],
            partial: [("a".to_owned(), 3), ("b".to_owned(), 0)].into(),
        }];
        let w = warnings(&plans, &stats);
        assert_eq!(
            codes(&w),
            [WARN_TILE, WARN_PARTIAL, WARN_EMPTY, WARN_OVERLAP]
        );
        assert_eq!(w[0].args["faces"], "4");
        assert_eq!(w[0].args["column"], "1");
        assert_eq!(w[1].args["faces"], "3");
        assert_eq!(w[2].severity, Severity::Warning);
        assert_eq!(w[3].args["keys"], "a, b");
    }
}
