//! The user's inputs for one project (doc/ui.md, user input section): one model file (required), any number of
//! texture inputs (`.spp`, image files, folders) and an optional Unity project folder.
//!
//! The selection is stored in the project's `inputs.json` ([`Inputs`]). A record with an empty hash has not
//! been derived yet; the derive step fills in the hashes. The role of each path is not stored: it follows from
//! the path itself ([`classify`]).

use std::path::{Path, PathBuf};

use avipack_core::storage::{InputKind, InputRecord, Inputs};

/// Model formats Blender reads (doc/specification.md).
pub const MODEL_EXTENSIONS: &[&str] = &["blend", "fbx", "gltf", "glb"];
/// Texture formats: Painter projects and images.
pub const TEXTURE_EXTENSIONS: &[&str] = &[
    "spp", "png", "jpg", "jpeg", "tga", "tif", "tiff", "exr", "psd",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Model,
    Texture,
    UnityProject,
}

/// What a dropped or picked path is. `None` for anything the app can't use.
pub fn classify(path: &Path) -> Option<Role> {
    if path.is_dir() {
        return Some(if is_unity_project(path) {
            Role::UnityProject
        } else {
            Role::Texture
        });
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if MODEL_EXTENSIONS.contains(&ext.as_str()) {
        Some(Role::Model)
    } else if TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
        Some(Role::Texture)
    } else {
        None
    }
}

/// A Unity project folder has `Assets` and `ProjectSettings`.
pub fn is_unity_project(dir: &Path) -> bool {
    dir.join("Assets").is_dir() && dir.join("ProjectSettings").is_dir()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputSet {
    pub model: Option<PathBuf>,
    pub textures: Vec<PathBuf>,
    pub unity_project: Option<PathBuf>,
}

impl InputSet {
    /// Adds a path in the role it was picked for. A model or Unity project replaces the previous one; a
    /// texture input already in the list is not added twice.
    pub fn set(&mut self, role: Role, path: PathBuf) {
        let path = std::path::absolute(&path).unwrap_or(path);
        match role {
            Role::Model => self.model = Some(path),
            Role::UnityProject => self.unity_project = Some(path),
            Role::Texture => {
                if !self.textures.contains(&path) {
                    self.textures.push(path);
                }
            }
        }
    }

    /// Adds a dropped path by what it is; returns its role, `None` (nothing added) if it can't be used.
    pub fn add(&mut self, path: PathBuf) -> Option<Role> {
        let role = classify(&path)?;
        self.set(role, path);
        Some(role)
    }

    pub fn remove(&mut self, path: &Path) {
        if self.model.as_deref() == Some(path) {
            self.model = None;
        }
        if self.unity_project.as_deref() == Some(path) {
            self.unity_project = None;
        }
        self.textures.retain(|t| t != path);
    }

    /// Every path, model first.
    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.model
            .iter()
            .chain(&self.textures)
            .chain(&self.unity_project)
    }

    /// Whether derive can run (the model is required).
    pub fn is_ready(&self) -> bool {
        self.model.is_some()
    }

    /// The selection from a project's `inputs.json`. Paths that are no longer there keep the role their
    /// extension gives (a missing folder counts as textures), so the user sees and can remove them.
    pub fn from_records(inputs: &Inputs) -> Self {
        let mut set = Self::default();
        for r in &inputs.inputs {
            let role = classify(&r.path).or(match r.kind {
                InputKind::Directory => Some(Role::Texture),
                InputKind::File => None,
            });
            if let Some(role) = role {
                set.set(role, r.path.clone());
            }
        }
        set
    }

    /// The selection as `inputs.json`, keeping the hashes `previous` has for the same paths (empty = not
    /// derived yet).
    pub fn to_records(&self, previous: &Inputs) -> Inputs {
        Inputs {
            inputs: self
                .paths()
                .map(|p| {
                    previous.get(p).cloned().unwrap_or_else(|| InputRecord {
                        path: p.clone(),
                        kind: if p.is_dir() {
                            InputKind::Directory
                        } else {
                            InputKind::File
                        },
                        hash: String::new(),
                    })
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn classifies_by_extension_and_folder() {
        let dir = tempfile::tempdir().unwrap();
        let unity = dir.path().join("proj");
        fs::create_dir_all(unity.join("Assets")).unwrap();
        fs::create_dir_all(unity.join("ProjectSettings")).unwrap();
        let tex = dir.path().join("tex");
        fs::create_dir(&tex).unwrap();
        assert_eq!(classify(Path::new("a/Avatar.BLEND")), Some(Role::Model));
        assert_eq!(classify(Path::new("a.glb")), Some(Role::Model));
        assert_eq!(classify(Path::new("a.spp")), Some(Role::Texture));
        assert_eq!(classify(Path::new("a.Png")), Some(Role::Texture));
        assert_eq!(classify(Path::new("a.txt")), None);
        assert_eq!(classify(Path::new("noext")), None);
        assert_eq!(classify(&unity), Some(Role::UnityProject));
        assert_eq!(classify(&tex), Some(Role::Texture));
    }

    #[test]
    fn add_replaces_model_and_dedups_textures() {
        let mut set = InputSet::default();
        assert!(!set.is_ready());
        set.add("a.fbx".into());
        set.add("b.blend".into());
        set.add("t.png".into());
        set.add("t.png".into());
        assert_eq!(set.add("x.doc".into()), None);
        assert!(set.is_ready());
        assert!(set.model.as_ref().unwrap().ends_with("b.blend"));
        assert_eq!(set.textures.len(), 1);
        let t = set.textures[0].clone();
        set.remove(&t);
        assert!(set.textures.is_empty());
    }

    #[test]
    fn records_round_trip_and_keep_hashes() {
        let mut set = InputSet::default();
        set.add("m.blend".into());
        set.add("t.spp".into());
        let mut previous = set.to_records(&Inputs::default());
        assert!(previous.inputs.iter().all(|r| r.hash.is_empty()));
        previous.inputs[0].hash = "blake3:aa".into();
        set.add("u.png".into());
        let records = set.to_records(&previous);
        assert_eq!(records.inputs.len(), 3);
        assert_eq!(records.inputs[0].hash, "blake3:aa");
        assert_eq!(InputSet::from_records(&records), set);
    }
}
