//! Exporting a Painter project's textures (`avipack_core::painter`, and the `.spp` part of `avipack_core::derive`).
//!
//! The tests launch `fake_painter.py --project <json>` as the "Painter" executable: a local Python that serves
//! `run.json` like Painter and has texture sets, the project's export preset and an export that writes small PNGs.
//! Like the real one, it writes an all-black map and still reports success for a source name it can't resolve.
//! Skipped without Python.
//!
//! Live test with the real Painter: `live_export`, only with `AVIPACK_LIVE_PAINTER=1`, Painter installed and port
//! 60041 free (else skipped). It makes its own throwaway project from a cube in a temp folder (never a project of
//! the user's) and exports a copy of it.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use avipack_core::derive::{self, Request};
use avipack_core::derived::{
    DerivedData, ModelData, ModelKind, Severity, TextureRole, TextureSetSource,
};
use avipack_core::model::wireframe;
use avipack_core::painter::{self, codes};
use avipack_core::storage::{InputRecord, Inputs};
use avipack_core::tools::painter::PainterRemote;
use avipack_core::tools::painter_session::{PainterLaunch, PainterSession};
use avipack_core::tools::{RunOptions, Script, SearchEnv, Tool, discover};
use serde_json::{Value, json};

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

fn free_port() -> Option<u16> {
    let listener = TcpListener::bind("[::1]:0").ok()?;
    Some(listener.local_addr().ok()?.port())
}

struct Fake {
    launch: PainterLaunch,
    log: PathBuf,
    dir: tempfile::TempDir,
}

impl Fake {
    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

fn fake(project: &Value) -> Option<Fake> {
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
    let project_file = dir.path().join("project.json");
    std::fs::write(&project_file, project.to_string()).unwrap();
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
        "--project".into(),
        project_file.into(),
    ];
    launch.remote = PainterRemote::with_address("localhost", port);
    launch.startup_timeout = Duration::from_secs(30);
    launch.probe_timeout = Duration::from_secs(10);
    launch.poll_interval = Duration::from_millis(50);
    launch.quit_timeout = Duration::from_secs(5);
    Some(Fake { launch, log, dir })
}

fn project() -> Value {
    json!({
        "textureSets": [
            {"name": "Body", "width": 2048, "height": 2048, "bakedAO": true, "channels": [
                {"type": "BaseColor", "format": "sRGB8"},
                {"type": "Opacity", "format": "L8"},
                {"type": "Metallic", "format": "L8", "flat": true},
                {"type": "Roughness", "format": "L8"},
                {"type": "Normal", "format": "RGB16F"},
                {"type": "Emissive", "format": "sRGB8"},
                {"type": "User0", "format": "L8", "label": "Outline"},
                {"type": "User1", "format": "L8", "label": "Glitter"},
                {"type": "User4", "format": "L16", "label": "Shadow Ramp"},
                {"type": "User2", "format": "L8", "label": "Unused", "flat": true},
            ]},
            {"name": "Hair", "width": 1024, "height": 1024, "channels": [
                {"type": "BaseColor", "format": "sRGB8"},
                {"type": "User0", "format": "L8", "label": "Outline"},
            ]},
        ],
        "exportPreset": "resource://your_assets/avipack_poiyomi_xiexe",
        "resourcePresets": [
            {"url": "resource://starter_assets/Unity", "name": "Unity", "maps": []},
            {"url": "resource://your_assets/avipack_poiyomi_xiexe", "name": "avipack_poiyomi_xiexe", "maps": [
                {"fileName": "$textureSet_PoiyomiMasks", "channels": [
                    {"destChannel": "R", "srcChannel": "L", "srcMapType": "documentMap", "srcMapName": "user0"},
                    {"destChannel": "G", "srcChannel": "L", "srcMapType": "documentMap", "srcMapName": "user1"},
                ]},
                {"fileName": "Resonite/$textureSet_ShadowRampMask", "channels": [
                    {"destChannel": "L", "srcChannel": "L", "srcMapType": "documentMap", "srcMapName": "user4"},
                ]},
            ]},
        ],
    })
}

/// A stand-in `.spp` in a "user" folder, with the folder's listing and the file's hash to check nothing changed.
fn user_spp(dir: &Path) -> (PathBuf, blake3::Hash) {
    let spp = dir.join("My Avatar.spp");
    let bytes: Vec<u8> = (0..50_000u32).map(|i| (i * 13 % 251) as u8).collect();
    std::fs::write(&spp, &bytes).unwrap();
    (spp, blake3::hash(&bytes))
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn export_configs(log: &str) -> Vec<Value> {
    log.lines()
        .filter_map(|l| l.strip_prefix("export "))
        .map(|j| serde_json::from_str(j).unwrap())
        .collect()
}

#[test]
fn exports_every_set_on_a_copy() {
    let Some(fake) = fake(&project()) else {
        return;
    };
    let user = tempfile::tempdir().unwrap();
    let (spp, hash) = user_spp(user.path());
    let before = listing(user.path());
    let work = fake.dir.path().join("cache").join("painter");
    let out = fake.dir.path().join("cache").join("export");
    let options = RunOptions::with_timeout(Duration::from_secs(30));

    let mut session = PainterSession::start(&fake.launch, &work, None).unwrap();
    let r = painter::export(&mut session, &spp, &out, &options).unwrap();
    session.close().unwrap();

    // The user's file is untouched and only the copy was opened; nothing was saved.
    assert_eq!(blake3::hash(&std::fs::read(&spp).unwrap()), hash);
    assert_eq!(listing(user.path()), before);
    let log = fake.log();
    let opened: Vec<_> = log
        .lines()
        .filter_map(|l| l.strip_prefix("open "))
        .collect();
    assert_eq!(opened.len(), 1);
    assert!(Path::new(opened[0]).starts_with(&work), "{opened:?}");
    assert!(!log.contains("SAVE"), "{log}");

    // Sources are export map names, never labels.
    let configs = export_configs(&log);
    assert_eq!(configs.len(), 1);
    let names: Vec<&str> = configs[0]["exportPresets"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["maps"].as_array().unwrap())
        .flat_map(|m| m["channels"].as_array().unwrap())
        .map(|c| c["srcMapName"].as_str().unwrap())
        .collect();
    for label in ["Outline", "Glitter", "Shadow Ramp", "Unused"] {
        assert!(!names.contains(&label), "{label} used as a source");
    }

    assert_eq!(r.texture_sets.len(), 2);
    let body = &r.texture_sets[0];
    assert_eq!(body.name, "Body");
    assert_eq!(body.resolution, 2048);
    assert_eq!(
        body.source,
        TextureSetSource::Painter {
            spp: spp.to_string_lossy().into_owned(),
            export_preset: Some("resource://your_assets/avipack_poiyomi_xiexe".into()),
            export_preset_installed: true,
        }
    );
    let maps: Vec<(Option<TextureRole>, &str, bool)> = body
        .maps
        .iter()
        .map(|m| (m.role, m.channel.as_str(), m.image.has_content))
        .collect();
    assert_eq!(
        maps,
        [
            (Some(TextureRole::BaseColor), "basecolor", true),
            (Some(TextureRole::Normal), "normal", true),
            (Some(TextureRole::Metallic), "metallic", false),
            (Some(TextureRole::Smoothness), "roughness", true),
            (Some(TextureRole::Emission), "emissive", true),
            (Some(TextureRole::Occlusion), "ambientOcclusion", true),
            (None, "user0", true),
            (None, "user1", true),
            (None, "user4", true),
            (None, "user2", false),
        ]
    );
    for m in &body.maps {
        assert!(
            Path::new(&m.image.path).starts_with(&out),
            "{}",
            m.image.path
        );
    }
    let base = &body.maps[0].image;
    assert_eq!((base.width, base.height, base.bit_depth), (4, 4, 8));

    let channel = |name: &str| body.channels.iter().find(|c| c.name == name).unwrap();
    assert_eq!(channel("user0").label, "Outline");
    assert_eq!(channel("user4").format, "L16");
    assert_eq!(
        channel("user0").preset_maps[0].file_name,
        "$textureSet_PoiyomiMasks"
    );
    assert_eq!(channel("user1").preset_maps[0].dest_channels, "G");
    assert_eq!(
        channel("user4").preset_maps[0].file_name,
        "Resonite/$textureSet_ShadowRampMask"
    );
    assert!(channel("user2").preset_maps.is_empty());

    let hair = &r.texture_sets[1];
    // No baked AO and no AO channel: Painter writes no occlusion map, which is expected.
    assert!(!hair.maps.iter().any(|m| m.channel == "ambientOcclusion"));
    assert!(
        !r.warnings.iter().any(|w| w.code == codes::MAP_MISSING),
        "{:?}",
        r.warnings
    );

    let found: Vec<(&str, &str)> = r
        .warnings
        .iter()
        .map(|w| {
            (
                w.code.as_str(),
                w.args
                    .get("map")
                    .or(w.args.get("channel"))
                    .map_or("", String::as_str),
            )
        })
        .collect();
    assert!(found.contains(&(codes::MAP_EMPTY, "Metallic")), "{found:?}");
    assert!(
        found.contains(&(codes::CHANNEL_EMPTY, "user2")),
        "{found:?}"
    );
    assert!(
        !found.iter().any(|w| w.0 == codes::MAP_MISSING),
        "{found:?}"
    );
    let empty = r
        .warnings
        .iter()
        .find(|w| w.code == codes::CHANNEL_EMPTY)
        .unwrap();
    assert_eq!(empty.args["label"], "Unused");
    assert_eq!(empty.args["file"], "My Avatar.spp");
}

#[test]
fn an_unknown_source_name_is_caught_by_the_empty_check() {
    // The fake behaves like Painter: an unknown source map exports black and reports success. A channel type
    // whose export name the app guessed wrong shows up as an empty channel, not as a silent success.
    let mut p = project();
    // Painter knows this channel as "sheenColor", the app asks for "sheencolor".
    p["textureSets"][1]["channels"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type": "SheenColor", "format": "RGB8", "exportName": "sheenColor"}));
    let Some(fake) = fake(&p) else {
        return;
    };
    let user = tempfile::tempdir().unwrap();
    let (spp, _) = user_spp(user.path());
    let mut session =
        PainterSession::start(&fake.launch, &fake.dir.path().join("work"), None).unwrap();
    let r = painter::export(
        &mut session,
        &spp,
        &fake.dir.path().join("out"),
        &RunOptions::with_timeout(Duration::from_secs(30)),
    )
    .unwrap();
    session.close().unwrap();
    let w = r
        .warnings
        .iter()
        .find(|w| w.code == codes::CHANNEL_EMPTY && w.args["set"] == "Hair")
        .expect("empty channel warning");
    assert_eq!(w.args["channel"], "sheencolor");
    assert_eq!(w.severity, Severity::Warning);
}

/// A previous derive whose model is reused, so these tests need no Blender.
fn derive_request(fake: &Fake, spp: &Path) -> Request {
    let model = fake.dir.path().join("user").join("avatar.blend");
    std::fs::create_dir_all(model.parent().unwrap()).unwrap();
    std::fs::write(&model, b"not really a blend").unwrap();
    let mut previous_inputs = Inputs::default();
    previous_inputs.upsert(InputRecord::from_path(&model).unwrap());
    // the earlier derive's material preview, still in the cache
    let cache = fake.dir.path().join("cache");
    let preview = wireframe::file_path(&cache, &previous_inputs.inputs[0].hash);
    wireframe::write(&preview, &wireframe::Wireframe::default()).unwrap();
    let previous = DerivedData {
        app_version: avipack_core::derive::APP_VERSION.into(),
        model: Some(ModelData {
            glb: Some(Default::default()),
            kind: ModelKind::Blend,
            armature: None,
            meshes: vec![],
            materials: vec![],
            skipped_objects: vec![],
            collections: Vec::new(),
        }),
        ..DerivedData::default()
    };
    Request {
        model: Some(model),
        textures: vec![spp.to_owned()],
        avatar_name: "Avatar".into(),
        previous_inputs,
        previous: Some(previous),
        painter_launch: Some(fake.launch.clone()),
        cache_dir: cache,
        ..Request::default()
    }
}

/// What a failed assertion should show: the derive's warnings (with the technical detail) and the fake's log.
fn explain(fake: &Fake, d: &DerivedData) -> String {
    let warnings: Vec<String> = d
        .warnings
        .iter()
        .map(|w| format!("{} {:?}", w.code, w.args.get("detail")))
        .collect();
    format!(
        "warnings: {warnings:#?}
fake log:
{}",
        fake.log()
    )
}

/// How many fake Painters started (`started`) and got their port listening (`listening`).
fn launches(fake: &Fake) -> (usize, usize) {
    let log = fake.log();
    (
        log.matches("started").count(),
        log.matches("listening").count(),
    )
}

fn codes_of(d: &DerivedData) -> Vec<&str> {
    d.warnings.iter().map(|w| w.code.as_str()).collect()
}

#[test]
fn derive_exports_and_keeps_an_unchanged_project() {
    let Some(fake) = fake(&project()) else {
        return;
    };
    let user = tempfile::tempdir().unwrap();
    let (spp, hash) = user_spp(user.path());
    let cancel = Arc::new(AtomicBool::new(false));
    let mut req = derive_request(&fake, &spp);
    let mut steps = Vec::new();
    let first = derive::run(&req, &cancel, &mut |_, s| steps.push(s)).unwrap();
    assert!(
        steps
            .iter()
            .any(|s| matches!(s, derive::Step::Painter(p, _) if *p == spp))
    );
    assert_eq!(
        first.derived.texture_sets.len(),
        2,
        "{}",
        explain(&fake, &first.derived)
    );
    assert!(codes_of(&first.derived).contains(&codes::CHANNEL_EMPTY));
    let cache = fake.dir.path().join("cache").join("painter");
    assert!(!cache.join("session").exists(), "session folder removed");
    assert_eq!(listing(&cache.join("export")).len(), 1);
    assert_eq!(
        launches(&fake),
        (1, 1),
        "{}",
        explain(&fake, &first.derived)
    );

    // Unchanged: Painter is not started again, the sets and warnings are kept.
    req.previous_inputs = first.inputs.clone();
    req.previous = Some(first.derived.clone());
    let second = derive::run(&req, &cancel, &mut |_, _| {}).unwrap();
    assert_eq!(
        launches(&fake),
        (1, 1),
        "not started again
{}",
        explain(&fake, &second.derived)
    );
    assert_eq!(second.derived.texture_sets, first.derived.texture_sets);
    assert_eq!(
        codes_of(&second.derived)
            .iter()
            .filter(|c| c.starts_with("warn-painter-"))
            .count(),
        codes_of(&first.derived)
            .iter()
            .filter(|c| c.starts_with("warn-painter-"))
            .count()
    );

    // The cache was cleared: exported again.
    std::fs::remove_dir_all(&cache).unwrap();
    assert!(!cache.exists());
    let third = derive::run(&req, &cancel, &mut |_, _| {}).unwrap();
    assert_eq!(
        launches(&fake),
        (2, 2),
        "started again on the same port
{}",
        explain(&fake, &third.derived)
    );
    assert_eq!(
        third.derived.texture_sets.len(),
        2,
        "{}",
        explain(&fake, &third.derived)
    );
    assert!(!fake.log().contains("SAVE"));
    assert_eq!(blake3::hash(&std::fs::read(&spp).unwrap()), hash);
}

#[test]
fn derive_leaves_a_taken_port_alone() {
    let Some(mut fake) = fake(&project()) else {
        return;
    };
    // Something (the user's Painter) already listens on the port: nothing is launched or sent.
    let squatter = TcpListener::bind("[::1]:0").unwrap();
    let port = squatter.local_addr().unwrap().port();
    fake.launch.remote = PainterRemote::with_address("localhost", port);
    let user = tempfile::tempdir().unwrap();
    let (spp, _) = user_spp(user.path());
    let req = derive_request(&fake, &spp);
    let out = derive::run(&req, &Arc::new(AtomicBool::new(false)), &mut |_, _| {}).unwrap();
    assert!(out.derived.texture_sets.is_empty());
    let w = out
        .derived
        .warnings
        .iter()
        .find(|w| w.code == "error-painter-port-in-use")
        .expect("port warning");
    assert_eq!(w.severity, Severity::Error);
    assert_eq!(w.args["port"], port.to_string());
    assert_eq!(w.args["file"], "My Avatar.spp");
    // Its message also says how to export by hand.
    assert_eq!(w.args["tool"], "painter");
    assert_eq!(fake.log(), "", "nothing launched");
    drop(squatter);
}

#[test]
fn derive_asks_before_painter_opens_and_can_skip_it() {
    let Some(fake) = fake(&project()) else {
        return;
    };
    let user = tempfile::tempdir().unwrap();
    let (spp, _) = user_spp(user.path());
    let cancel = Arc::new(AtomicBool::new(false));
    let info_on_spp = |d: &DerivedData, code: &str| {
        d.warnings.iter().any(|w| {
            w.code == code && w.severity == Severity::Info && w.args["file"] == "My Avatar.spp"
        })
    };

    // "Never launch Painter": not started, not asked, an info warning instead.
    let mut req = derive_request(&fake, &spp);
    req.never_launch_painter = true;
    let asked = Arc::new(std::sync::Mutex::new(Vec::<Vec<PathBuf>>::new()));
    let a = asked.clone();
    req.confirm_painter = Some(derive::PainterConfirm(Arc::new(move |files| {
        a.lock().unwrap().push(files.to_vec());
        false
    })));
    let out = derive::run(&req, &cancel, &mut |_, _| {}).unwrap();
    assert!(
        info_on_spp(&out.derived, codes::DISABLED),
        "{}",
        explain(&fake, &out.derived)
    );
    assert!(out.derived.texture_sets.is_empty());
    assert!(asked.lock().unwrap().is_empty());
    assert_eq!(fake.log(), "", "nothing launched");

    // Asked with the file, the user skips: not started.
    req.never_launch_painter = false;
    let out = derive::run(&req, &cancel, &mut |_, _| {}).unwrap();
    assert_eq!(*asked.lock().unwrap(), [vec![spp.clone()]]);
    assert!(info_on_spp(&out.derived, codes::SKIPPED));
    assert_eq!(fake.log(), "", "nothing launched");

    // The user goes on: exported as usual.
    req.confirm_painter = Some(derive::PainterConfirm(Arc::new(|_| true)));
    let out = derive::run(&req, &cancel, &mut |_, _| {}).unwrap();
    assert_eq!(
        out.derived.texture_sets.len(),
        2,
        "{}",
        explain(&fake, &out.derived)
    );
    assert_eq!(launches(&fake), (1, 1));

    // Cancelled while the question was open (the export is gone from the cache, so it is asked again): the
    // run stops.
    let c = cancel.clone();
    std::fs::remove_dir_all(fake.dir.path().join("cache").join("painter")).unwrap();
    req.confirm_painter = Some(derive::PainterConfirm(Arc::new(move |_| {
        c.store(true, std::sync::atomic::Ordering::Relaxed);
        false
    })));
    assert!(matches!(
        derive::run(&req, &cancel, &mut |_, _| {}),
        Err(derive::DeriveError::Cancelled)
    ));
}

/// The real Painter on a throwaway project it makes itself (see the module docs).
#[test]
fn live_export() {
    if std::env::var("AVIPACK_LIVE_PAINTER").as_deref() != Ok("1") {
        eprintln!("skipped: set AVIPACK_LIVE_PAINTER=1 to run with the real Painter");
        return;
    }
    let found = discover::discover(Tool::Painter, &SearchEnv::current(), None);
    let Some(exe) = found.chosen().map(|i| i.exe.clone()) else {
        eprintln!("skipped: Substance 3D Painter not found");
        return;
    };
    let mut launch = PainterLaunch::new(exe);
    launch.startup_timeout = Duration::from_secs(5 * 60);
    if launch.remote.is_listening(Duration::from_millis(500)) {
        eprintln!("skipped: port 60041 is taken (a Painter with remote scripting is open)");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mesh = dir.path().join("cube.obj");
    std::fs::write(&mesh, CUBE_OBJ).unwrap();
    let spp = dir.path().join("throwaway.spp");
    let options = RunOptions::with_timeout(Duration::from_secs(10 * 60));
    let fwd = |p: &Path| p.to_string_lossy().replace('\\', "/");

    // Our own instance makes the throwaway project: a cube with opacity and three labelled user channels; a fill
    // layer with a gradient image gives base colour, roughness, user0 and user3 content, user1 stays a single colour.
    let mut session = PainterSession::start(&launch, &dir.path().join("make"), None).unwrap();
    let make = Script {
        name: "make_throwaway.py",
        code: MAKE_THROWAWAY,
    };
    let step = |session: &mut PainterSession, args: Value| {
        let out = session.run::<_, Value>(&make, &args, &options).unwrap();
        session.wait_until_idle(&options).unwrap();
        out.result
    };
    step(&mut session, json!({"step": "create", "mesh": fwd(&mesh)}));
    let gradient = dir.path().join("gradient.png");
    image::GrayImage::from_fn(256, 256, |x, y| image::Luma([((x + y) / 2) as u8]))
        .save(&gradient)
        .unwrap();
    let setup = step(
        &mut session,
        json!({"step": "setup", "image": fwd(&gradient)}),
    );
    eprintln!("setup: {setup:#}");
    step(&mut session, json!({"step": "save", "spp": fwd(&spp)}));
    session.close().unwrap();
    let original = std::fs::read(&spp).unwrap();

    let mut session = PainterSession::start(&launch, &dir.path().join("work"), None).unwrap();
    let out = dir.path().join("out");
    let r = painter::export(&mut session, &spp, &out, &options).unwrap();
    session.close().unwrap();
    eprintln!("{r:#?}");
    if let Some(keep) = std::env::var_os("AVIPACK_LIVE_KEEP") {
        let keep = PathBuf::from(keep);
        let _ = std::fs::remove_dir_all(&keep);
        copy_dir(dir.path(), &keep);
        eprintln!("kept in {}", keep.display());
    }
    assert!(
        !launch.remote.is_listening(Duration::from_millis(500)),
        "the app's Painter is closed"
    );
    assert_eq!(
        std::fs::read(&spp).unwrap(),
        original,
        "the project is unchanged"
    );
    assert_eq!(r.texture_sets.len(), 1);
    let set = &r.texture_sets[0];
    let channel = |name: &str| {
        set.channels
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("{name} listed: {:?}", set.channels))
    };
    assert_eq!(channel("user0").label, "Outline");
    assert_eq!(channel("user1").label, "Glitter");
    assert_eq!(channel("user3").label, "Rim Light");
    assert_eq!(channel("user3").format, "L16");
    // A new project uses Painter's predefined "document channels" preset; its rules are read per stack.
    let TextureSetSource::Painter {
        export_preset,
        export_preset_installed,
        ..
    } = &set.source
    else {
        panic!("{:?}", set.source)
    };
    assert!(
        export_preset.is_some() && *export_preset_installed,
        "{:?}",
        set.source
    );
    assert!(
        channel("user0")
            .preset_maps
            .iter()
            .any(|m| m.file_name.contains("Outline")),
        "{:?}",
        channel("user0").preset_maps
    );
    let map = |channel: &str| {
        set.maps
            .iter()
            .find(|m| m.channel == channel)
            .unwrap_or_else(|| panic!("{channel} exported: {:?}", set.maps))
    };
    for role in [
        TextureRole::BaseColor,
        TextureRole::Normal,
        TextureRole::Smoothness,
    ] {
        assert!(set.maps.iter().any(|m| m.role == Some(role)), "{role:?}");
    }
    assert!(map("basecolor").image.has_content, "base colour painted");
    assert!(map("user0").image.has_content, "user0 painted");
    assert!(map("user3").image.has_content, "user3 painted");
    assert_eq!(map("user3").image.bit_depth, 16);
    assert!(!map("user1").image.has_content, "user1 left flat");
    let warned = |code: &str, channel: &str| {
        r.warnings
            .iter()
            .any(|w| w.code == code && w.args.get("channel").map(String::as_str) == Some(channel))
    };
    assert!(warned(codes::CHANNEL_EMPTY, "user1"), "{:?}", r.warnings);
    assert!(!warned(codes::CHANNEL_EMPTY, "user0"), "{:?}", r.warnings);
    assert!(
        !r.warnings
            .iter()
            .any(|w| w.code == codes::MAP_MISSING || w.code == codes::EXPORT_STATUS),
        "{:?}",
        r.warnings
    );
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            let _ = std::fs::copy(e.path(), target);
        }
    }
}

const MAKE_THROWAWAY: &str = r#"import traceback
import substance_painter.project as p
import substance_painter.textureset as ts

def main(args):
    step = args["step"]
    if step == "create":
        p.create(args["mesh"])
        return None
    if step == "save":
        p.save_as(args["spp"])
        return None
    info = {}
    stack = ts.all_texture_sets()[0].get_stack()
    if ts.ChannelType.Opacity not in stack.all_channels():
        stack.add_channel(ts.ChannelType.Opacity, ts.ChannelFormat.L8)
    for kind, label, fmt in [("User0", "Outline", "L8"), ("User1", "Glitter", "L8"), ("User3", "Rim Light", "L16")]:
        ct, cf = getattr(ts.ChannelType, kind), getattr(ts.ChannelFormat, fmt)
        try:
            stack.add_channel(ct, cf, label)
        except TypeError:
            info["noLabel"] = traceback.format_exc()
            stack.add_channel(ct, cf)
    try:
        import substance_painter.layerstack as ls
        import substance_painter.resource as res
        image = res.import_project_resource(args["image"], res.Usage.TEXTURE)
        rid = image.identifier()
        info["image"] = rid.url()
        with ls.ScopedModification("avipack live test"):
            fill = ls.insert_fill(ls.InsertPosition.from_textureset_stack(stack))
            chans = [ts.ChannelType.BaseColor, ts.ChannelType.Roughness, ts.ChannelType.User0, ts.ChannelType.User3]
            fill.active_channels = set(chans)
            for c in chans:
                fill.set_source(c, rid)
        info["fill"] = "ok"
    except Exception:
        info["fill"] = traceback.format_exc()
    return info
"#;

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
