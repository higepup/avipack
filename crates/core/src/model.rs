//! Reading a model input (`.blend`, FBX, glTF, GLB) through headless Blender (doc/generation.md, doc/app_control.md).
//!
//! [`derive`] runs `scripts/blender/derive.py`: a `.blend` is opened by the runner (with `-Y`, so scripts stored in
//! it never run), the other kinds are imported by the script on an empty scene. Nothing is ever saved. The result is
//! the `model` part of `derived.json` and the warnings about it, whose codes all start with [`WARNING_PREFIX`].
//!
//! [`open_in_blender`] tells whether a `.blend` looks open in a running Blender, so the UI can warn that unsaved
//! changes there are not read.

pub mod additional;
pub mod collections;
pub mod decimate;
pub mod export;
pub mod uv_discard;
pub mod wireframe;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::derived::{ModelData, ModelKind, Severity, Warning};
use crate::tools::blender::Blender;
use crate::tools::{RunOptions, Script, ToolError};

/// The derive script (GPL-2.0-or-later, see `scripts/blender/README.md`).
pub const DERIVE_SCRIPT: Script<'static> = Script {
    name: "derive.py",
    code: include_str!("../../../scripts/blender/derive.py"),
};

/// Helpers shared by the Blender scripts (`import avipack_scene`).
pub const SCENE_MODULE: Script<'static> = Script {
    name: "avipack_scene.py",
    code: include_str!("../../../scripts/blender/avipack_scene.py"),
};

/// Every warning about the model has a code starting with this, so a derive that reuses an unchanged model's data
/// can tell its warnings from those of the other inputs.
pub const WARNING_PREFIX: &str = "warn-blender-";

/// Warning: the `.blend` is open in a running Blender (unsaved changes there are not read).
pub const WARN_FILE_OPEN: &str = "warn-blender-file-open";
/// Warning: the model has no armature.
pub const WARN_NO_ARMATURE: &str = "warn-blender-no-armature";

/// Every warning code the derive script and this module produce (their keys are in `locales/en/model.ftl`).
pub const WARNING_CODES: &[&str] = &[
    WARN_FILE_OPEN,
    "warn-blender-several-scenes",
    "warn-blender-several-armatures",
    WARN_NO_ARMATURE,
    "warn-blender-no-meshes",
    "warn-blender-mesh-no-material",
    "warn-blender-fbx-material-settings",
    "warn-blender-gltf-uv-names",
    "warn-blender-armature-not-read",
];

/// The kind of model input, from the file extension (case-insensitive).
pub fn kind_of(path: &Path) -> Option<ModelKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "blend" => ModelKind::Blend,
        "fbx" => ModelKind::Fbx,
        "gltf" => ModelKind::Gltf,
        "glb" => ModelKind::Glb,
        _ => return None,
    })
}

fn kind_name(kind: ModelKind) -> &'static str {
    match kind {
        ModelKind::Blend => "blend",
        ModelKind::Fbx => "fbx",
        ModelKind::Gltf => "gltf",
        ModelKind::Glb => "glb",
    }
}

/// What [`derive`] read.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ModelDerive {
    pub model: ModelData,
    #[serde(default)]
    pub warnings: Vec<Warning>,
    /// The scene that was read (a `.blend`'s active scene; the importer's scene for the other kinds).
    #[serde(default)]
    pub scene: Option<String>,
}

/// Why a model could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("{} is not a model file (.blend, .fbx, .gltf, .glb)", .0.display())]
    UnknownKind(PathBuf),
    #[error(transparent)]
    Tool(#[from] ToolError),
}

/// Reads `path` in headless Blender. `work_dir` must be a fresh folder for this run (cache).
pub fn derive(
    blender: &Blender,
    path: &Path,
    work_dir: &Path,
    options: &RunOptions,
) -> Result<ModelDerive, ModelError> {
    derive_with_preview(blender, path, work_dir, options, None, &Default::default())
}

/// [`derive`], also writing the material preview's wireframes to `preview` ([`wireframe`], task 049) and reading a
/// `.blend`'s collections as `collections` picks them ([`collections`], task 071).
pub fn derive_with_preview(
    blender: &Blender,
    path: &Path,
    work_dir: &Path,
    options: &RunOptions,
    preview: Option<&Path>,
    collections: &crate::storage::CollectionPicks,
) -> Result<ModelDerive, ModelError> {
    let kind = kind_of(path).ok_or_else(|| ModelError::UnknownKind(path.to_owned()))?;
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let preview = preview.map(|p| std::path::absolute(p).unwrap_or_else(|_| p.to_owned()));
    let args = serde_json::json!({
        "model": path,
        "kind": kind_name(kind),
        "preview": preview,
        "collections": collections,
    });
    let blend = (kind == ModelKind::Blend).then_some(path.as_path());
    let out = blender.run_with_modules::<_, ModelDerive>(
        &DERIVE_SCRIPT,
        &[SCENE_MODULE, wireframe::MODULE],
        blend,
        &args,
        work_dir,
        options,
    )?;
    let mut result = out.result;
    if kind == ModelKind::Blend && open_in_blender(&path) {
        result.warnings.insert(0, file_open_warning(&path));
    }
    Ok(result)
}

/// The warning for a `.blend` that is open in Blender.
pub fn file_open_warning(path: &Path) -> Warning {
    let file = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    Warning {
        severity: Severity::Warning,
        code: WARN_FILE_OPEN.to_owned(),
        args: [("file".to_owned(), file)].into(),
        subject: None,
    }
}

/// Whether `blend` looks open in a running Blender: a Blender process got it on its command line, or a running
/// Blender wrote its autosave (`<name>_<pid>_autosave.blend` in the temp folder). A file opened through Blender's
/// menu is only found once its first autosave is written (after two minutes by default).
pub fn open_in_blender(blend: &Path) -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    let target = normalise(blend);
    let Ok(mut system) = System::new() else {
        return false;
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    let own = std::process::id();
    let blenders: Vec<(u32, bool)> = system
        .processes()
        .iter()
        .filter(|(pid, p)| pid.as_u32() != own && is_blender(p.name()))
        .map(|(pid, p)| {
            let has_file = p.cmd().iter().skip(1).any(|arg| {
                Path::new(arg).extension().is_some() && normalise(Path::new(arg)) == target
            });
            (pid.as_u32(), has_file)
        })
        .collect();
    if blenders.iter().any(|(_, has_file)| *has_file) {
        return true;
    }
    let Some(stem) = blend.file_stem().and_then(OsStr::to_str) else {
        return false;
    };
    let temp = std::env::temp_dir();
    blenders
        .iter()
        .any(|(pid, _)| temp.join(format!("{stem}_{pid}_autosave.blend")).is_file())
}

fn is_blender(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    name == "blender"
}

/// An absolute path for comparing (canonical where it exists; case-insensitive on Windows and macOS).
fn normalise(path: &Path) -> String {
    let path = std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_owned());
    let s = path.to_string_lossy().into_owned();
    if cfg!(any(windows, target_os = "macos")) {
        s.to_lowercase()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_from_extensions() {
        assert_eq!(kind_of(Path::new("a/B.BLEND")), Some(ModelKind::Blend));
        assert_eq!(kind_of(Path::new("x.fbx")), Some(ModelKind::Fbx));
        assert_eq!(kind_of(Path::new("x.gltf")), Some(ModelKind::Gltf));
        assert_eq!(kind_of(Path::new("x.Glb")), Some(ModelKind::Glb));
        assert_eq!(kind_of(Path::new("x.obj")), None);
        assert_eq!(kind_of(Path::new("blend")), None);
    }

    #[test]
    fn blender_process_names() {
        assert!(is_blender(OsStr::new("blender.exe")));
        assert!(is_blender(OsStr::new("Blender")));
        assert!(!is_blender(OsStr::new("blender-launcher.exe")));
        assert!(!is_blender(OsStr::new("python")));
    }

    #[test]
    fn a_file_nobody_has_open() {
        let dir = tempfile::tempdir().unwrap();
        let blend = dir.path().join("nobody.blend");
        std::fs::write(&blend, b"BLENDER").unwrap();
        assert!(!open_in_blender(&blend));
    }

    #[test]
    fn every_warning_code_is_prefixed() {
        for code in WARNING_CODES {
            assert!(code.starts_with(WARNING_PREFIX), "{code}");
        }
        let script = DERIVE_SCRIPT.code;
        for code in WARNING_CODES.iter().filter(|c| **c != WARN_FILE_OPEN) {
            assert!(
                script.contains(&format!("\"{code}\"")),
                "{code} not in derive.py"
            );
        }
        // and the script uses no code missing from the list
        for part in script.split('"').filter(|p| p.starts_with(WARNING_PREFIX)) {
            assert!(
                WARNING_CODES.contains(&part),
                "{part} missing from WARNING_CODES"
            );
        }
    }
}
