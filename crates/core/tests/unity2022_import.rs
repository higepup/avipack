//! The Unity 2022.3 import check (doc/testing/unity.md, task 028) as one test: builds the test package twice
//! (`examples/unity_test_package.rs`, variants 1 and 2), imports both into a copy of a test project with
//! `test/unity2022/import_check.py` and fails when a check fails.
//!
//! Opt-in, it needs Blender 5.x, Python 3 and Unity 2022.3: set `AVIPACK_UNITY2022_PROJECT` to the test project
//! (only read; Unity runs on a copy in the temp folder). `AVIPACK_UNITY_2022` picks the editor, `AVIPACK_PYTHON`
//! the Python (default `python`). Without the variable the test passes with a note.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Builds the example and returns its executable (from cargo's JSON messages).
fn build_example(name: &str) -> PathBuf {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .args([
            "build",
            "-p",
            "avipack-core",
            "--example",
            name,
            "--message-format=json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "building the example {name} failed");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|m| m["target"]["name"] == name && m["executable"].is_string())
        .map(|m| PathBuf::from(m["executable"].as_str().unwrap()))
        .expect("cargo reported no executable for the example")
}

#[test]
fn import_and_reimport() {
    let Some(project) = std::env::var_os("AVIPACK_UNITY2022_PROJECT").map(PathBuf::from) else {
        eprintln!("skipped: set AVIPACK_UNITY2022_PROJECT to a Unity 2022.3 test project");
        return;
    };
    let builder = build_example("unity_test_package");
    let python = std::env::var("AVIPACK_PYTHON").unwrap_or_else(|_| "python".into());
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/unity2022/import_check.py");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("unity2022_import");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();

    for v in ["1", "2"] {
        let status = Command::new(&builder)
            .arg(&out)
            .args(["--variant", v])
            .status()
            .unwrap();
        assert!(status.success(), "building variant {v} failed");
    }
    let run = |v: &str, extra: &[&str]| {
        let status = Command::new(&python)
            .arg(&script)
            .arg("--project")
            .arg(&project)
            .arg("--package")
            .arg(out.join(format!("avipack-test-v{v}.unitypackage")))
            .arg("--expected")
            .arg(out.join(format!("avipack-test-v{v}.expected.json")))
            .arg("--report")
            .arg(out.join(format!("report-v{v}.json")))
            .args(extra)
            .status()
            .unwrap();
        assert!(
            status.success(),
            "import check of variant {v} failed, see {}",
            out.join(format!("report-v{v}.json")).display()
        );
    };
    run("1", &["--clean"]);
    let previous = out.join("report-v1.json");
    run("2", &["--previous", previous.to_str().unwrap()]);
}
