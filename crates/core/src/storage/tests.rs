use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::*;

fn base(root: &Path) -> BaseFolders {
    BaseFolders {
        config: root.join("cfg"),
        data: root.join("dat"),
        cache: root.join("cch"),
    }
}

fn names() -> AppNames {
    AppNames {
        display_name: "Avipack".into(),
        identifier: "avipack".into(),
        bundle_id: "org.avipack".into(),
    }
}

fn storage(root: &Path) -> Storage {
    let folders = Folders::for_os(Os::current(), &base(root), &AppNames::current());
    Storage::with_folders(folders, Some(root.join("docs")))
}

#[test]
fn folders_windows() {
    let b = BaseFolders {
        config: r"C:\Users\u\AppData\Roaming".into(),
        data: r"C:\Users\u\AppData\Roaming".into(),
        cache: r"C:\Users\u\AppData\Local".into(),
    };
    let f = Folders::for_os(Os::Windows, &b, &names());
    assert_eq!(
        f.config,
        Path::new(r"C:\Users\u\AppData\Roaming")
            .join("Avipack")
            .join("config")
    );
    assert_eq!(
        f.data,
        Path::new(r"C:\Users\u\AppData\Roaming")
            .join("Avipack")
            .join("data")
    );
    assert_eq!(
        f.cache,
        Path::new(r"C:\Users\u\AppData\Local")
            .join("Avipack")
            .join("cache")
    );
}

#[test]
fn folders_linux() {
    let b = BaseFolders {
        config: "/home/u/.config".into(),
        data: "/home/u/.local/share".into(),
        cache: "/home/u/.cache".into(),
    };
    let f = Folders::for_os(Os::Linux, &b, &names());
    assert_eq!(f.config, Path::new("/home/u/.config/avipack"));
    assert_eq!(f.data, Path::new("/home/u/.local/share/avipack"));
    assert_eq!(f.cache, Path::new("/home/u/.cache/avipack"));
}

#[test]
fn folders_macos() {
    let b = BaseFolders {
        config: "/Users/u/Library/Application Support".into(),
        data: "/Users/u/Library/Application Support".into(),
        cache: "/Users/u/Library/Caches".into(),
    };
    let f = Folders::for_os(Os::MacOs, &b, &names());
    assert_eq!(
        f.config,
        Path::new("/Users/u/Library/Application Support/org.avipack")
    );
    assert_eq!(f.data, f.config);
    assert_eq!(f.cache, Path::new("/Users/u/Library/Caches/org.avipack"));
}

#[test]
fn current_names_come_from_identity() {
    let n = AppNames::current();
    assert_eq!(n.display_name, crate::identity::DISPLAY_NAME);
    assert_eq!(n.identifier, crate::identity::IDENTIFIER);
    assert_eq!(n.bundle_id, crate::identity::bundle_id());
}

#[test]
fn resolve_uses_the_identity() {
    let s = Storage::resolve().expect("home folder");
    let f = s.folders();
    for p in [&f.config, &f.data, &f.cache] {
        let s = p.to_string_lossy().to_lowercase();
        assert!(s.contains(crate::identity::IDENTIFIER), "{s}");
    }
    let out = s.default_output_dir("My Avatar").expect("documents");
    assert!(out.ends_with(Path::new(crate::identity::DISPLAY_NAME).join("My Avatar")));
}

#[test]
fn create_open_list_projects() {
    let tmp = tempfile::tempdir().unwrap();
    let s = storage(tmp.path());
    assert!(s.list_projects().unwrap().is_empty());

    let b = s.create_project("Zed").unwrap();
    let a = s.create_project("alpha").unwrap();
    assert_ne!(a.id(), b.id());
    assert!(a.dir().starts_with(s.projects_dir()));
    assert!(a.dir().join("project.json").is_file());

    // not a project: ignored by the list
    fs::create_dir_all(s.projects_dir().join("stray")).unwrap();

    let list = s.list_projects().unwrap();
    assert_eq!(
        list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["alpha", "Zed"]
    );

    let mut opened = s.open_project(a.id()).unwrap();
    assert_eq!(opened.info(), a.info());
    assert_eq!(opened.read_avatar().unwrap(), None);
    assert_eq!(opened.read_derived().unwrap(), None);
    assert!(opened.read_inputs().unwrap().inputs.is_empty());

    let cfg = json!({"name": "alpha", "toggles": []});
    opened.write_avatar(&cfg).unwrap();
    opened.write_derived(&json!({"meshes": []})).unwrap();
    opened.rename("Alpha 2").unwrap();
    let again = s.open_project(a.id()).unwrap();
    assert_eq!(again.read_avatar().unwrap(), Some(cfg));
    assert_eq!(again.info().name, "Alpha 2");
    assert!(!again.dir().join("avatar.json.tmp").exists());

    s.delete_project(b.id()).unwrap();
    assert_eq!(s.list_projects().unwrap().len(), 1);
    assert!(s.open_project(b.id()).is_err());
}

#[test]
fn project_ids_cannot_escape() {
    assert!(ProjectId::parse("../x").is_err());
    assert!(ProjectId::parse("").is_err());
    let id = ProjectId::new_random();
    assert_eq!(ProjectId::parse(id.as_str()).unwrap(), id);
    assert!(serde_json::from_str::<ProjectId>("\"..\\\\evil\"").is_err());
}

#[test]
fn inputs_detect_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("model.fbx");
    let dir = tmp.path().join("textures");
    fs::write(&file, b"one").unwrap();
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("a.png"), b"a").unwrap();
    fs::write(dir.join("sub").join("b.png"), b"b").unwrap();

    let mut inputs = Inputs::default();
    inputs.upsert(InputRecord::from_path(&file).unwrap());
    inputs.upsert(InputRecord::from_path(&dir).unwrap());
    inputs.upsert(InputRecord::from_path(&file).unwrap());
    assert_eq!(inputs.inputs.len(), 2);
    assert_eq!(inputs.get(&dir).unwrap().kind, InputKind::Directory);
    assert!(inputs.is_unchanged(&file).unwrap());
    assert!(inputs.is_unchanged(&dir).unwrap());
    assert!(!inputs.is_unchanged(&tmp.path().join("other")).unwrap());

    fs::write(&file, b"two").unwrap();
    assert!(!inputs.is_unchanged(&file).unwrap());
    fs::write(dir.join("sub").join("b.png"), b"B").unwrap();
    assert!(!inputs.is_unchanged(&dir).unwrap());
    fs::write(dir.join("sub").join("b.png"), b"b").unwrap();
    assert!(inputs.is_unchanged(&dir).unwrap());
    fs::rename(dir.join("a.png"), dir.join("c.png")).unwrap();
    assert!(!inputs.is_unchanged(&dir).unwrap());
    fs::remove_file(&file).unwrap();
    assert!(!inputs.is_unchanged(&file).unwrap());

    assert!(inputs.remove(&file).is_some());
    assert_eq!(inputs.inputs.len(), 1);
}

#[test]
fn inputs_round_trip_through_the_project() {
    let tmp = tempfile::tempdir().unwrap();
    let s = storage(tmp.path());
    let p = s.create_project("x").unwrap();
    let file = tmp.path().join("in.blend");
    fs::write(&file, b"blend").unwrap();
    let mut inputs = Inputs::default();
    inputs.upsert(InputRecord::from_path(&file).unwrap());
    p.write_inputs(&inputs).unwrap();
    let back = s.open_project(p.id()).unwrap().read_inputs().unwrap();
    assert_eq!(back, inputs);
    assert!(back.is_unchanged(&file).unwrap());
}

/// Task 071: a model's collection picks are kept in its record; a record without them (older files) reads with none,
/// and none are written when there are none.
#[test]
fn collection_picks_in_inputs_json() {
    let mut record = InputRecord {
        path: PathBuf::from("/m/avatar.blend"),
        kind: InputKind::File,
        hash: "blake3:00".into(),
        additional_model: None,
        collections: Default::default(),
    };
    let plain = serde_json::to_string(&record).unwrap();
    assert!(!plain.contains("collections"), "{plain}");
    let old = r#"{"path":"/m/avatar.blend","kind":"file","hash":"blake3:00"}"#;
    assert_eq!(serde_json::from_str::<InputRecord>(old).unwrap(), record);

    record.collections = [("Old outfit".to_owned(), false), ("Refs".to_owned(), true)].into();
    let json = serde_json::to_string(&record).unwrap();
    assert!(
        json.contains(r#""collections":{"Old outfit":false,"Refs":true}"#),
        "{json}"
    );
    assert_eq!(serde_json::from_str::<InputRecord>(&json).unwrap(), record);
}

/// Every file under `dir` with its bytes.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        if p.is_dir() {
            out.insert(p.clone(), Vec::new());
            out.extend(snapshot(&p));
        } else {
            out.insert(p.clone(), fs::read(&p).unwrap());
        }
    }
    out
}

fn set_readonly(path: &Path, readonly: bool) {
    let mut perm = fs::metadata(path).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perm.set_readonly(readonly);
    fs::set_permissions(path, perm).unwrap();
}

#[test]
fn nothing_is_written_next_to_inputs() {
    let tmp = tempfile::tempdir().unwrap();
    let input_dir = tmp.path().join("user_avatar");
    fs::create_dir_all(input_dir.join("tex")).unwrap();
    let blend = input_dir.join("avatar.blend");
    fs::write(&blend, b"blend").unwrap();
    fs::write(input_dir.join("tex").join("body.png"), b"png").unwrap();
    let files = [blend.clone(), input_dir.join("tex").join("body.png")];
    let dirs = [input_dir.join("tex"), input_dir.clone()];
    for p in files.iter().chain(&dirs) {
        set_readonly(p, true);
    }
    let before = snapshot(&input_dir);

    let s = storage(&tmp.path().join("app"));
    let p = s.create_project("avatar").unwrap();
    let mut inputs = Inputs::default();
    inputs.upsert(InputRecord::from_path(&blend).unwrap());
    inputs.upsert(InputRecord::from_path(&input_dir.join("tex")).unwrap());
    p.write_inputs(&inputs).unwrap();
    p.write_avatar(&json!({"name": "avatar"})).unwrap();
    p.write_derived(&json!({"blend": blend})).unwrap();
    assert!(inputs.is_unchanged(&blend).unwrap());
    fs::create_dir_all(s.project_cache_dir(p.id())).unwrap();
    s.clear_cache().unwrap();
    s.write_settings(&json!({"language": "en"})).unwrap();

    let after = snapshot(&input_dir);
    for p in files.iter().chain(&dirs) {
        set_readonly(p, false);
    }
    assert_eq!(before, after);
    for f in [&s.folders().config, &s.folders().data, &s.folders().cache] {
        assert!(!f.starts_with(&input_dir));
    }
}

#[test]
fn cache_clearing_keeps_config_and_projects() {
    let tmp = tempfile::tempdir().unwrap();
    let s = storage(tmp.path());
    let p = s.create_project("a").unwrap();
    p.write_avatar(&json!({})).unwrap();
    s.write_settings(&json!({"language": "en"})).unwrap();

    let cache = s.project_cache_dir(p.id());
    fs::create_dir_all(cache.join("painter")).unwrap();
    fs::write(cache.join("painter").join("copy.spp"), b"x").unwrap();
    fs::write(s.folders().cache.join("loose.json"), b"{}").unwrap();

    s.clear_project_cache(p.id()).unwrap();
    assert!(!cache.exists());
    assert!(s.folders().cache.join("loose.json").exists());
    s.clear_cache().unwrap();
    assert!(s.folders().cache.is_dir());
    assert_eq!(fs::read_dir(&s.folders().cache).unwrap().count(), 0);

    assert_eq!(s.read_settings().unwrap(), Some(json!({"language": "en"})));
    assert_eq!(
        s.open_project(p.id()).unwrap().read_avatar().unwrap(),
        Some(json!({}))
    );

    // clearing a cache that was never created is fine
    let empty = storage(&tmp.path().join("fresh"));
    empty.clear_cache().unwrap();
}

#[test]
fn default_output_dir_is_safe() {
    let tmp = tempfile::tempdir().unwrap();
    let s = storage(tmp.path());
    let out = s.default_output_dir("a/b:c?").unwrap();
    assert_eq!(
        out,
        tmp.path()
            .join("docs")
            .join(crate::identity::DISPLAY_NAME)
            .join("a_b_c_")
    );
    assert!(s.default_output_dir("..").unwrap().ends_with("avatar"));
    assert!(s.default_output_dir("CON").unwrap().ends_with("CON_"));
    assert!(!out.exists(), "only a suggestion, nothing is created");
}

fn migrate_case(os: Os) {
    let tmp = tempfile::tempdir().unwrap();
    let b = base(tmp.path());
    let current = Folders::for_os(os, &b, &names());
    let old = Folders::for_os(os, &b, &AppNames::previous("oldname"));
    let older = Folders::for_os(os, &b, &AppNames::previous("oldername"));
    fs::create_dir_all(&old.config).unwrap();
    fs::write(old.config.join("settings.json"), b"{\"v\":1}").unwrap();
    fs::create_dir_all(old.data.join("projects")).unwrap();
    fs::create_dir_all(&old.cache).unwrap();
    fs::create_dir_all(&older.config).unwrap();
    fs::write(older.config.join("settings.json"), b"{\"v\":0}").unwrap();

    let moved = migrate_previous(os, &b, &current, &["oldname", "oldername"]).unwrap();
    assert!(!moved.is_empty());
    assert_eq!(
        fs::read(current.config.join("settings.json")).unwrap(),
        b"{\"v\":1}"
    );
    assert!(current.data.join("projects").is_dir());
    assert!(current.cache.is_dir());
    assert!(!old.config.exists());
    if os == Os::Windows {
        assert!(
            !old.config.parent().unwrap().exists(),
            "empty old root removed"
        );
    }
    // the older one is left alone: the current folders already exist
    assert!(older.config.join("settings.json").exists());

    // runs only once
    fs::create_dir_all(&old.config).unwrap();
    assert!(
        migrate_previous(os, &b, &current, &["oldname"])
            .unwrap()
            .is_empty()
    );
    assert!(old.config.exists());
}

#[test]
fn migrate_windows() {
    migrate_case(Os::Windows);
}

#[test]
fn migrate_linux() {
    migrate_case(Os::Linux);
}

#[test]
fn migrate_macos() {
    migrate_case(Os::MacOs);
}

#[test]
fn migrate_without_old_folders_does_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let b = base(tmp.path());
    let current = Folders::for_os(Os::Linux, &b, &names());
    assert!(
        migrate_previous(Os::Linux, &b, &current, &["gone"])
            .unwrap()
            .is_empty()
    );
    assert!(!current.config.exists());
}

/// A project kept in a project file (doc/storage.md, project file).
mod project_file {
    use super::*;

    fn record(path: &Path, hash: &str) -> InputRecord {
        InputRecord {
            path: path.to_path_buf(),
            kind: InputKind::File,
            hash: hash.into(),
            additional_model: None,
            collections: Default::default(),
        }
    }

    #[test]
    fn paths_in_the_folder_are_relative_others_absolute() {
        let base = std::path::absolute("repo").unwrap();
        let inside = base.join("models").join("body.blend");
        let outside = std::path::absolute("elsewhere").unwrap().join("tex.png");
        assert_eq!(shared_path(&base, &inside), "models/body.blend");
        assert_eq!(
            shared_path(&base, &outside),
            outside.to_string_lossy().as_ref()
        );
        assert_eq!(resolve_path(&base, "models/body.blend"), inside);
        assert_eq!(resolve_path(&base, "./a/../models/body.blend"), inside);
        assert_eq!(
            resolve_path(&base, &outside.to_string_lossy()),
            outside,
            "absolute stays"
        );
    }

    #[test]
    fn suffix_and_name() {
        assert_eq!(project_file_name("My: Avatar"), "My_ Avatar.avipack.json");
        assert!(is_project_file_name(Path::new("x/Fox.Avipack.JSON")));
        assert!(!is_project_file_name(Path::new("x/avatar.json")));
    }

    #[test]
    fn saving_writes_the_file_and_every_change_follows() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(dir.path());
        let repo = dir.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        let model = repo.join("fox.blend");
        let mut p = s.create_project("Fox").unwrap();
        p.write_inputs(&Inputs {
            inputs: vec![record(&model, "blake3:aa")],
        })
        .unwrap();
        let file = repo.join("Fox.avipack.json");
        p.save_to_file(&file).unwrap();
        assert_eq!(p.file(), Some(file.as_path()));
        let raw: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(raw["projectFileVersion"], 1);
        assert_eq!(raw["name"], "Fox");
        assert_eq!(raw["inputs"][0]["path"], "fox.blend");
        assert!(raw["inputs"][0].get("hash").is_none(), "hashes stay local");
        assert!(raw.get("avatar").is_none());

        p.write_avatar(&json!({"name": "Fox", "x": 1})).unwrap();
        p.rename("Fox 2").unwrap();
        let f = ProjectFile::read(&file).unwrap().unwrap();
        assert_eq!(f.avatar, Some(json!({"name": "Fox", "x": 1})));
        assert_eq!(f.name, "Fox 2");
        // the link survives reopening
        let again = s.open_project(p.id()).unwrap();
        assert_eq!(again.file(), Some(file.as_path()));

        // unlinked: the file stays as it was
        p.unlink_file().unwrap();
        p.write_avatar(&json!({"name": "Fox", "x": 2})).unwrap();
        let f = ProjectFile::read(&file).unwrap().unwrap();
        assert_eq!(f.avatar, Some(json!({"name": "Fox", "x": 1})));
        assert!(s.open_project(p.id()).unwrap().file().is_none());
    }

    #[test]
    fn changes_to_the_file_are_read_keeping_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(dir.path());
        let repo = dir.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        let mut p = s.create_project("Fox").unwrap();
        p.write_inputs(&Inputs {
            inputs: vec![record(&repo.join("fox.blend"), "blake3:aa")],
        })
        .unwrap();
        let file = repo.join("fox.avipack.json");
        p.save_to_file(&file).unwrap();
        assert_eq!(
            p.sync_from_file().unwrap(),
            FileSync::Read { changed: false }
        );

        // edited elsewhere (a pull): a texture folder added, the config changed
        let mut f = ProjectFile::read(&file).unwrap().unwrap();
        f.inputs.push(SharedInput {
            path: "textures".into(),
            kind: InputKind::Directory,
            additional_model: None,
            collections: Default::default(),
        });
        f.avatar = Some(json!({"name": "Fox"}));
        fs::write(&file, serde_json::to_vec(&f).unwrap()).unwrap();
        assert_eq!(
            p.sync_from_file().unwrap(),
            FileSync::Read { changed: true }
        );
        let records = p.read_inputs().unwrap();
        assert_eq!(records.inputs.len(), 2);
        assert_eq!(
            records.inputs[0].hash, "blake3:aa",
            "unchanged path keeps its hash"
        );
        assert_eq!(records.inputs[1].path, repo.join("textures"));
        assert!(records.inputs[1].hash.is_empty());
        assert_eq!(p.read_avatar().unwrap(), Some(json!({"name": "Fox"})));

        // a broken file (merge conflict) is an error and is not overwritten
        fs::write(&file, "<<<<<<< HEAD\n").unwrap();
        assert!(p.sync_from_file().is_err());
        assert!(p.write_avatar(&json!({"name": "Fox", "y": 1})).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "<<<<<<< HEAD\n");
        assert_eq!(
            p.read_avatar().unwrap(),
            Some(json!({"name": "Fox", "y": 1})),
            "the app folders keep the change"
        );

        // gone: reported, the app folders' copy is used
        fs::remove_file(&file).unwrap();
        assert_eq!(p.sync_from_file().unwrap(), FileSync::Missing(file.clone()));
    }

    #[test]
    fn opening_a_sent_file_makes_a_project_once() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(dir.path());
        let sent = dir.path().join("sent");
        fs::create_dir_all(&sent).unwrap();
        let file = sent.join("Fox.avipack.json");
        let f = ProjectFile {
            project_file_version: 1,
            name: "Fox".into(),
            inputs: vec![SharedInput {
                path: "fox.fbx".into(),
                kind: InputKind::File,
                additional_model: None,
                collections: Default::default(),
            }],
            avatar: Some(json!({"name": "Fox"})),
        };
        fs::write(&file, serde_json::to_vec(&f).unwrap()).unwrap();
        let p = s.open_project_file(&file).unwrap();
        assert_eq!(p.info().name, "Fox");
        assert_eq!(p.file(), Some(file.as_path()));
        assert_eq!(
            p.read_inputs().unwrap().inputs[0].path,
            sent.join("fox.fbx")
        );
        assert_eq!(p.read_avatar().unwrap(), Some(json!({"name": "Fox"})));
        // opened again: the same project
        let again = s.open_project_file(&file).unwrap();
        assert_eq!(again.id(), p.id());
        assert_eq!(s.list_projects().unwrap().len(), 1);

        // not a project file: refused, no project made
        let other = sent.join("other.json");
        fs::write(&other, "{\"a\": 1}").unwrap();
        assert!(s.open_project_file(&other).is_err());
        assert_eq!(s.list_projects().unwrap().len(), 1);
        // deleting the project leaves the user's file
        s.delete_project(p.id()).unwrap();
        assert!(file.exists());
    }
}
