//! The project's side of the comparison (task 124; doc/resonite_link/compare_sync.md, the project's side): the tree the chosen
//! variant's package would contain, built with core's `resonite::expected`, nothing written into the output folder.
//!
//! Since task 134 it is built from the read data alone (`resonite::stand_in`: a stand-in for the export's GLB from
//! `derived.json`, the repack plan instead of repacked textures), so no Blender export and no repack: Compare
//! starts at once. A project read before task 134 lacks what the stand-in needs and says "Read files again". It is
//! built again whenever the derived data or the config changed (a fingerprint of both), on a thread of its own.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use avipack_core::config::AvatarConfig;
use avipack_core::derived::DerivedData;
use avipack_core::resonite::expected::KeyedTree;
use avipack_core::resonite::glb;
use avipack_core::resonite::stand_in::{Project, StandInError};
use eframe::egui;

/// The project as it is when a comparison is asked for, copied so it can be built on its own thread.
#[derive(Clone)]
pub struct ProjectInput {
    pub derived: DerivedData,
    pub config: AvatarConfig,
}

impl ProjectInput {
    /// What decides the project's side: the derived data and the config.
    pub fn fingerprint(&self) -> u64 {
        let mut h = DefaultHasher::new();
        serde_json::to_string(&self.derived)
            .unwrap_or_default()
            .hash(&mut h);
        serde_json::to_string(&self.config)
            .unwrap_or_default()
            .hash(&mut h);
        h.finish()
    }
}

/// Why the project's side could not be built.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectError {
    /// The project's inputs have not been read yet.
    NotRead,
    /// They were read by an older version, without what the comparison needs: read the files again.
    Stale,
    Failed(String),
}

impl From<StandInError> for ProjectError {
    fn from(e: StandInError) -> Self {
        match e {
            StandInError::NotRead => ProjectError::NotRead,
            StandInError::Stale => ProjectError::Stale,
        }
    }
}

/// The comparison's own export and repack folder of older versions (task 124): deleted, nothing uses it now.
pub fn remove_old_link_folder(cache_dir: &Path) {
    let dir = cache_dir.join("link");
    if dir.is_dir() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// What a build of the project's side gives back.
pub struct Built {
    pub variant: Option<String>,
    /// `None`: the variant is not built for Resonite.
    pub tree: Option<KeyedTree>,
    /// [`ProjectInput::fingerprint`] of the project it was built from.
    pub fingerprint: u64,
}

/// A build running on its own thread.
pub struct Building {
    rx: Receiver<Result<Built, ProjectError>>,
}

impl Building {
    /// Builds `variant`'s tree from the read data; with `model` instead of the stand-in GLB (UI tests: a GLB as it
    /// is).
    pub fn start(
        ctx: &egui::Context,
        input: ProjectInput,
        variant: Option<String>,
        model: Option<Arc<glb::Model>>,
    ) -> Self {
        let fingerprint = input.fingerprint();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("resonite-link-project".into())
            .spawn(move || {
                let project = match model {
                    Some(m) => Project::with_model(&input.derived, &input.config, (*m).clone()),
                    None => Project::new(&input.derived, &input.config),
                };
                let result = project.map_err(ProjectError::from).map(|project| Built {
                    tree: project.expected(&input.config, variant.as_deref()),
                    fingerprint,
                    variant,
                });
                tx.send(result).ok();
                ctx.request_repaint();
            });
        if let Err(e) = spawned {
            let (tx, rx) = mpsc::channel();
            tx.send(Err(ProjectError::Failed(e.to_string()))).ok();
            return Self { rx };
        }
        Self { rx }
    }

    /// The result once it is in.
    pub fn poll(&self) -> Option<Result<Built, ProjectError>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(ProjectError::Failed(
                "the project's side could not be built".into(),
            ))),
        }
    }
}
