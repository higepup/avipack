//! The user's inputs for one project (doc/ui/inputs.md, user input section): one model file (required), any number of
//! additional models (task 043), texture inputs (`.spp`, image files, folders) and an optional Unity project folder.
//!
//! The selection is stored in the project's `inputs.json` ([`Inputs`]). A record with an empty hash has not
//! been derived yet; the derive step fills in the hashes. The role of each path is not stored: it follows from
//! the path itself ([`classify`]), except for an additional model, whose record carries its settings
//! (`additionalModel`).

use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use avipack_core::derived::{AttachMode, ModelCollection};
use avipack_core::model::collections;
use avipack_core::storage::{
    AdditionalModelInput, CollectionPicks, InputKind, InputRecord, Inputs,
};

/// Model formats Blender reads (doc/specification.md).
pub const MODEL_EXTENSIONS: &[&str] = &["blend", "fbx", "gltf", "glb"];
/// Texture formats: Painter projects and images.
pub const TEXTURE_EXTENSIONS: &[&str] = &[
    "spp", "png", "jpg", "jpeg", "tga", "tif", "tiff", "exr", "psd",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Model,
    /// Another model file merged into the main one (task 043); only ever picked, never guessed from a path.
    AdditionalModel,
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

/// An additional model and the user's settings for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AdditionalInput {
    pub path: PathBuf,
    pub settings: AdditionalModelInput,
}

/// What [`InputSet::replace_additional`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replaced {
    /// The entry has the new file now.
    Done,
    /// Nothing changed: the same file was picked again (or there is no such entry).
    Same,
    /// Refused: the file already is the main model or another additional model.
    Taken,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputSet {
    pub model: Option<PathBuf>,
    /// Additional models in the user's order (task 043).
    pub additional: Vec<AdditionalInput>,
    pub textures: Vec<PathBuf>,
    pub unity_project: Option<PathBuf>,
    /// Per model file (main or additional): its collections the user picked or left out (task 071), overrides of
    /// the default only.
    pub collections: BTreeMap<PathBuf, CollectionPicks>,
}

impl InputSet {
    /// Adds a path in the role it was picked for. A model or Unity project replaces the previous one; a
    /// texture input already in the list is not added twice. A model that was an additional model before becomes
    /// the main one (and the other way round); an additional model is never the main model too.
    pub fn set(&mut self, role: Role, path: PathBuf) {
        let path = std::path::absolute(&path).unwrap_or(path);
        match role {
            Role::Model => {
                self.additional.retain(|a| a.path != path);
                self.model = Some(path);
            }
            Role::AdditionalModel => {
                if self.model.as_ref() == Some(&path)
                    || self.additional.iter().any(|a| a.path == path)
                {
                    return;
                }
                self.additional.push(AdditionalInput {
                    path,
                    settings: AdditionalModelInput::default(),
                });
            }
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
        self.additional.retain(|a| a.path != path);
        self.collections.remove(path);
    }

    /// The collection picks of the model file `path` (empty: the default).
    pub fn picks(&self, path: &Path) -> &CollectionPicks {
        static NONE: CollectionPicks = CollectionPicks::new();
        self.collections.get(path).unwrap_or(&NONE)
    }

    /// Picks or leaves out a collection of the model file `path` (task 071). Returns whether anything changed.
    pub fn set_collection(&mut self, path: &Path, c: &ModelCollection, picked: bool) -> bool {
        let picks = self.collections.entry(path.to_owned()).or_default();
        let changed = collections::set_pick(picks, c, picked);
        if picks.is_empty() {
            self.collections.remove(path);
        }
        changed
    }

    /// Takes the collection picks from records a derive wrote (it drops picks of collections that are gone).
    pub fn take_collections(&mut self, records: &Inputs) {
        self.collections = records
            .inputs
            .iter()
            .filter(|r| !r.collections.is_empty())
            .map(|r| (r.path.clone(), r.collections.clone()))
            .collect();
    }

    /// Replaces the file of the additional model at `old` with `new` (task 045), keeping its settings (mode, bone)
    /// and its place in the list. Its record then has no hash, so the new file is read on the next derive. A file
    /// that already is the main model or another additional model is refused.
    pub fn replace_additional(&mut self, old: &Path, new: PathBuf) -> Replaced {
        let new = std::path::absolute(&new).unwrap_or(new);
        if new == old {
            return Replaced::Same;
        }
        if self.model.as_ref() == Some(&new) || self.additional.iter().any(|a| a.path == new) {
            return Replaced::Taken;
        }
        match self.additional.iter_mut().find(|a| a.path == old) {
            Some(a) => {
                a.path = new;
                // another file has other collections
                self.collections.remove(old);
                Replaced::Done
            }
            None => Replaced::Same,
        }
    }

    /// The settings of the additional model at `path`, if it is one.
    pub fn additional_mut(&mut self, path: &Path) -> Option<&mut AdditionalModelInput> {
        self.additional
            .iter_mut()
            .find(|a| a.path == path)
            .map(|a| &mut a.settings)
    }

    /// Changes an additional model's mode; a bone chosen for parenting is kept for when it is parented again.
    pub fn set_additional_mode(&mut self, path: &Path, mode: AttachMode) -> bool {
        match self.additional_mut(path) {
            Some(s) if s.mode != mode => {
                s.mode = mode;
                true
            }
            _ => false,
        }
    }

    /// Changes the bone a parented additional model is attached to (`None`: automatic).
    pub fn set_additional_bone(&mut self, path: &Path, bone: Option<String>) -> bool {
        match self.additional_mut(path) {
            Some(s) if s.bone != bone => {
                s.bone = bone;
                true
            }
            _ => false,
        }
    }

    /// Moves an additional model (task 050): metres, Blender's axes.
    pub fn set_additional_offset(&mut self, path: &Path, offset: [f32; 3]) -> bool {
        match self.additional_mut(path) {
            Some(s) if s.offset != offset => {
                s.offset = offset;
                true
            }
            _ => false,
        }
    }

    /// Every path, model first, then the additional models.
    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.model
            .iter()
            .chain(self.additional.iter().map(|a| &a.path))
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
            if let Some(settings) = &r.additional_model {
                set.additional.push(AdditionalInput {
                    path: r.path.clone(),
                    settings: settings.clone(),
                });
                continue;
            }
            let role = classify(&r.path).or(match r.kind {
                InputKind::Directory => Some(Role::Texture),
                InputKind::File => None,
            });
            if let Some(role) = role {
                set.set(role, r.path.clone());
            }
        }
        set.take_collections(inputs);
        set
    }

    /// The selection as `inputs.json`, keeping the hashes `previous` has for the same paths (empty = not
    /// derived yet).
    pub fn to_records(&self, previous: &Inputs) -> Inputs {
        Inputs {
            inputs: self
                .paths()
                .map(|p| {
                    let mut r = previous.get(p).cloned().unwrap_or_else(|| InputRecord {
                        path: p.clone(),
                        kind: if p.is_dir() {
                            InputKind::Directory
                        } else {
                            InputKind::File
                        },
                        hash: String::new(),
                        additional_model: None,
                        collections: Default::default(),
                    });
                    r.additional_model = self
                        .additional
                        .iter()
                        .find(|a| a.path == *p)
                        .map(|a| a.settings.clone());
                    r.collections = self.picks(p).clone();
                    r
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

    #[test]
    fn additional_models_round_trip_with_their_settings() {
        let mut set = InputSet::default();
        set.add("main.blend".into());
        set.set(Role::AdditionalModel, "hair.fbx".into());
        set.set(Role::AdditionalModel, "hair.fbx".into());
        set.set(Role::AdditionalModel, "main.blend".into());
        set.set(Role::AdditionalModel, "outfit.glb".into());
        set.add("t.png".into());
        assert_eq!(
            set.additional.len(),
            2,
            "no duplicates, never the main model"
        );
        let hair = set.additional[0].path.clone();
        assert!(set.set_additional_mode(&hair, AttachMode::Parented));
        assert!(!set.set_additional_mode(&hair, AttachMode::Parented));
        assert!(set.set_additional_bone(&hair, Some("Head".into())));
        let outfit = set.additional[1].path.clone();
        assert!(set.set_additional_offset(&outfit, [0.0, 0.0, 0.25]));
        assert!(!set.set_additional_offset(&outfit, [0.0, 0.0, 0.25]));
        let records = set.to_records(&Inputs::default());
        let names: Vec<_> = records
            .inputs
            .iter()
            .map(|r| r.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["main.blend", "hair.fbx", "outfit.glb", "t.png"]);
        let json = serde_json::to_string(&records).unwrap();
        assert!(
            json.contains(r#""additionalModel":{"mode":"parented","bone":"Head"}"#),
            "{json}"
        );
        // an offset is written only when there is one
        assert!(
            json.contains(r#""additionalModel":{"mode":"armatureLinked","offset":[0.0,0.0,0.25]}"#),
            "{json}"
        );
        let back: Inputs = serde_json::from_str(&json).unwrap();
        assert_eq!(InputSet::from_records(&back), set);
        // an inputs.json from before has no additional models
        let old = r#"{"inputs":[{"path":"/m/a.fbx","kind":"file","hash":""}]}"#;
        let old: Inputs = serde_json::from_str(old).unwrap();
        assert!(InputSet::from_records(&old).additional.is_empty());
        // picking it as the main model takes it out of the additional ones
        set.set(Role::Model, hair.clone());
        assert_eq!(set.model.as_ref(), Some(&hair));
        assert_eq!(set.additional.len(), 1);
        set.remove(&set.additional[0].path.clone());
        assert!(set.additional.is_empty());
    }

    #[test]
    fn changing_an_additional_model_keeps_its_settings_and_place() {
        let mut set = InputSet::default();
        set.add("main.blend".into());
        set.set(Role::AdditionalModel, "hair.fbx".into());
        set.set(Role::AdditionalModel, "outfit.glb".into());
        set.add("t.png".into());
        let hair = set.additional[0].path.clone();
        let outfit = set.additional[1].path.clone();
        set.set_additional_mode(&hair, AttachMode::Parented);
        set.set_additional_bone(&hair, Some("Head".into()));
        let mut previous = set.to_records(&Inputs::default());
        for r in &mut previous.inputs {
            r.hash = "blake3:aa".into();
        }

        // the new file takes the old one's place, mode and bone; it is absolute like every input
        assert_eq!(
            set.replace_additional(&hair, "hair2.fbx".into()),
            Replaced::Done
        );
        let hair2 = set.additional[0].path.clone();
        assert!(hair2.is_absolute() && hair2.ends_with("hair2.fbx"));
        assert_eq!(set.additional[0].settings.mode, AttachMode::Parented);
        assert_eq!(set.additional[0].settings.bone.as_deref(), Some("Head"));
        assert_eq!(set.additional[1].path, outfit);

        // inputs.json: same order, the old record gone, the new one unread with the settings, the others kept
        let records = set.to_records(&previous);
        let names: Vec<_> = records
            .inputs
            .iter()
            .map(|r| r.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["main.blend", "hair2.fbx", "outfit.glb", "t.png"]);
        assert!(records.get(&hair).is_none());
        let rec = records.get(&hair2).unwrap();
        assert!(rec.hash.is_empty(), "the new file is read again");
        assert_eq!(
            rec.additional_model.as_ref().unwrap().bone.as_deref(),
            Some("Head")
        );
        assert_eq!(records.get(&outfit).unwrap().hash, "blake3:aa");
        assert_eq!(InputSet::from_records(&records), set);

        // the same file again changes nothing; the main model or another additional model is refused
        let before = set.clone();
        assert_eq!(
            set.replace_additional(&hair2, hair2.clone()),
            Replaced::Same
        );
        assert_eq!(
            set.replace_additional(&hair2, "main.blend".into()),
            Replaced::Taken
        );
        assert_eq!(
            set.replace_additional(&hair2, outfit.clone()),
            Replaced::Taken
        );
        assert_eq!(
            set.replace_additional(&hair, "x.fbx".into()),
            Replaced::Same
        );
        assert_eq!(set, before);
    }
}
