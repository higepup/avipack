//! The in-Resonite check (task 029, doc/testing/resonite.md) offline: the package dump of the reference package, and
//! `test/resonite/check.mjs --self-test` on it (the package compared with itself, its menu states found) when Node is
//! installed. The live run needs Resonite and is started by hand.

use crate::resonite;

use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn reference() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/resonite/avipack-references.resonitepackage")
}

#[test]
fn dump_of_the_reference_package() {
    let json = resonite::dump::dump(&reference()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["name"], "Avipack References");
    assert_eq!(v["versionNumber"], "2026.11.26.1331");
    assert_eq!(v["tree"]["Name"]["Data"], "Avipack References");
    assert!(
        v["types"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t == "[FrooxEngine]FrooxEngine.SkinnedMeshRenderer")
    );
    let meshes = v["meshes"].as_object().unwrap();
    assert_eq!(meshes.len(), 2);
    let body = meshes.values().find(|m| m["vertices"] == 120).unwrap();
    assert_eq!(
        body["blendshapes"],
        serde_json::json!(["Chest_Shrink_toggle", "Belly_Bulge", "Unused_Zero"])
    );
    assert_eq!(body["bones"].as_array().unwrap().len(), 6);
}

#[test]
fn check_script_self_test() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node not found, skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let dump = dir.path().join("ref.dump.json");
    std::fs::write(&dump, resonite::dump::dump(&reference()).unwrap()).unwrap();
    let out = Command::new("node")
        .arg(root().join("test/resonite/check.mjs"))
        .arg("--self-test")
        .arg("--dump")
        .arg(&dump)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(v["failures"], 0);
    assert_eq!(v["slots"], 45);
    assert_eq!(v["meshes"], 4);
    assert_eq!(v["materials"], 6);
    assert_eq!(v["textures"], 14);
    assert_eq!(v["dynamicBones"], 1);
    assert_eq!(
        v["states"],
        serde_json::json!([
            {"label": "Accessory", "type": "bool"},
            {"label": "Chest shrink", "type": "bool"},
            {"label": "Belly bulge", "type": "float"},
            {"label": "Body swap", "type": "bool"},
            {"label": "Hat A", "type": "int"}
        ])
    );
}
