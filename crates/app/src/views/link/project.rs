//! The project's side of the comparison (task 124; doc/resonite_link/compare_sync.md, the project's side): the tree the chosen
//! variant's package would contain, built with core's `resonite::expected` from the Resonite GLB and the repacked
//! textures, nothing written into the output folder.
//!
//! The GLB and the textures come from a Blender export and a repack of their own, into the project cache's
//! `link` folder (the generation removes its own when it is done). That takes as long as the first half of a
//! generation, so it is done once and kept while the project stays the same (a fingerprint of the model path, the
//! derived data and the config without its PhysBones, which the export and the repack do not read); another
//! variant or a change in the PhysBones only builds the tree again (task 132: a Send after a Take or an edit on the
//! Bones page needs no new export).
//!
//! **Seam**: the export is behind [`ProjectSource`]; tests use [`GlbSource`], which reads a GLB directly.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use avipack_core::config::AvatarConfig;
use avipack_core::derive::{DeriveError, find_blender};
use avipack_core::derived::DerivedData;
use avipack_core::model::export;
use avipack_core::resonite::expected::{self, KeyedTree};
use avipack_core::resonite::{Sources, glb};
use avipack_core::textures::{assign, repack};
use avipack_core::tools::RunOptions;
use eframe::egui;

/// The project as it is when a comparison is asked for, copied so it can be built on its own thread.
#[derive(Clone)]
pub struct ProjectInput {
    pub model: PathBuf,
    pub derived: DerivedData,
    pub config: AvatarConfig,
    /// This project's cache folder.
    pub cache_dir: PathBuf,
    /// Blender from the settings; `None` = auto-detect.
    pub blender: Option<PathBuf>,
}

impl ProjectInput {
    /// What decides the project's side: the model, the derived data and the config.
    pub fn fingerprint(&self) -> u64 {
        Self::hash(&self.model, &self.derived, &self.config)
    }

    /// What decides the export and the repack: the same without the PhysBones (only the tree reads them).
    pub fn export_fingerprint(&self) -> u64 {
        let config = AvatarConfig {
            physbones: Default::default(),
            ..self.config.clone()
        };
        Self::hash(&self.model, &self.derived, &config)
    }

    fn hash(model: &Path, derived: &DerivedData, config: &AvatarConfig) -> u64 {
        let mut h = DefaultHasher::new();
        model.hash(&mut h);
        serde_json::to_string(derived)
            .unwrap_or_default()
            .hash(&mut h);
        serde_json::to_string(config)
            .unwrap_or_default()
            .hash(&mut h);
        h.finish()
    }
}

/// What the package writer reads besides the config: the Resonite GLB, the derived data with the texture
/// assignments applied, the repacked textures.
pub struct Prepared {
    /// [`ProjectInput::export_fingerprint`].
    pub fingerprint: u64,
    pub model: glb::Model,
    pub derived: DerivedData,
    pub repack: repack::Repack,
}

impl Prepared {
    /// The tree of `variant`'s package (`None`: the base avatar); `None` when that variant is not built for
    /// Resonite.
    pub fn tree(&self, config: &AvatarConfig, variant: Option<&str>) -> Option<KeyedTree> {
        expected::expected(
            &self.model,
            config,
            variant,
            Sources {
                derived: &self.derived,
                repack: &self.repack,
            },
        )
    }
}

/// Why the project's side could not be built.
#[derive(Debug, Clone, PartialEq)]
pub enum PrepareError {
    /// The project's inputs have not been read yet.
    NotRead,
    NoBlender,
    Failed(String),
}

/// Makes the GLB and the repacked textures of a project.
pub trait ProjectSource: Send + Sync {
    /// Runs on a thread of its own.
    fn prepare(
        &self,
        input: &ProjectInput,
        cancel: &Arc<AtomicBool>,
    ) -> Result<Prepared, PrepareError>;
}

/// Exports the Resonite GLB in headless Blender and repacks the textures, into `<cache>/link`.
pub struct BlenderSource;

/// The folder the link's export and repack go into.
fn link_dir(cache_dir: &Path) -> PathBuf {
    cache_dir.join("link")
}

impl ProjectSource for BlenderSource {
    fn prepare(
        &self,
        input: &ProjectInput,
        cancel: &Arc<AtomicBool>,
    ) -> Result<Prepared, PrepareError> {
        let failed = |e: &dyn std::fmt::Display| PrepareError::Failed(e.to_string());
        let model_data = input
            .derived
            .model
            .as_ref()
            .ok_or_else(|| PrepareError::Failed("no model was read".into()))?;
        let blender = find_blender(input.blender.as_deref()).map_err(|e| match e {
            DeriveError::NoBlender => PrepareError::NoBlender,
            e => failed(&e),
        })?;
        let dir = link_dir(&input.cache_dir);
        let _ = std::fs::remove_dir_all(&dir);
        let work = dir.join("blender");
        std::fs::create_dir_all(&work).map_err(|e| failed(&e))?;
        let exported = export::export(
            &blender,
            &export::Request {
                model: &input.model,
                derived: model_data,
                config: &input.config,
                out_dir: &dir.join("export"),
                targets: &[export::Target::Resonite],
                additional: &input.derived.additional_models,
            },
            &work,
            &RunOptions {
                cancel: Some(cancel.clone()),
                ..Default::default()
            },
        )
        .map_err(|e| failed(&e))?;
        let glb_path = &exported
            .file(export::Target::Resonite)
            .ok_or_else(|| PrepareError::Failed("Blender wrote no GLB".into()))?
            .path;
        let model = glb::Model::read(glb_path).map_err(|e| failed(&e))?;
        let mut derived = input.derived.clone();
        assign::apply(&mut derived, &input.config.textures);
        derived.decimation = exported.decimation.clone();
        let plan = repack::plan(&derived, &input.config);
        let repack = repack::run(&plan, &dir.join("repack"), Some(cancel), &mut |_| {})
            .map_err(|e| failed(&e))?;
        Ok(Prepared {
            fingerprint: input.export_fingerprint(),
            model,
            derived,
            repack,
        })
    }
}

/// Reads a GLB as it is instead of exporting the model (tests: no Blender).
#[cfg(test)]
pub struct GlbSource(pub PathBuf);

#[cfg(test)]
impl ProjectSource for GlbSource {
    fn prepare(&self, input: &ProjectInput, _: &Arc<AtomicBool>) -> Result<Prepared, PrepareError> {
        let model = glb::Model::read(&self.0).map_err(|e| PrepareError::Failed(e.to_string()))?;
        Ok(Prepared {
            fingerprint: input.export_fingerprint(),
            model,
            derived: input.derived.clone(),
            repack: repack::Repack::default(),
        })
    }
}

/// What a build of the project's side gives back.
pub struct Built {
    pub prepared: Arc<Prepared>,
    pub variant: Option<String>,
    /// `None`: the variant is not built for Resonite.
    pub tree: Option<KeyedTree>,
    /// [`ProjectInput::fingerprint`] of the project it was built from.
    pub fingerprint: u64,
}

/// A build running on its own thread.
pub struct Building {
    rx: Receiver<Result<Built, PrepareError>>,
    pub cancel: Arc<AtomicBool>,
    /// Whether it runs the export (or only builds the tree from what was prepared before).
    pub exporting: bool,
}

impl Building {
    /// Builds `variant`'s tree; exports first unless `prepared` is for the same project.
    pub fn start(
        ctx: &egui::Context,
        source: Arc<dyn ProjectSource>,
        input: ProjectInput,
        prepared: Option<Arc<Prepared>>,
        variant: Option<String>,
    ) -> Self {
        let fingerprint = input.fingerprint();
        let export = input.export_fingerprint();
        let prepared = prepared.filter(|p| p.fingerprint == export);
        let exporting = prepared.is_none();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let flag = cancel.clone();
        let spawned = std::thread::Builder::new()
            .name("resonite-link-project".into())
            .spawn(move || {
                let prepared = match prepared {
                    Some(p) => Ok(p),
                    None => source.prepare(&input, &flag).map(Arc::new),
                };
                let result = prepared.map(|prepared| Built {
                    tree: prepared.tree(&input.config, variant.as_deref()),
                    fingerprint,
                    prepared,
                    variant,
                });
                tx.send(result).ok();
                ctx.request_repaint();
            });
        if let Err(e) = spawned {
            let (tx, rx2) = mpsc::channel();
            tx.send(Err(PrepareError::Failed(e.to_string()))).ok();
            return Self {
                rx: rx2,
                cancel,
                exporting,
            };
        }
        Self {
            rx,
            cancel,
            exporting,
        }
    }

    /// The result once it is in.
    pub fn poll(&self) -> Option<Result<Built, PrepareError>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(PrepareError::Failed(
                "the project's side could not be built".into(),
            ))),
        }
    }
}
