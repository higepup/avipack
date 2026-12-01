//! The app's own Painter instance (`avipack_core::tools::painter_session`).
//!
//! Most tests launch `fake_painter.py` (a local Python serving `run.json` like Painter) as the "Painter"
//! executable, so launching, the PID check, timeouts and ending the process are real. Skipped without Python.
//!
//! Live tests with the real Painter:
//! - `live_refuses_when_remote_scripting_is_on`: when something already listens on `localhost:60041` (the
//!   user's Painter with remote scripting), only opens and closes a TCP connection there; no request is sent and
//!   nothing is launched (the executable passed is a path that does not exist).
//! - `live_full_session`: only with `AVIPACK_LIVE_PAINTER=1`, Painter installed and the port free. Launches
//!   Painter, creates a throwaway project from a cube in a temp folder, then opens a copy of it.

use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use avipack_core::tools::painter::PainterRemote;
use avipack_core::tools::painter_session::{PainterLaunch, PainterSession, codes};
use avipack_core::tools::{RunOptions, Script, ScriptOutput, SearchEnv, Tool, ToolError, discover};
use serde_json::{Value, json};

/// The Python interpreter itself (`sys.executable`): `python` on `PATH` may be a launcher that starts it as a
/// child, which the PID check would rightly refuse.
fn python() -> Option<PathBuf> {
    ["python3", "python"].into_iter().find_map(|exe| {
        let out = Command::new(exe)
            .args(["-c", "import sys; print(sys.executable)"])
            .output()
            .ok()
            .filter(|o| o.status.success())?;
        let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        path.is_file().then_some(path)
    })
}

/// A free port on the IPv6 loopback (the fake binds `[::1]` like Painter); `None` without IPv6.
fn free_port() -> Option<u16> {
    let listener = TcpListener::bind("[::1]:0").ok()?;
    Some(listener.local_addr().ok()?.port())
}

struct Fake {
    launch: PainterLaunch,
    log: PathBuf,
    _dir: tempfile::TempDir,
    work: PathBuf,
}

fn fake(extra: &[&str]) -> Option<Fake> {
    let Some(py) = python() else {
        eprintln!("skipped: no python on PATH to stand in for Painter");
        return None;
    };
    let Some(port) = free_port() else {
        eprintln!("skipped: no IPv6 loopback");
        return None;
    };
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("fake.log");
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fake_painter.py");
    let mut launch = PainterLaunch::new(py);
    launch.args = vec![
        "-I".into(),
        script.into(),
        "--enable-remote-scripting".into(),
        "--port".into(),
        port.to_string().into(),
        "--log".into(),
        log.clone().into(),
    ];
    launch.args.extend(extra.iter().map(Into::into));
    launch.remote = PainterRemote::with_address("localhost", port);
    launch.startup_timeout = Duration::from_secs(30);
    launch.probe_timeout = Duration::from_secs(10);
    launch.poll_interval = Duration::from_millis(50);
    launch.quit_timeout = Duration::from_secs(5);
    let work = dir.path().join("cache").join("painter");
    Some(Fake {
        launch,
        log,
        work,
        _dir: dir,
    })
}

fn fake_log(fake: &Fake) -> String {
    std::fs::read_to_string(&fake.log).unwrap_or_default()
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

const ECHO: Script<'static> = Script {
    name: "echo.py",
    code: "import os\n\ndef main(args):\n    return {\"echo\": args, \"pid\": os.getpid()}\n",
};

const HANG: Script<'static> = Script {
    name: "hang.py",
    code: "def main(args):\n    return None\n",
};

#[test]
fn opens_a_copy_and_closes_without_saving() {
    let Some(fake) = fake(&["--startup-delay", "0.5", "--busy-after-open", "0.5"]) else {
        return;
    };
    let user_dir = tempfile::tempdir().unwrap();
    let spp = user_dir.path().join("My Avatar.spp");
    let bytes: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
    std::fs::write(&spp, &bytes).unwrap();
    let before_hash = blake3::hash(&bytes);
    let before_listing = listing(user_dir.path());

    let mut session = PainterSession::start(&fake.launch, &fake.work, None).unwrap();
    let opened = session
        .open_copy(&spp, &RunOptions::with_timeout(Duration::from_secs(30)))
        .unwrap();
    assert!(opened.copy.starts_with(&fake.work), "{:?}", opened.copy);
    assert_eq!(opened.copy.file_name().unwrap(), "My Avatar.spp");
    assert_eq!(std::fs::read(&opened.copy).unwrap(), bytes);
    let status = session
        .wait_until_idle(&RunOptions::with_timeout(Duration::from_secs(10)))
        .unwrap();
    assert!(status.project_open && status.ready && !status.busy);

    let out: ScriptOutput<Value> = session
        .run(
            &ECHO,
            &json!({"a": "Hüte"}),
            &RunOptions::with_timeout(Duration::from_secs(10)),
        )
        .unwrap();
    assert_eq!(out.result["echo"]["a"], "Hüte");
    assert_eq!(out.pid, session.pid());
    assert_eq!(out.app_version.as_deref(), Some("11.0.2"));
    session.close().unwrap();

    let log = fake_log(&fake);
    let copy = opened.copy.to_string_lossy().replace('\\', "/");
    assert!(log.contains(&format!("open {copy}")), "{log}");
    assert!(log.contains(&format!("close {copy}")), "{log}");
    assert!(log.contains("quit"), "{log}");
    assert!(!log.contains("SAVE"), "{log}");
    assert!(!log.contains(&spp.to_string_lossy().replace('\\', "/")));
    assert_eq!(blake3::hash(&std::fs::read(&spp).unwrap()), before_hash);
    assert_eq!(listing(user_dir.path()), before_listing);
}

/// Several `.spp` in one session: the earlier copy is closed before the next opens and is never deleted while
/// Painter may hold it (Windows refuses that; the derive step failed on the second file).
#[test]
fn a_second_project_closes_the_first_and_gets_its_own_folder() {
    let Some(fake) = fake(&[]) else {
        return;
    };
    let user_dir = tempfile::tempdir().unwrap();
    let first = user_dir.path().join("2.spp");
    let second = user_dir.path().join("Body.spp");
    std::fs::write(&first, b"first").unwrap();
    std::fs::write(&second, b"second").unwrap();
    let options = RunOptions::with_timeout(Duration::from_secs(30));

    let mut session = PainterSession::start(&fake.launch, &fake.work, None).unwrap();
    let a = session.open_copy(&first, &options).unwrap();
    // Stands in for Painter holding the open project's file.
    let held = std::fs::File::open(&a.copy).unwrap();
    let b = session.open_copy(&second, &options).unwrap();
    assert_ne!(a.copy.parent(), b.copy.parent());
    assert_eq!(std::fs::read(&a.copy).unwrap(), b"first");
    assert_eq!(std::fs::read(&b.copy).unwrap(), b"second");
    drop(held);
    session.close().unwrap();

    let log = fake_log(&fake);
    let a_path = a.copy.to_string_lossy().replace('\\', "/");
    let b_path = b.copy.to_string_lossy().replace('\\', "/");
    let close_a = log.find(&format!("close {a_path}")).expect(&log);
    let open_b = log.find(&format!("open {b_path}")).expect(&log);
    assert!(close_a < open_b, "{log}");
    assert!(!log.contains("SAVE"), "{log}");
}

#[test]
fn refuses_when_the_port_is_taken_without_sending_anything() {
    let Ok(listener) = TcpListener::bind("[::1]:0") else {
        eprintln!("skipped: no IPv6 loopback");
        return;
    };
    let port = listener.local_addr().unwrap().port();
    let received = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&received);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(500)))
                .unwrap();
            let mut buf = [0u8; 16];
            if matches!(stream.read(&mut buf), Ok(n) if n > 0) {
                flag.store(true, Ordering::SeqCst);
            }
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let mut launch = PainterLaunch::new(dir.path().join("no-such-painter.exe"));
    launch.remote = PainterRemote::with_address("localhost", port);
    let err = PainterSession::start(&launch, &dir.path().join("work"), None).unwrap_err();
    assert!(
        matches!(err, ToolError::PortInUse { port: p } if p == port),
        "{err}"
    );
    assert_eq!(err.code(), "error-painter-port-in-use");
    assert_eq!(err.args()["port"], port.to_string());
    std::thread::sleep(Duration::from_millis(700));
    assert!(!received.load(Ordering::SeqCst), "a request was sent");
    assert!(!dir.path().join("work").exists(), "nothing is prepared");
}

#[test]
fn another_process_answering_stops_the_session() {
    let Some(fake) = fake(&["--report-pid", "1"]) else {
        return;
    };
    let err = PainterSession::start(&fake.launch, &fake.work, None).unwrap_err();
    assert!(
        matches!(err, ToolError::WrongInstance { actual: 1, .. }),
        "{err}"
    );
    // Only the startup probe ran; nothing else was sent.
    assert_eq!(fake_log(&fake).matches("run ").count(), 1);
}

#[test]
fn painter_exiting_at_startup_is_reported() {
    let Some(mut fake) = fake(&[]) else {
        return;
    };
    // Without the flag the fake exits at once, like a Painter that fails to start.
    fake.launch
        .args
        .retain(|a| a.to_str() != Some("--enable-remote-scripting"));
    let err = PainterSession::start(&fake.launch, &fake.work, None).unwrap_err();
    assert!(matches!(err, ToolError::Exited { .. }), "{err}");
    assert!(err.log().unwrap().contains("AssertionError"), "{err:?}");
}

#[test]
fn a_hanging_script_times_out_and_ends_the_instance() {
    let Some(fake) = fake(&["--hang-on", "hang.py"]) else {
        return;
    };
    let mut session = PainterSession::start(&fake.launch, &fake.work, None).unwrap();
    let started = Instant::now();
    let err = session
        .run::<_, Value>(
            &HANG,
            &(),
            &RunOptions::with_timeout(Duration::from_millis(500)),
        )
        .unwrap_err();
    assert!(matches!(err, ToolError::Timeout { .. }), "{err}");
    assert!(started.elapsed() < Duration::from_secs(10));
    let err = session
        .run::<_, Value>(&ECHO, &(), &RunOptions::default())
        .unwrap_err();
    assert!(matches!(err, ToolError::Remote { .. }), "{err}");
}

#[test]
fn cancel_ends_a_running_script() {
    let Some(fake) = fake(&["--hang-on", "hang.py"]) else {
        return;
    };
    let mut session = PainterSession::start(&fake.launch, &fake.work, None).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        flag.store(true, Ordering::SeqCst);
    });
    let options = RunOptions {
        timeout: Duration::from_secs(60),
        cancel: Some(cancel),
    };
    let started = Instant::now();
    let err = session.run::<_, Value>(&HANG, &(), &options).unwrap_err();
    assert!(matches!(err, ToolError::Cancelled { .. }), "{err}");
    assert!(started.elapsed() < Duration::from_secs(10));
    session.close().unwrap();
}

#[test]
fn close_ends_a_painter_that_cannot_quit_by_itself() {
    let Some(fake) = fake(&["--no-qt"]) else {
        return;
    };
    let session = PainterSession::start(&fake.launch, &fake.work, None).unwrap();
    let started = Instant::now();
    session.close().unwrap();
    assert!(started.elapsed() < Duration::from_secs(4), "no quit wait");
    assert!(!fake_log(&fake).contains("quit"));
}

fn real_painter() -> Option<PathBuf> {
    let found = discover::discover(Tool::Painter, &SearchEnv::current(), None);
    let exe = found.chosen().map(|i| i.exe.clone());
    if exe.is_none() {
        eprintln!("skipped: Substance 3D Painter not found");
    }
    exe
}

#[test]
fn live_refuses_when_remote_scripting_is_on() {
    if real_painter().is_none() {
        return;
    }
    let remote = PainterRemote::new();
    if !remote.is_listening(Duration::from_millis(500)) {
        eprintln!("skipped: nothing listens on localhost:60041");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    // A path that does not exist: even if the port became free in between, nothing would be launched.
    let launch = PainterLaunch::new(dir.path().join("not-painter.exe"));
    let err = PainterSession::start(&launch, &dir.path().join("work"), None).unwrap_err();
    assert!(matches!(err, ToolError::PortInUse { port: 60041 }), "{err}");
}

#[test]
fn live_full_session() {
    if std::env::var_os("AVIPACK_LIVE_PAINTER").is_none() {
        eprintln!("skipped: set AVIPACK_LIVE_PAINTER=1 to launch the real Painter");
        return;
    }
    let Some(exe) = real_painter() else {
        return;
    };
    if PainterRemote::new().is_listening(Duration::from_millis(500)) {
        eprintln!("skipped: port 60041 is taken (a Painter with remote scripting is open)");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mesh = dir.path().join("cube.obj");
    std::fs::write(&mesh, CUBE_OBJ).unwrap();
    let spp = dir.path().join("throwaway.spp");
    let mut launch = PainterLaunch::new(exe);
    launch.startup_timeout = Duration::from_secs(5 * 60);
    let options = RunOptions::with_timeout(Duration::from_secs(5 * 60));

    // Our own instance: make the throwaway project the copy is taken from.
    let mut session = PainterSession::start(&launch, &dir.path().join("make"), None).unwrap();
    let make = Script {
        name: "make_throwaway.py",
        code: "import substance_painter.project as p\n\ndef main(args):\n    p.create(args['mesh'])\n    return None\n",
    };
    let save = Script {
        name: "save_throwaway.py",
        code: "import substance_painter.project as p\n\ndef main(args):\n    p.save_as(args['spp'])\n    return None\n",
    };
    let fwd = |p: &Path| p.to_string_lossy().replace('\\', "/");
    session
        .run::<_, Value>(&make, &json!({"mesh": fwd(&mesh)}), &options)
        .unwrap();
    session.wait_until_idle(&options).unwrap();
    session
        .run::<_, Value>(&save, &json!({"spp": fwd(&spp)}), &options)
        .unwrap();
    session.close().unwrap();
    let original = std::fs::read(&spp).unwrap();

    let mut session = PainterSession::start(&launch, &dir.path().join("work"), None).unwrap();
    let opened = session.open_copy(&spp, &options).unwrap();
    assert!(
        opened
            .warnings
            .iter()
            .all(|w| w.code != codes::ORIGINAL_OPEN),
        "{:?}",
        opened.warnings
    );
    let out: ScriptOutput<Value> = session.run(&ECHO, &json!({}), &options).unwrap();
    assert_eq!(out.pid, session.pid());
    let pid = session.pid();
    session.close().unwrap();
    assert_eq!(std::fs::read(&spp).unwrap(), original);
    assert!(!PainterRemote::new().is_listening(Duration::from_millis(500)));
    eprintln!("live session ran in Painter process {pid}");
}

const CUBE_OBJ: &str = "o Cube
v -1 -1 1
v 1 -1 1
v -1 1 1
v 1 1 1
v -1 1 -1
v 1 1 -1
v -1 -1 -1
v 1 -1 -1
vt 0 0
vt 1 0
vt 0 1
vt 1 1
vn 0 0 1
vn 0 1 0
vn 0 0 -1
vn 0 -1 0
vn 1 0 0
vn -1 0 0
usemtl Body
f 1/1/1 2/2/1 4/4/1 3/3/1
f 3/1/2 4/2/2 6/4/2 5/3/2
f 5/1/3 6/2/3 8/4/3 7/3/3
f 7/1/4 8/2/4 2/4/4 1/3/4
f 2/1/5 8/2/5 6/4/5 4/3/5
f 7/1/6 1/2/6 3/4/6 5/3/6
";
