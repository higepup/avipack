//! Runs scripts in the real Blender found on this machine. Skipped (passes with a note) when no supported
//! Blender is installed; set `AVIPACK_BLENDER` to point the tests at a specific executable.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use avipack_core::tools::blender::Blender;
use avipack_core::tools::{
    RunOptions, Script, ScriptOutput, SearchEnv, Support, Tool, ToolError, discover,
};
use serde_json::{Value, json};

fn blender() -> Option<Blender> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let exe = FOUND.get_or_init(|| {
        let override_path = std::env::var_os("AVIPACK_BLENDER").map(PathBuf::from);
        let found = discover::discover(
            Tool::Blender,
            &SearchEnv::current(),
            override_path.as_deref(),
        );
        found
            .chosen()
            .filter(|i| i.support == Support::Supported)
            .map(|i| i.exe.clone())
    });
    if exe.is_none() {
        eprintln!("skipped: no Blender 5.x found");
    }
    exe.as_ref().map(Blender::new)
}

const ECHO: Script<'static> = Script {
    name: "echo.py",
    code: r#"
import bpy

def main(args):
    return {"echo": args, "objects": len(bpy.data.objects), "file": bpy.data.filepath}
"#,
};

#[test]
fn json_round_trip() {
    let Some(blender) = blender() else { return };
    let dir = tempfile::tempdir().unwrap();
    let args = json!({"name": "Hüte \"x\"", "path": "C:\\a\\b", "list": [1, 2.5, null], "nested": {"k": true}});
    let out: ScriptOutput<Value> = blender
        .run(&ECHO, None, &args, dir.path(), &RunOptions::default())
        .unwrap();
    assert_eq!(out.result["echo"], args);
    // --factory-startup: the default scene (cube, camera, light), not the user's startup file.
    assert_eq!(out.result["objects"], 3);
    assert!(
        out.app_version
            .as_deref()
            .is_some_and(|v| v.starts_with('5'))
    );
    assert!(out.pid > 0);
}

#[test]
fn failing_script_surfaces_its_traceback() {
    let Some(blender) = blender() else { return };
    let dir = tempfile::tempdir().unwrap();
    let failing = Script {
        name: "fail.py",
        code: "def helper(name):\n    raise ValueError('no mesh named ' + name)\n\ndef main(args):\n    helper(args['mesh'])\n",
    };
    let err = blender
        .run::<_, Value>(
            &failing,
            None,
            &json!({"mesh": "Body"}),
            dir.path(),
            &RunOptions::default(),
        )
        .unwrap_err();
    match err {
        ToolError::ScriptFailed {
            error, traceback, ..
        } => {
            assert_eq!(error, "ValueError: no mesh named Body");
            assert!(traceback.contains("fail.py"), "{traceback}");
            assert!(traceback.contains("in helper"), "{traceback}");
        }
        other => panic!("expected a script failure, got {other}"),
    }
}

#[test]
fn opens_a_blend_without_saving_it() {
    let Some(blender) = blender() else { return };
    let dir = tempfile::tempdir().unwrap();
    let blend = dir.path().join("made.blend");
    let make = Script {
        name: "make.py",
        code: r#"
import bpy

def main(args):
    bpy.ops.mesh.primitive_uv_sphere_add()
    bpy.context.active_object.name = "Ball"
    bpy.ops.wm.save_as_mainfile(filepath=args["out"])
    return None
"#,
    };
    let _: ScriptOutput<Value> = blender
        .run(
            &make,
            None,
            &json!({"out": blend}),
            dir.path(),
            &RunOptions::default(),
        )
        .unwrap();
    let before = std::fs::read(&blend).unwrap();

    let read = Script {
        name: "read.py",
        code: r#"
import bpy

def main(args):
    bpy.data.objects["Ball"].name = "Changed"
    return sorted(o.name for o in bpy.data.objects)
"#,
    };
    let out: ScriptOutput<Vec<String>> = blender
        .run(&read, Some(&blend), &(), dir.path(), &RunOptions::default())
        .unwrap();
    assert!(
        out.result.contains(&"Changed".to_owned()),
        "{:?}",
        out.result
    );
    assert_eq!(
        std::fs::read(&blend).unwrap(),
        before,
        "the blend is not saved"
    );
}

#[test]
fn missing_main_and_bad_return_value() {
    let Some(blender) = blender() else { return };
    let dir = tempfile::tempdir().unwrap();
    let no_main = Script {
        name: "no_main.py",
        code: "x = 1\n",
    };
    let err = blender
        .run::<_, Value>(&no_main, None, &(), dir.path(), &RunOptions::default())
        .unwrap_err();
    assert!(
        matches!(&err, ToolError::ScriptFailed { error, .. } if error.contains("defines no main")),
        "{err}"
    );
    // The return value doesn't match the type asked for.
    let err = blender
        .run::<_, Vec<String>>(&ECHO, None, &(), dir.path(), &RunOptions::default())
        .unwrap_err();
    assert!(matches!(err, ToolError::BadResult { .. }), "{err}");
}

#[test]
fn timeout_stops_blender() {
    let Some(blender) = blender() else { return };
    let dir = tempfile::tempdir().unwrap();
    let slow = Script {
        name: "slow.py",
        code: "import time\n\ndef main(args):\n    time.sleep(300)\n",
    };
    let started = std::time::Instant::now();
    let err = blender
        .run::<_, Value>(
            &slow,
            None,
            &(),
            dir.path(),
            &RunOptions::with_timeout(Duration::from_secs(8)),
        )
        .unwrap_err();
    assert!(matches!(err, ToolError::Timeout { .. }), "{err}");
    assert!(started.elapsed() < Duration::from_secs(60));
}

#[test]
fn unreadable_blend_has_no_result() {
    let Some(blender) = blender() else { return };
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.blend");
    let err = blender
        .run::<_, Value>(
            &ECHO,
            Some(&missing),
            &(),
            dir.path(),
            &RunOptions::default(),
        )
        .unwrap_err();
    // Blender stops on a file it can't read, before running the script.
    assert!(
        matches!(&err, ToolError::NoResult { log, .. } if log.contains("missing.blend")),
        "{err}"
    );
}

/// Prints what detection finds here. With `AVIPACK_EXPECT_TOOLS=1` both tools must be found and supported
/// (for dev machines that have them installed).
#[test]
fn detects_installs_on_this_machine() {
    let env = SearchEnv::current();
    let expect = std::env::var_os("AVIPACK_EXPECT_TOOLS").is_some_and(|v| v == "1");
    for tool in [Tool::Blender, Tool::Painter] {
        let found = discover::discover(tool, &env, None);
        for install in &found.installs {
            eprintln!("{tool}: {install:?}");
        }
        eprintln!("{tool}: chosen {:?}", found.chosen().map(|i| &i.exe));
        if expect {
            let chosen = found.chosen().expect("tool found");
            assert_eq!(chosen.support, Support::Supported, "{chosen:?}");
            // The version resource gives the same version as the registry (used for Steam installs).
            #[cfg(windows)]
            if tool == Tool::Painter {
                let from_exe = avipack_core::tools::version::pe_file_version(&chosen.exe).unwrap();
                assert_eq!(from_exe, chosen.version);
            }
        }
    }
}
