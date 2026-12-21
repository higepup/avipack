//! The UV discard layer through the real Blender (plan/008). Skipped (passes with a note) when no supported Blender
//! is installed; `AVIPACK_BLENDER` points the tests at a specific executable.
//!
//! The model is made once per test run by `tests/blender/make_discard_model.py` in Cargo's test temp folder.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use avipack_core::config::{AvatarConfig, Decimation, MeshClone, Toggle, ToggleAction};
use avipack_core::derived::{ModelData, Severity, Warning};
use avipack_core::model::export::{self, Outcome, Request, Target};
use avipack_core::model::uv_discard::{self, TileCount};
use avipack_core::model::{self};
use avipack_core::storage::InputRecord;
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use serde::Deserialize;
use serde_json::json;

const MAKE_MODEL: Script<'static> = Script {
    name: "make_discard_model.py",
    code: include_str!("blender/make_discard_model.py"),
};

#[derive(Deserialize)]
struct Made {
    blend: PathBuf,
}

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

fn blender() -> Blender {
    Blender::new(blender_exe().unwrap())
}

fn made() -> Option<&'static Made> {
    static MADE: OnceLock<Made> = OnceLock::new();
    static LOCK: Mutex<()> = Mutex::new(());
    blender_exe()?;
    let _guard = LOCK.lock().unwrap();
    Some(MADE.get_or_init(|| {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blender_uv_discard");
        let _ = std::fs::remove_dir_all(&root);
        let (out, work) = (root.join("models"), root.join("work"));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        blender()
            .run(
                &MAKE_MODEL,
                None,
                &json!({"dir": out}),
                &work,
                &RunOptions::default(),
            )
            .unwrap()
            .result
    }))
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

/// A toggle on one shape key; `discard`: UV tile discard. The key's own values, off 0 and on 1.
fn toggle(mesh: &str, key: &str, discard: bool) -> Toggle {
    Toggle {
        label: format!("{mesh}/{key}"),
        default_on: false,
        actions: vec![ToggleAction::ShapeKey {
            mesh: mesh.into(),
            key: key.into(),
            off_value: 0.0,
            on_value: 1.0,
            uv_discard: discard,
        }],
        ..avipack_core::config::key_toggles::new_toggle(mesh, key, None, &[])
    }
}

fn config() -> AvatarConfig {
    AvatarConfig {
        name: "Discard".into(),
        toggles: vec![
            toggle("Grid", "Sleeve_off", true),
            toggle("Grid", "Glove_off", true),
            toggle("Grid", "Still_off", true),
            toggle("Grid", "Hat_toggle", false),
            toggle("Shoes", "Shoes_off", true),
            Toggle {
                label: "Belt".into(),
                menu: String::new(),
                default_on: false,
                exclusive_group: String::new(),
                options: Vec::new(),
                start_option: 0,
                takeover: None,
                saved: true,
                unity: true,
                resonite: true,
                actions: vec![ToggleAction::ShapeKey {
                    mesh: "Grid".into(),
                    key: "Belt".into(),
                    off_value: 0.0,
                    on_value: 1.0,
                    uv_discard: true,
                }],
            },
        ],
        // A decimated copy: the tiles are assigned on its final (decimated) faces.
        clones: vec![MeshClone {
            name: "Grid Low".into(),
            source: "Grid".into(),
            decimation: Some(Decimation { ratio: 0.5 }),
            enabled: false,
        }],
        ..AvatarConfig::default()
    }
}

fn run(input: &Path, derived: &ModelData, config: &AvatarConfig, targets: &[Target]) -> Outcome {
    let cache = tempfile::tempdir().unwrap();
    let work = cache.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let out_dir = export::export_dir(cache.path());
    export::export(
        &blender(),
        &Request {
            model: input,
            derived,
            config,
            out_dir: &out_dir,
            targets,
            additional: &[],
        },
        &work,
        &RunOptions::default(),
    )
    .unwrap()
}

fn tiles(t: &[(u32, u32, u32)]) -> Vec<TileCount> {
    t.iter()
        .map(|&(row, column, faces)| TileCount { row, column, faces })
        .collect()
}

fn find<'a>(w: &'a [Warning], code: &str, key: &str) -> Vec<&'a Warning> {
    w.iter()
        .filter(|w| w.code == code && w.args["mesh"] == "Grid")
        .filter(|w| w.args.get("key").is_some_and(|k| k == key))
        .collect()
}

/// The derive of the generated model, read once for both tests (task 133); the model file stays as it was.
fn derived(made: &Made) -> ModelData {
    static DERIVED: OnceLock<ModelData> = OnceLock::new();
    DERIVED
        .get_or_init(|| {
            let before = fingerprint(&made.blend);
            let work = tempfile::tempdir().unwrap();
            let d = model::derive(&blender(), &made.blend, work.path(), &RunOptions::default())
                .unwrap()
                .model;
            assert_eq!(fingerprint(&made.blend), before);
            d
        })
        .clone()
}

#[test]
fn fbx_gets_the_discard_layer_and_the_source_is_untouched() {
    let Some(made) = made() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("discard.blend");
    std::fs::copy(&made.blend, &input).unwrap();
    let before = fingerprint(&input);
    let derived = derived(made);
    let o = run(
        &input,
        &derived,
        &config(),
        &[Target::Unity, Target::Resonite],
    );
    assert_eq!(fingerprint(&input), before);

    let errors: Vec<_> = o
        .warnings
        .iter()
        .filter(|w| w.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");

    // Tiles: Sleeve (0, 1), Glove (0, 2), Belt (0, 3); Still_off moves nothing and gets none. Face (0, 0) is in
    // Sleeve and Glove: Glove is smaller. Face (0, 3) is in Sleeve and Belt (4 faces each): Sleeve comes first.
    let grid_tiles = tiles(&[(0, 0, 9), (0, 1, 3), (0, 2, 1), (0, 3, 3)]);
    let unity = &o.file(Target::Unity).unwrap().reimport;
    let grid = unity.mesh("Grid").unwrap();
    assert_eq!(grid.uv_layers, ["UVMap", uv_discard::LAYER]);
    assert_eq!(grid.discard_tiles, grid_tiles);
    assert_eq!(o.exported.mesh("Grid").unwrap().discard_tiles, grid_tiles);
    // The source's own layer is reused (overwritten), not added again.
    let shoes = unity.mesh("Shoes").unwrap();
    assert_eq!(shoes.uv_layers, ["UVMap", uv_discard::LAYER]);
    assert_eq!(shoes.discard_tiles, tiles(&[(0, 1, 2)]));

    // The decimated clone gets the same tiles on its own faces (no tile check: decimation picks the faces).
    let low = unity.mesh("Grid Low").unwrap();
    assert_eq!(low.uv_layers, ["UVMap", uv_discard::LAYER]);
    assert!(low.triangles < grid.triangles, "{low:?}");
    assert!(low.discard_tiles.iter().any(|t| t.column > 0), "{low:?}");
    assert_eq!(
        low.discard_tiles.iter().map(|t| t.faces).sum::<u32>(),
        o.exported
            .mesh("Grid Low")
            .unwrap()
            .discard_tiles
            .iter()
            .map(|t| t.faces)
            .sum::<u32>()
    );

    // The GLB has no discard layer of ours (Resonite has no tile discard); the source's own one stays.
    let resonite = &o.file(Target::Resonite).unwrap().reimport;
    assert_eq!(resonite.mesh("Grid").unwrap().uv_layers.len(), 1);
    assert!(resonite.mesh("Grid").unwrap().discard_tiles.is_empty());
    assert_eq!(resonite.mesh("Grid Low").unwrap().uv_layers.len(), 1);
    assert_eq!(resonite.mesh("Shoes").unwrap().uv_layers.len(), 2);

    // The statistics.
    let stats = o.uv_discard.iter().find(|s| s.mesh == "Grid").unwrap();
    assert!(stats.created);
    assert_eq!(stats.faces["Sleeve_off"], 3);
    assert_eq!(stats.partial["Sleeve_off"], 4);
    assert_eq!(stats.partial["Glove_off"], 3);
    assert_eq!(stats.partial["Belt"], 4);
    assert!(
        !o.uv_discard
            .iter()
            .find(|s| s.mesh == "Shoes")
            .unwrap()
            .created
    );
    let w = &o.warnings;
    assert_eq!(find(w, uv_discard::WARN_EMPTY, "Still_off").len(), 1);
    let glove = find(w, uv_discard::WARN_TILE, "Glove_off");
    assert_eq!(glove[0].args["faces"], "1");
    assert_eq!(glove[0].args["column"], "2");
    assert_eq!(
        find(w, uv_discard::WARN_PARTIAL, "Belt")[0].args["faces"],
        "4"
    );
    let overlaps: Vec<(&str, &str)> = w
        .iter()
        .filter(|w| w.code == uv_discard::WARN_OVERLAP && w.args["mesh"] == "Grid")
        .map(|w| (w.args["keys"].as_str(), w.args["key"].as_str()))
        .collect();
    assert_eq!(
        overlaps,
        [
            ("Sleeve_off, Glove_off", "Glove_off"),
            ("Sleeve_off, Belt", "Sleeve_off")
        ]
    );
    assert!(find(w, uv_discard::WARN_TILE, "Hat_toggle").is_empty());
}

#[test]
fn no_discard_toggles_no_layer() {
    let Some(made) = made() else {
        return;
    };
    let derived = derived(made);
    let o = run(
        &made.blend,
        &derived,
        &AvatarConfig::default(),
        &[Target::Unity],
    );
    assert!(o.uv_discard.is_empty());
    let unity = &o.file(Target::Unity).unwrap().reimport;
    assert_eq!(unity.mesh("Grid").unwrap().uv_layers, ["UVMap"]);
    assert!(
        o.warnings.iter().all(|w| w.severity != Severity::Error),
        "{:#?}",
        o.warnings
    );
}
