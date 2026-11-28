//! Unity project reader against the hand-written fixture in `tests/fixtures/unity-project`: a 2022.3 project with
//! the SDK from the VCC, VRCFury from git, Poiyomi imported into `Assets/`, an earlier import of the app's package,
//! an avatar prefab made of an FBX instance with added components and a nested prefab, a scene with another avatar,
//! and a binary prefab.
//!
//! The fixture's own folder is `Assets/Avipack`: rename it with the app's display name.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use avipack_core::config::{ChainOrigin, ColliderShape};
use avipack_core::derived::{
    DependencySource, DerivedData, Severity, UnityDependency, UnityProjectData,
};
use avipack_core::identity::DISPLAY_NAME;
use avipack_core::unity::UnityGuid;
use avipack_core::unity::project::{UnityProject, compare_dependencies, match_avatar, read};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unity-project")
}

/// Copies a folder; every file of the copy is set read-only.
fn copy_read_only(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_read_only(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
            let mut perms = fs::metadata(&target).unwrap().permissions();
            perms.set_readonly(true);
            fs::set_permissions(&target, perms).unwrap();
        }
    }
}

/// Every file and folder with its content and modification time.
fn snapshot(dir: &Path, out: &mut BTreeMap<PathBuf, (Vec<u8>, SystemTime)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let meta = fs::metadata(entry.path()).unwrap();
        if meta.is_dir() {
            out.insert(entry.path(), (Vec::new(), meta.modified().unwrap()));
            snapshot(&entry.path(), out);
        } else {
            out.insert(
                entry.path(),
                (fs::read(entry.path()).unwrap(), meta.modified().unwrap()),
            );
        }
    }
}

fn make_writable(dir: &Path) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            make_writable(&entry.path());
        } else {
            let mut perms = fs::metadata(entry.path()).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            fs::set_permissions(entry.path(), perms).unwrap();
        }
    }
}

fn read_fixture(avatar: &str) -> (UnityProjectData, Vec<avipack_core::derived::Warning>) {
    read(&fixture(), avatar).unwrap()
}

#[test]
fn project_folder_is_unchanged() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("project");
    copy_read_only(&fixture(), &project);
    let mut before = BTreeMap::new();
    snapshot(&project, &mut before);

    let (data, _) = read(&project, "Example").unwrap();
    assert!(data.avatar.is_some());

    let mut after = BTreeMap::new();
    snapshot(&project, &mut after);
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        after.keys().collect::<Vec<_>>()
    );
    for (k, v) in &before {
        assert!(after.get(k) == Some(v), "changed: {}", k.display());
    }
    make_writable(&project);
}

#[test]
fn not_a_project() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(UnityProject::open(tmp.path()).is_err());
}

#[test]
fn guids_and_editor_version() {
    let project = UnityProject::open(&fixture()).unwrap();
    assert_eq!(project.editor_version().as_deref(), Some("2022.3.22f1"));
    let fbx: UnityGuid = "f0000000000000000000000000000001".parse().unwrap();
    assert_eq!(project.guid_of("Assets/Example/Example.fbx"), Some(fbx));
    assert_eq!(project.path_of(&fbx), Some("Assets/Example/Example.fbx"));
    // the package cache maps to Packages/<name>, folders Unity ignores are not indexed
    assert!(
        project
            .guid_of("Packages/com.vrcfury.vrcfury/Runtime/VRCFury.cs")
            .is_some()
    );
    assert!(project.guid_of("Assets/Ignored~/x.txt").is_none());

    let (data, _) = read_fixture("Example");
    let app = format!("Assets/{DISPLAY_NAME}");
    assert_eq!(
        data.guids,
        BTreeMap::from([
            (app.clone(), "10000000000000000000000000000001".to_owned()),
            (
                format!("{app}/Example"),
                "10000000000000000000000000000002".to_owned()
            ),
            (
                format!("{app}/Example/Example.fbx"),
                "10000000000000000000000000000003".to_owned()
            ),
        ])
    );
}

#[test]
fn dependencies() {
    let (data, warnings) = read_fixture("Example");
    let deps: Vec<_> = data
        .dependencies
        .iter()
        .map(|d| {
            (
                d.dependency,
                d.version.as_deref(),
                d.source,
                d.path.as_str(),
            )
        })
        .collect();
    assert_eq!(
        deps,
        vec![
            (
                UnityDependency::VrchatAvatars,
                Some("3.7.0"),
                DependencySource::Vpm,
                "Packages/com.vrchat.avatars"
            ),
            (
                UnityDependency::VrchatBase,
                Some("3.7.0"),
                DependencySource::Vpm,
                "Packages/com.vrchat.base"
            ),
            (
                UnityDependency::Vrcfury,
                Some("1.1100.0"),
                DependencySource::Upm,
                "Packages/com.vrcfury.vrcfury"
            ),
            (
                UnityDependency::PoiyomiToon,
                None,
                DependencySource::Assets,
                "Assets/_PoiyomiShaders"
            ),
        ]
    );
    assert!(
        !warnings
            .iter()
            .any(|w| w.code == "warn-unity-dependency-missing")
    );

    let compared = compare_dependencies(
        &data.dependencies,
        &[
            (UnityDependency::VrchatAvatars, "3.8.0"),
            (UnityDependency::Vrcfury, "1.1000.0"),
            (UnityDependency::VrchatBase, "3.7.0"),
            (UnityDependency::PoiyomiToon, "9.2.0"),
        ],
    );
    let codes: Vec<_> = compared
        .iter()
        .map(|w| (w.code.as_str(), w.args.get("package").unwrap().as_str()))
        .collect();
    assert_eq!(
        codes,
        vec![
            ("warn-unity-dependency-older", "com.vrchat.avatars"),
            ("warn-unity-dependency-newer", "com.vrcfury.vrcfury"),
            ("warn-unity-dependency-version-unknown", "com.poiyomi.toon"),
        ]
    );
    let missing = compare_dependencies(&[], &[]);
    assert_eq!(missing.len(), 3);
    assert!(
        missing
            .iter()
            .all(|w| w.code == "warn-unity-dependency-missing" && w.severity == Severity::Warning)
    );
}

#[test]
fn finds_avatars_and_scripts() {
    let (data, warnings) = read_fixture("Example");
    let found: Vec<_> = data
        .avatars
        .iter()
        .map(|a| (a.file.as_str(), a.root.as_str()))
        .collect();
    assert_eq!(
        found,
        vec![
            ("Assets/Example/Example.prefab", "Example Avatar"),
            ("Assets/Scenes/Other.unity", "Other")
        ]
    );
    // the binary prefab is reported, not fatal
    assert!(warnings.iter().any(
        |w| w.code == "warn-unity-file-unreadable" && w.args["file"] == "Assets/Broken.prefab"
    ));
    let scripts: Vec<_> = data
        .scripts
        .iter()
        .map(|s| (s.component.as_str(), s.guid.as_str(), s.file_id))
        .collect();
    assert!(scripts.contains(&(
        "VRCAvatarDescriptor",
        "e0000000000000000000000000000001",
        542108242
    )));
    assert!(scripts.contains(&(
        "VRCPhysBone",
        "e0000000000000000000000000000002",
        1661641543
    )));
    assert!(scripts.contains(&(
        "VRCPhysBoneCollider",
        "e0000000000000000000000000000002",
        -1631200897
    )));

    // matching: file name (spaces and case ignored), root name, nothing
    assert_eq!(
        match_avatar(&data.avatars, "example").unwrap().root,
        "Example Avatar"
    );
    assert_eq!(
        match_avatar(&data.avatars, "Example_Avatar").unwrap().file,
        "Assets/Example/Example.prefab"
    );
    assert_eq!(match_avatar(&data.avatars, "other").unwrap().root, "Other");
    assert!(match_avatar(&data.avatars, "Nobody").is_none());
    let (none, warnings) = read_fixture("Nobody");
    assert!(none.avatar.is_none());
    assert!(
        warnings
            .iter()
            .any(|w| w.code == "warn-unity-avatar-not-found")
    );
}

#[test]
fn physbones_and_colliders() {
    let (data, _) = read_fixture("Example");
    let avatar = data.avatar.unwrap();
    assert_eq!(avatar.models, vec!["Assets/Example/Example.fbx"]);
    let pb = &avatar.physbones;

    let names: Vec<_> = pb.colliders.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["Chest", "Chest 2"]);
    assert_eq!(pb.colliders[0].bone, "Chest");
    assert_eq!(
        pb.colliders[0].shape,
        ColliderShape::Capsule {
            radius: 0.1,
            height: 0.3
        }
    );
    assert_eq!(pb.colliders[0].offset, [0.0, 0.05, 0.0]);
    assert_eq!(
        pb.colliders[1].shape,
        ColliderShape::Sphere { radius: 0.04 }
    );

    assert_eq!(pb.chains.len(), 2);
    let hair = &pb.chains[0];
    assert_eq!(hair.root_bone, "Hair");
    assert_eq!(hair.ignored_bones, vec!["Chest"]);
    assert_eq!(hair.origin, ChainOrigin::UnityProject);
    assert_eq!(hair.colliders, vec!["Chest", "Chest 2"]);
    assert_eq!(
        (
            hair.settings.pull,
            hair.settings.spring,
            hair.settings.stiffness
        ),
        (0.4, 0.6, 0.3)
    );
    assert_eq!(
        (
            hair.settings.gravity,
            hair.settings.radius,
            hair.settings.max_stretch
        ),
        (0.1, 0.05, 0.0)
    );
    assert!(hair.settings.allow_grabbing);
    assert!(hair.settings.allow_self_collision);

    // from the nested Hat prefab: rootTransform empty -> its own GameObject
    let hat = &pb.chains[1];
    assert_eq!(hat.root_bone, "Hat");
    assert!(!hat.settings.allow_grabbing);
    assert!(
        hat.settings.allow_self_collision,
        "allowCollision 2 with allowSelf"
    );
    assert_eq!(hat.settings.max_stretch, 0.5);

    // the scene's other root object is not part of the "Other" avatar
    let (other, _) = read_fixture("Other");
    assert!(other.avatar.unwrap().physbones.chains.is_empty());
}

#[test]
fn materials() {
    let (data, warnings) = read_fixture("Example");
    let avatar = data.avatar.unwrap();

    assert_eq!(avatar.model_remaps.len(), 1);
    assert_eq!(avatar.model_remaps[0].source, "Body");
    assert_eq!(
        avatar.model_remaps[0].material,
        "a0000000000000000000000000000001"
    );

    let slots: Vec<_> = avatar
        .renderer_slots
        .iter()
        .map(|s| (s.renderer.as_deref(), s.slot, s.material.as_str()))
        .collect();
    assert_eq!(
        slots,
        vec![
            (Some("Body"), 1, "a0000000000000000000000000000002"),
            (Some("Hat"), 0, "a0000000000000000000000000000002"),
        ]
    );

    let mats: Vec<_> = avatar.materials.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(mats, vec!["Hat", "Body"]);
    let body = avatar.materials.iter().find(|m| m.name == "Body").unwrap();
    assert_eq!(body.path, "Assets/Example/Body.mat");
    assert_eq!(body.shader, ".poiyomi/Poiyomi Toon");
    assert_eq!(
        body.shader_path.as_deref(),
        Some("Assets/_PoiyomiShaders/Shaders/Poiyomi Toon.shader")
    );
    assert!(body.poiyomi);
    assert_eq!(body.textures.len(), 1, "empty texture slots are left out");
    assert_eq!(
        body.textures["_MainTex"].path.as_deref(),
        Some("Assets/Example/Body_BaseMap.png")
    );
    assert_eq!(body.floats["_Cutoff"], 0.5);
    assert_eq!(body.colors["_Color"], [1.0, 0.5, 0.25, 1.0]);

    let hat = avatar.materials.iter().find(|m| m.name == "Hat").unwrap();
    assert_eq!(hat.shader, "builtin:46");
    assert!(!hat.poiyomi);
    assert!(
        warnings
            .iter()
            .any(|w| w.code == "warn-unity-material-not-poiyomi" && w.args["material"] == "Hat")
    );
}

#[test]
fn derived_round_trip() {
    let (data, _) = read_fixture("Example");
    let derived = DerivedData {
        unity_project: Some(data),
        ..Default::default()
    };
    assert_eq!(DerivedData::from_json(&derived.to_json()).unwrap(), derived);
}

#[test]
fn fingerprint_covers_only_what_the_reader_reads() {
    use avipack_core::unity::project::fingerprint;
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("project");
    copy_read_only(&fixture(), &project);
    make_writable(&project);
    let base = fingerprint(&project, "Example").unwrap();
    assert!(base.starts_with("blake3:"));
    assert_eq!(fingerprint(&project, "Example").unwrap(), base);

    // What the editor writes while open, and binary assets (their `.meta` is what the reader sees).
    for dir in [
        "Temp",
        "Logs",
        "Library/Artifacts",
        "Library/PackageCache/x@1/Runtime",
    ] {
        fs::create_dir_all(project.join(dir)).unwrap();
    }
    fs::write(project.join("Temp/UnityLockfile"), b"lock").unwrap();
    fs::write(project.join("Logs/AssetImportWorker0.log"), b"log").unwrap();
    fs::write(project.join("Library/ArtifactDB"), b"db").unwrap();
    fs::write(
        project.join("Library/PackageCache/x@1/Runtime/x.dll"),
        b"dll",
    )
    .unwrap();
    fs::write(
        project.join("Assets/Avipack/Example/Example.fbx"),
        b"new model bytes",
    )
    .unwrap();
    fs::write(project.join("Assets/Ignored~/x.txt.meta"), b"guid: 0").unwrap();
    assert_eq!(fingerprint(&project, "Example").unwrap(), base);

    // The avatar searched for, a `.meta`, a prefab and a cached package's manifest change it.
    assert_ne!(fingerprint(&project, "Other").unwrap(), base);
    let meta = project.join("Assets/Avipack/Example/Example.fbx.meta");
    let original = fs::read(&meta).unwrap();
    fs::write(&meta, [original.as_slice(), b"\n"].concat()).unwrap();
    assert_ne!(fingerprint(&project, "Example").unwrap(), base);
    fs::write(&meta, &original).unwrap();
    assert_eq!(fingerprint(&project, "Example").unwrap(), base);
    fs::write(project.join("Library/PackageCache/x@1/package.json"), b"{}").unwrap();
    assert_ne!(fingerprint(&project, "Example").unwrap(), base);

    assert!(fingerprint(&tmp.path().join("missing"), "Example").is_err());
}
