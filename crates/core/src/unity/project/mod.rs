//! Reads an optional Unity project folder (doc/app_control.md, Unity row). Only reads: nothing in the project is
//! ever created, changed or deleted, and Unity is never launched.
//!
//! - `.meta` GUIDs of every asset ([`UnityProject::guid_of`]); the ones under `Assets/<display name>` are earlier
//!   imports of the app's package and are reused so a new import overwrites them in place
//! - installed versions of the VRChat SDK, VRCFury and Poiyomi, compared with the built-against versions
//! - the project's avatars, and of the matched one its PhysBones, colliders and materials
//!
//! [`read`] does all of it and fills [`UnityProjectData`] for `derived.json`.

pub(crate) mod avatar;
mod index;
mod packages;
pub(crate) mod yaml;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use packages::{BUILT_AGAINST, PACKAGE_IDS, compare as compare_dependencies};

use crate::derived::{
    InstalledDependency, Severity, UnityAvatar, UnityAvatarRef, UnityProjectData, Warning,
};
use crate::identity::DISPLAY_NAME;
use crate::unity::UnityGuid;

/// The folder is not a Unity project, or can't be read.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// No `Assets` folder.
    #[error("not a Unity project (no Assets folder): {0}")]
    NotAProject(PathBuf),
    /// Reading the folder failed.
    #[error("reading the Unity project failed: {0}")]
    Io(#[from] io::Error),
}

/// An opened Unity project: its folder and the GUID index of its assets.
#[derive(Debug, Clone)]
pub struct UnityProject {
    root: PathBuf,
    index: index::GuidIndex,
}

impl UnityProject {
    /// Indexes the project's `.meta` files.
    pub fn open(root: &Path) -> Result<Self, ProjectError> {
        if !root.join("Assets").is_dir() {
            return Err(ProjectError::NotAProject(root.to_owned()));
        }
        Ok(Self {
            root: root.to_owned(),
            index: index::GuidIndex::build(root)?,
        })
    }

    /// The project folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// GUID of the asset at a project path (`Assets/...`, `Packages/<name>/...`).
    pub fn guid_of(&self, path: &str) -> Option<UnityGuid> {
        self.index.get(path).map(|a| a.guid)
    }

    /// Project path of a GUID.
    pub fn path_of(&self, guid: &UnityGuid) -> Option<&str> {
        self.index.path_of(guid)
    }

    /// Project path -> GUID of everything under `folder` (the folder itself included).
    pub fn guids_under(&self, folder: &str) -> BTreeMap<String, UnityGuid> {
        self.index
            .under(folder)
            .map(|(p, a)| (p.to_owned(), a.guid))
            .collect()
    }

    /// Unity editor version (`m_EditorVersion` in `ProjectSettings/ProjectVersion.txt`).
    pub fn editor_version(&self) -> Option<String> {
        let text = fs::read_to_string(self.root.join("ProjectSettings").join("ProjectVersion.txt"))
            .ok()?;
        text.lines()
            .find_map(|l| l.strip_prefix("m_EditorVersion:"))
            .map(|v| v.trim().to_owned())
    }

    /// Installed SDK / VRCFury / Poiyomi packages.
    pub fn dependencies(&self) -> Vec<InstalledDependency> {
        packages::installed(&self.root)
    }

    /// Every avatar in the project's prefabs and scenes, the warnings met while reading them.
    pub fn avatars(&self) -> (Vec<UnityAvatarRef>, Vec<Warning>) {
        let mut r = avatar::Reader::new(&self.index);
        let found = r.find_avatars();
        (found, r.warnings)
    }

    /// Reads one avatar in full.
    pub fn read_avatar(&self, avatar: &UnityAvatarRef) -> (Option<UnityAvatar>, Vec<Warning>) {
        let mut r = avatar::Reader::new(&self.index);
        let read = r.read_avatar(avatar);
        (read, r.warnings)
    }
}

/// Avatar names compared without case, spaces and punctuation.
fn simplify(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The avatar of `found` that is this app's avatar `name`: same root or file name; a prefab wins over a scene.
pub fn match_avatar<'a>(found: &'a [UnityAvatarRef], name: &str) -> Option<&'a UnityAvatarRef> {
    let want = simplify(name);
    let stem = |a: &UnityAvatarRef| {
        let file = a.file.rsplit('/').next().unwrap_or(&a.file);
        simplify(file.rsplit_once('.').map_or(file, |(s, _)| s))
    };
    let matches = |a: &&UnityAvatarRef| simplify(&a.root) == want || stem(a) == want;
    found
        .iter()
        .filter(matches)
        .find(|a| a.file.ends_with(".prefab"))
        .or_else(|| found.iter().find(matches))
}

/// A content hash of what [`read`] looks at, for `inputs.json`: the avatar name it searches for,
/// `ProjectSettings/ProjectVersion.txt`, and the path and content of every text file the reader may open under
/// `Assets/`, `Packages/` and `Library/PackageCache/` (`.meta`, prefabs, scenes, materials, shaders, package
/// manifests). Binary assets, the rest of `Library/`, `Temp/` and `Logs/` are left out, so the hash stays cheap
/// on a large project and does not change while the editor has it open. `blake3:<hex>`, like
/// [`crate::storage::hash_path`].
pub fn fingerprint(root: &Path, avatar_name: &str) -> io::Result<String> {
    // A missing folder is an error like any missing input; a folder that isn't a project still gets a hash, and
    // `read` reports it.
    fs::metadata(root)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"avatar\0");
    hasher.update(avatar_name.as_bytes());
    hasher.update(&[0]);
    let version = root.join("ProjectSettings").join("ProjectVersion.txt");
    if let Ok(bytes) = fs::read(&version) {
        hasher.update(b"ProjectSettings/ProjectVersion.txt\0");
        hasher.update(blake3::hash(&bytes).as_bytes());
    }
    index::fingerprint(root, &mut hasher)?;
    Ok(format!("blake3:{}", hasher.finalize().to_hex()))
}

/// Reads everything for `derived.json`: GUIDs under `Assets/<display name>`, dependencies (with warnings against
/// [`BUILT_AGAINST`]), the avatars, and the one matching `avatar_name` in full.
pub fn read(
    root: &Path,
    avatar_name: &str,
) -> Result<(UnityProjectData, Vec<Warning>), ProjectError> {
    let project = UnityProject::open(root)?;
    let dependencies = project.dependencies();
    let mut warnings = compare_dependencies(&dependencies, BUILT_AGAINST);

    let mut reader = avatar::Reader::new(&project.index);
    let avatars = reader.find_avatars();
    let avatar = match match_avatar(&avatars, avatar_name) {
        Some(a) => reader.read_avatar(a),
        None => {
            if !avatars.is_empty() {
                reader.warnings.push(Warning {
                    severity: Severity::Info,
                    code: "warn-unity-avatar-not-found".into(),
                    args: BTreeMap::from([("avatar".into(), avatar_name.to_owned())]),
                    subject: None,
                });
            }
            None
        }
    };
    warnings.append(&mut reader.warnings);

    let guids = project
        .guids_under(&format!("Assets/{DISPLAY_NAME}"))
        .into_iter()
        .map(|(p, g)| (p, g.to_string()))
        .collect();
    let data = UnityProjectData {
        path: root.to_string_lossy().into_owned(),
        editor_version: project.editor_version(),
        dependencies,
        scripts: reader.scripts,
        avatars,
        avatar,
        guids,
    };
    Ok((data, warnings))
}
