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
        list.iter()
            .map(|p| p.info.name.as_str())
            .collect::<Vec<_>>(),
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

/// An old project kept in a project file (doc/storage.md, project file; task 085): only read now, and opening the
/// file makes it a project folder (task 125).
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

    /// An old project in the app folders linked to the project file `file` (what task 085 wrote).
    fn linked(s: &Storage, name: &str, file: &Path) -> Project {
        let p = s.create_project(name).unwrap();
        let mut info: serde_json::Value =
            serde_json::from_slice(&fs::read(p.dir().join("project.json")).unwrap()).unwrap();
        info["file"] = json!(file);
        fs::write(
            p.dir().join("project.json"),
            serde_json::to_vec(&info).unwrap(),
        )
        .unwrap();
        s.open_project(p.id()).unwrap()
    }

    fn write_file(file: &Path, f: &ProjectFile) {
        fs::write(file, serde_json::to_vec(f).unwrap()).unwrap();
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
        assert_eq!(project_folder_name("My: Avatar"), "My_ Avatar.avipack");
        assert!(is_project_file_name(Path::new("x/Fox.Avipack.JSON")));
        assert!(!is_project_file_name(Path::new("x/avatar.json")));
    }

    /// A linked old project still reads changes made to its file (a pull), keeping hashes; a broken or missing file
    /// is reported and never written.
    #[test]
    fn changes_to_an_old_file_are_read_keeping_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(dir.path());
        let repo = dir.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        let file = repo.join("fox.avipack.json");
        write_file(
            &file,
            &ProjectFile {
                project_file_version: 1,
                name: "Fox".into(),
                inputs: vec![SharedInput {
                    path: "fox.blend".into(),
                    kind: InputKind::File,
                    additional_model: None,
                    collections: Default::default(),
                }],
                avatar: None,
            },
        );
        let mut p = linked(&s, "Fox", &file);
        p.write_inputs(&Inputs {
            inputs: vec![record(&repo.join("fox.blend"), "blake3:aa")],
        })
        .unwrap();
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
        write_file(&file, &f);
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

        // a broken file (merge conflict) is an error; the app never writes the file
        fs::write(&file, "<<<<<<< HEAD\n").unwrap();
        assert!(p.sync_from_file().is_err());
        p.write_avatar(&json!({"name": "Fox", "y": 1})).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "<<<<<<< HEAD\n");

        // gone: reported, the project's own copy is used
        fs::remove_file(&file).unwrap();
        assert_eq!(p.sync_from_file().unwrap(), FileSync::Missing(file.clone()));
    }

    /// Opening an old project file makes a project folder next to it, once; a file that is not a project file is
    /// refused; deleting the project leaves the user's file.
    #[test]
    fn an_old_project_file_opens_as_a_folder_next_to_it() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(dir.path());
        let sent = dir.path().join("sent");
        fs::create_dir_all(&sent).unwrap();
        fs::write(sent.join("fox.fbx"), b"fbx").unwrap();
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
        write_file(&file, &f);
        let before = fs::read(&file).unwrap();
        let p = s.open_project_file(&file).unwrap();
        assert_eq!(p.info().name, "Fox");
        assert_eq!(p.dir(), sent.join("Fox.avipack"));
        assert!(!p.in_app_folders());
        assert_eq!(
            p.read_inputs().unwrap().inputs[0].path,
            sent.join("fox.fbx")
        );
        let raw: serde_json::Value =
            serde_json::from_slice(&fs::read(p.inputs_file()).unwrap()).unwrap();
        assert_eq!(raw["inputs"][0]["relative"], "../fox.fbx");
        assert_eq!(p.read_avatar().unwrap(), Some(json!({"name": "Fox"})));
        assert_eq!(fs::read(&file).unwrap(), before, "the old file is left");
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
        assert!(!sent.join("Fox.avipack").exists());
        assert!(s.list_projects().unwrap().is_empty());
    }

    /// An old app-folders project kept in a project file moves into a folder next to the file when the file is
    /// opened; the link is dropped.
    #[test]
    fn an_old_linked_project_moves_next_to_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(dir.path());
        let repo = dir.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        fs::write(repo.join("fox.blend"), b"blend").unwrap();
        let file = repo.join("Fox.avipack.json");
        write_file(
            &file,
            &ProjectFile {
                project_file_version: 1,
                name: "Fox".into(),
                inputs: vec![SharedInput {
                    path: "fox.blend".into(),
                    kind: InputKind::File,
                    additional_model: None,
                    collections: Default::default(),
                }],
                avatar: Some(json!({"name": "Fox", "x": 1})),
            },
        );
        let old = linked(&s, "Fox", &file);
        let old_dir = old.dir().to_path_buf();
        let p = s.open_project_file(&file).unwrap();
        assert_eq!(p.id(), old.id(), "the same project");
        assert_eq!(p.dir(), repo.join("Fox.avipack"));
        assert!(p.file().is_none());
        assert!(!old_dir.exists(), "moved out of the app folders");
        assert_eq!(
            p.read_avatar().unwrap(),
            Some(json!({"name": "Fox", "x": 1}))
        );
        assert_eq!(s.open_project(p.id()).unwrap().dir(), p.dir());
    }
}

/// Projects in a folder of their own (doc/storage.md, project folder; task 125).
mod project_folder {
    use super::*;

    fn record(path: &Path) -> InputRecord {
        InputRecord::from_path(path).unwrap()
    }

    fn raw(path: &Path) -> serde_json::Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    /// `root/avatar/` with `Fox.blend`, `tex/a.png`, and `root/outside/b.png`.
    fn files(root: &Path) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let avatar = root.join("avatar");
        fs::create_dir_all(avatar.join("tex")).unwrap();
        fs::create_dir_all(root.join("outside")).unwrap();
        let model = avatar.join("Fox.blend");
        fs::write(&model, b"blend").unwrap();
        fs::write(avatar.join("tex").join("a.png"), b"a").unwrap();
        let outside = root.join("outside").join("b.png");
        fs::write(&outside, b"b").unwrap();
        (avatar.clone(), model, avatar.join("tex"), outside)
    }

    #[test]
    fn a_new_project_lands_next_to_the_model() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let (avatar, model, _, _) = files(dir.path());
        let p = s
            .create_project_in(model.parent().unwrap(), "Fox", &[])
            .unwrap();
        assert_eq!(p.dir(), avatar.join("Fox.avipack"));
        assert!(p.dir().join("project.json").is_file());
        let list = s.list_projects().unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].found && !list[0].in_app_folders);
        assert_eq!(list[0].dir, p.dir());
        assert_eq!(s.open_project(p.id()).unwrap().dir(), p.dir());
        // the name taken: a numbered folder
        let second = s.create_project_in(&avatar, "Fox", &[]).unwrap();
        assert_eq!(second.dir(), avatar.join("Fox 2.avipack"));
        // nothing machine-specific in project.json
        let info = raw(&p.dir().join("project.json"));
        assert!(info.get("file").is_none());
        assert_eq!(info["name"], "Fox");
    }

    #[test]
    fn relative_and_absolute_paths_are_written_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let (avatar, model, tex, outside) = files(dir.path());
        let p = s.create_project_in(&avatar, "Fox", &[]).unwrap();
        let inputs = Inputs {
            inputs: vec![record(&model), record(&tex), record(&outside)],
        };
        p.write_inputs(&inputs).unwrap();
        let json = raw(&p.inputs_file());
        assert_eq!(json["inputs"][0]["relative"], "../Fox.blend");
        assert_eq!(json["inputs"][0]["path"], json!(model));
        assert_eq!(json["inputs"][1]["relative"], "../tex");
        assert!(
            json["inputs"][2].get("relative").is_none(),
            "outside: absolute only"
        );
        assert_eq!(json["inputs"][2]["path"], json!(outside));
        assert_eq!(p.read_inputs().unwrap(), inputs);

        // written only when it changed: an unchanged write leaves a read-only file alone
        set_readonly(&p.inputs_file(), true);
        p.write_inputs(&inputs).unwrap();
        set_readonly(&p.inputs_file(), false);
    }

    #[test]
    fn a_moved_folder_still_opens() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let (avatar, model, tex, outside) = files(dir.path());
        let p = s.create_project_in(&avatar, "Fox", &[]).unwrap();
        p.write_inputs(&Inputs {
            inputs: vec![record(&model), record(&tex), record(&outside)],
        })
        .unwrap();
        let a_png = tex.join("a.png");
        let blend_tex = avatar.join("Fox_skin.png");
        fs::write(&blend_tex, b"skin").unwrap();
        p.write_derived(&json!({"images": [a_png, blend_tex]}))
            .unwrap();

        // moved with the model (the whole avatar folder): relative paths
        let moved = dir.path().join("moved");
        fs::rename(&avatar, &moved).unwrap();
        let p2 = s.open_project_folder(&moved.join("Fox.avipack")).unwrap();
        assert_eq!(p2.id(), p.id(), "the same project, its place updated");
        let back = p2.read_inputs().unwrap();
        assert_eq!(back.inputs[0].path, moved.join("Fox.blend"));
        assert_eq!(back.inputs[1].path, moved.join("tex"));
        assert_eq!(back.inputs[2].path, outside);
        assert!(back.is_unchanged(&moved.join("Fox.blend")).unwrap());
        let d = p2.read_derived().unwrap().unwrap();
        assert_eq!(d["images"][0], json!(moved.join("tex").join("a.png")));
        assert_eq!(s.open_project(p.id()).unwrap().dir(), p2.dir());
        // the next save writes the absolute paths of this place
        p2.write_inputs(&back).unwrap();
        p2.write_derived(&d).unwrap();

        // the folder moved alone: the absolute paths are used
        let alone = dir.path().join("alone");
        fs::create_dir_all(&alone).unwrap();
        fs::rename(moved.join("Fox.avipack"), alone.join("Fox.avipack")).unwrap();
        let p3 = s
            .open_project_folder(&alone.join("Fox.avipack").join("project.json"))
            .unwrap();
        let back = p3.read_inputs().unwrap();
        assert_eq!(back.inputs[0].path, moved.join("Fox.blend"));
        assert_eq!(back.inputs[1].path, moved.join("tex"));
        let d = p3.read_derived().unwrap().unwrap();
        assert_eq!(d["images"][0], json!(moved.join("tex").join("a.png")));
        assert_eq!(d["images"][1], json!(moved.join("Fox_skin.png")));
    }

    #[test]
    fn an_input_found_by_neither_path_is_located_by_its_hash() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let (avatar, model, tex, outside) = files(dir.path());
        let p = s.create_project_in(&avatar, "Fox", &[]).unwrap();
        p.write_inputs(&Inputs {
            inputs: vec![record(&model), record(&tex), record(&outside)],
        })
        .unwrap();
        // the outside texture moved and renamed, the model moved
        let new_home = dir.path().join("new home");
        fs::create_dir_all(new_home.join("deep")).unwrap();
        fs::rename(&outside, new_home.join("deep").join("renamed.png")).unwrap();
        fs::write(new_home.join("Fox.blend"), b"another model").unwrap();
        fs::create_dir_all(new_home.join("deep").join("x")).unwrap();
        fs::rename(&model, new_home.join("deep").join("x").join("Fox.blend")).unwrap();

        let mut inputs = p.read_inputs().unwrap();
        // the missing ones keep both their forms when written again
        p.write_inputs(&inputs).unwrap();
        assert_eq!(
            raw(&p.inputs_file())["inputs"][0]["relative"],
            "../Fox.blend"
        );
        let found = locate_inputs(&mut inputs, &new_home);
        assert_eq!(found, [model.clone(), outside.clone()]);
        assert_eq!(
            inputs.inputs[0].path,
            new_home.join("deep").join("x").join("Fox.blend"),
            "the same content, not the same name in another place"
        );
        assert_eq!(
            inputs.inputs[2].path,
            new_home.join("deep").join("renamed.png")
        );
        assert!(inputs.inputs.iter().all(|r| r.is_unchanged().unwrap()));
    }

    #[test]
    fn switching_the_place_moves_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let (avatar, model, tex, _) = files(dir.path());
        let mut p = s.create_project_in(&avatar, "Fox", &[]).unwrap();
        let inputs = Inputs {
            inputs: vec![record(&model), record(&tex)],
        };
        p.write_inputs(&inputs).unwrap();
        p.write_avatar(&json!({"name": "Fox"})).unwrap();

        let elsewhere = dir.path().join("projects");
        fs::create_dir_all(&elsewhere).unwrap();
        s.move_project(&mut p, &elsewhere, &[]).unwrap();
        assert_eq!(p.dir(), elsewhere.join("Fox.avipack"));
        assert!(!avatar.join("Fox.avipack").exists());
        assert_eq!(p.read_inputs().unwrap(), inputs);
        let json = raw(&p.inputs_file());
        assert!(
            json["inputs"][0].get("relative").is_none(),
            "not next to it any more"
        );
        assert_eq!(s.open_project(p.id()).unwrap().dir(), p.dir());
        assert_eq!(p.read_avatar().unwrap(), Some(json!({"name": "Fox"})));

        // back next to the model
        s.move_project(&mut p, &avatar, &[]).unwrap();
        assert_eq!(p.dir(), avatar.join("Fox.avipack"));
        assert_eq!(
            raw(&p.inputs_file())["inputs"][0]["relative"],
            "../Fox.blend"
        );
        assert_eq!(s.list_projects().unwrap().len(), 1);

        // renamed: the folder follows; a name whose folder is taken is refused
        s.rename_project(&mut p, "Wolf").unwrap();
        assert_eq!(p.dir(), avatar.join("Wolf.avipack"));
        assert_eq!(s.open_project(p.id()).unwrap().info().name, "Wolf");
        fs::create_dir_all(avatar.join("Taken.avipack")).unwrap();
        assert!(matches!(
            s.rename_project(&mut p, "Taken"),
            Err(StorageError::FolderTaken(_))
        ));
        assert_eq!(p.info().name, "Wolf");
    }

    #[test]
    fn unity_assets_texture_folders_and_read_only_folders_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let unity = dir.path().join("MyUnity");
        let assets = unity.join("Assets").join("Avatar");
        fs::create_dir_all(&assets).unwrap();
        fs::create_dir_all(unity.join("ProjectSettings")).unwrap();
        match s.create_project_in(&assets, "Fox", &[]) {
            Err(StorageError::Refused(PlaceRefusal::UnityProject {
                project,
                folder,
                suggestion,
            })) => {
                assert_eq!(project, unity);
                assert_eq!(folder, "Assets");
                assert_eq!(suggestion, unity, "next to Assets");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(fs::read_dir(&assets).unwrap().count(), 0);

        let tex = dir.path().join("textures");
        fs::create_dir_all(tex.join("sub")).unwrap();
        assert!(matches!(
            s.create_project_in(&tex.join("sub"), "Fox", std::slice::from_ref(&tex)),
            Err(StorageError::Refused(PlaceRefusal::InputFolder(_)))
        ));

        let ro = dir.path().join("readonly");
        fs::create_dir_all(&ro).unwrap();
        set_readonly(&ro, true);
        let refused = s.create_project_in(&ro, "Fox", &[]);
        set_readonly(&ro, false);
        assert!(matches!(
            refused,
            Err(StorageError::Refused(PlaceRefusal::ReadOnly(_)))
        ));
        assert!(s.list_projects().unwrap().is_empty());

        // moving there is refused the same way, the project stays where it was
        let mut p = s.create_project("Fox").unwrap();
        assert!(s.move_project(&mut p, &assets, &[]).is_err());
        assert!(p.in_app_folders() && p.dir().is_dir());
    }

    fn unity_at(root: &Path) -> PathBuf {
        fs::create_dir_all(root.join("Assets")).unwrap();
        fs::create_dir_all(root.join("ProjectSettings")).unwrap();
        root.to_path_buf()
    }

    #[test]
    fn only_unitys_own_folders_are_refused_in_a_unity_project() {
        let dir = tempfile::tempdir().unwrap();
        let unity = unity_at(&dir.path().join("MyUnity"));
        let own = |rel: &str| unity_own_folder(&unity, &unity.join(rel));
        for rel in [
            "Assets",
            "assets/Fox",
            "PACKAGES",
            "Library/PackageCache",
            "library",
            "Temp",
            "logs",
            "Obj",
            "ProjectSettings",
            "usersettings/x",
        ] {
            // none of these but two exist: the name decides
            let first = rel.split('/').next().unwrap();
            assert!(own(rel).unwrap().eq_ignore_ascii_case(first), "{rel}");
            assert!(
                matches!(
                    check_placement(&unity.join(rel), &[]),
                    Err(StorageError::Refused(PlaceRefusal::UnityProject { .. }))
                ),
                "{rel}"
            );
        }
        for rel in ["", "Avatars", "Avatars/Assets", "Assets2", "Builds/Library"] {
            assert_eq!(own(rel), None, "{rel}");
            fs::create_dir_all(unity.join(rel)).unwrap();
            check_placement(&unity.join(rel), &[]).unwrap();
        }
        assert_eq!(unity_own_folder(&unity, dir.path()), None);
        assert_eq!(
            unity_own_folder(&unity, &dir.path().join("Other/Assets")),
            None
        );
        if cfg!(any(windows, target_os = "macos")) {
            let shouted = PathBuf::from(unity.to_string_lossy().to_uppercase());
            assert!(unity_own_folder(&unity, &shouted.join("ASSETS")).is_some());
        }

        // a texture folder given as an input stays refused, in a Unity project too, and is not suggested
        let refused = |at: &Path, textures: &Path| match check_placement(at, &[textures.into()]) {
            Err(StorageError::Refused(r)) => r,
            other => panic!("{other:?}"),
        };
        let avatars = unity.join("Avatars");
        assert_eq!(
            refused(&avatars, &avatars),
            PlaceRefusal::InputFolder(avatars.clone())
        );
        assert!(matches!(
            refused(&unity.join("Assets"), &unity),
            PlaceRefusal::UnityProject { suggestion, .. } if suggestion == dir.path()
        ));

        // a Unity project in another one's Assets: only outside of both, or next to the outer Assets
        let inner = unity_at(&unity.join("Assets").join("Inner"));
        for (at, project) in [(inner.join("Assets"), &inner), (inner.clone(), &unity)] {
            match refused(&at, &dir.path().join("none")) {
                PlaceRefusal::UnityProject {
                    project: p,
                    suggestion,
                    ..
                } => {
                    assert_eq!(&p, project);
                    assert_eq!(suggestion, unity);
                }
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn a_project_folder_and_outputs_next_to_assets_leave_the_unity_project_unchanged() {
        use crate::unity::project::fingerprint;
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let unity = unity_at(&dir.path().join("MyUnity"));
        let model = unity.join("Assets").join("Fox.fbx");
        fs::write(&model, b"fox").unwrap();
        fs::write(unity.join("Assets").join("Fox.fbx.meta"), b"guid: 1").unwrap();
        let before = fingerprint(&unity, "Fox").unwrap();

        // moved there from elsewhere
        let mut p = s.create_project_in(dir.path(), "Fox", &[]).unwrap();
        let inputs = Inputs {
            inputs: vec![
                record(&model),
                InputRecord {
                    hash: before.clone(),
                    ..record(&unity)
                },
            ],
        };
        p.write_inputs(&inputs).unwrap();
        s.move_project(&mut p, &unity, &[]).unwrap();
        assert_eq!(p.dir(), unity.join("Fox.avipack"));
        fs::write(unity.join("Fox.unitypackage"), b"out").unwrap();
        assert_eq!(fingerprint(&unity, "Fox").unwrap(), before);

        // the model is relative to the folder; the Unity project, which holds it, stays absolute
        let json = raw(&p.inputs_file());
        assert_eq!(json["inputs"][0]["relative"], "../Assets/Fox.fbx");
        assert!(json["inputs"][1].get("relative").is_none());
        let back = s.open_project(p.id()).unwrap().read_inputs().unwrap();
        assert_eq!(back, inputs);
    }

    #[test]
    fn an_old_app_folders_project_moves_into_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let (avatar, model, _, _) = files(dir.path());
        let mut p = s.create_project("Fox").unwrap();
        let old = p.dir().to_path_buf();
        let inputs = Inputs {
            inputs: vec![record(&model)],
        };
        p.write_inputs(&inputs).unwrap();
        assert!(raw(&p.inputs_file())["inputs"][0].get("relative").is_none());
        p.write_derived(&json!({"x": 1})).unwrap();
        s.move_project(&mut p, &avatar, &[]).unwrap();
        assert!(!old.exists());
        assert!(!p.in_app_folders());
        assert_eq!(p.dir(), avatar.join("Fox.avipack"));
        assert_eq!(
            raw(&p.inputs_file())["inputs"][0]["relative"],
            "../Fox.blend"
        );
        let list = s.list_projects().unwrap();
        assert_eq!(list.len(), 1);
        assert!(!list[0].in_app_folders);
        assert_eq!(
            s.open_project(p.id()).unwrap().read_derived().unwrap(),
            Some(json!({"x": 1}))
        );
    }

    #[test]
    fn derived_json_holds_no_cache_path() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let (avatar, model, _, _) = files(dir.path());
        let p = s.create_project_in(&avatar, "Fox", &[]).unwrap();
        p.write_inputs(&Inputs {
            inputs: vec![record(&model)],
        })
        .unwrap();
        let export = s
            .project_cache_dir(p.id())
            .join("painter")
            .join("export")
            .join("Body_BaseColor.png");
        fs::create_dir_all(export.parent().unwrap()).unwrap();
        fs::write(&export, b"png").unwrap();
        let derived = json!({"textures": [{"path": export}], "model": {"path": model}});
        p.write_derived(&derived).unwrap();
        let text = fs::read_to_string(p.derived_file()).unwrap();
        let cache = s.folders().cache.to_string_lossy().replace('\\', "\\\\");
        assert!(!text.contains(&cache), "{text}");
        assert!(
            text.contains("\"$cache/painter/export/Body_BaseColor.png\""),
            "{text}"
        );
        assert!(text.contains("\"$project/../Fox.blend\""), "{text}");
        assert_eq!(
            p.read_derived_checked().unwrap(),
            Some((derived.clone(), false))
        );
        // the cache cleared: the key no longer finds its file
        s.clear_project_cache(p.id()).unwrap();
        assert!(p.read_derived_checked().unwrap().unwrap().1);
    }

    #[test]
    fn the_project_list_shows_missing_folders_and_copies_get_a_new_id() {
        let dir = tempfile::tempdir().unwrap();
        let s = storage(&dir.path().join("app"));
        let (avatar, _, _, _) = files(dir.path());
        let p = s.create_project_in(&avatar, "Fox", &[]).unwrap();

        // a copy of the folder opened: a new id, both listed
        let copy_parent = dir.path().join("copy");
        fs::create_dir_all(&copy_parent).unwrap();
        fs::create_dir_all(copy_parent.join("Fox.avipack")).unwrap();
        fs::copy(
            p.dir().join("project.json"),
            copy_parent.join("Fox.avipack").join("project.json"),
        )
        .unwrap();
        let copy = s
            .open_project_folder(&copy_parent.join("Fox.avipack"))
            .unwrap();
        assert_ne!(copy.id(), p.id());
        assert_eq!(s.list_projects().unwrap().len(), 2);
        // opened again: keeps its new id
        let again = s
            .open_project_folder(&copy_parent.join("Fox.avipack"))
            .unwrap();
        assert_eq!(again.id(), copy.id());

        // the original moved away by hand: not found, then located
        let away = dir.path().join("away");
        fs::create_dir_all(&away).unwrap();
        fs::rename(p.dir(), away.join("Fox.avipack")).unwrap();
        let list = s.list_projects().unwrap();
        let entry = list.iter().find(|e| e.info.id == *p.id()).unwrap();
        assert!(!entry.found);
        assert_eq!(entry.info.name, "Fox");
        assert!(s.open_project(p.id()).is_err());
        assert!(matches!(
            s.locate_project(p.id(), &copy_parent.join("Fox.avipack")),
            Err(StorageError::OtherProject(_))
        ));
        let located = s.locate_project(p.id(), &away.join("Fox.avipack")).unwrap();
        assert_eq!(located.dir(), away.join("Fox.avipack"));
        assert!(s.list_projects().unwrap().iter().all(|e| e.found));

        // removed from the list: the folder stays
        s.forget_project(p.id()).unwrap();
        assert_eq!(s.list_projects().unwrap().len(), 1);
        assert!(away.join("Fox.avipack").join("project.json").is_file());
    }

    #[test]
    fn a_project_folder_in_a_texture_folder_does_not_change_its_hash() {
        let dir = tempfile::tempdir().unwrap();
        let (avatar, _, _, _) = files(dir.path());
        let (_, before) = hash_path(&avatar).unwrap();
        let s = storage(&dir.path().join("app"));
        let p = s.create_project_in(&avatar, "Fox", &[]).unwrap();
        p.write_avatar(&json!({"name": "Fox"})).unwrap();
        assert_eq!(hash_path(&avatar).unwrap().1, before);
        assert!(is_project_path(p.dir()));
        assert!(is_project_path(&p.dir().join("project.json")));
        assert!(!is_project_path(&avatar));
    }
}
