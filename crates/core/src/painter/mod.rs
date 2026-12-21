//! Reading a Substance 3D Painter project: its texture sets, channels and textures (doc/app_control.md, Painter
//! row; doc/generation/textures.md, image gathering).
//!
//! [`export`] works in a [`PainterSession`] (the app's own Painter): it opens a copy of the `.spp`, lists the
//! texture sets with [`INSPECT_SCRIPT`], exports them with the app's own presets ([`preset::plan`]) through
//! [`EXPORT_SCRIPT`] into a folder in the cache, and checks every file itself, since Painter reports success for
//! source maps it can't resolve. The result is one [`TextureSet`] per Painter texture set. Which material gets
//! which map is decided later (task 012).
//!
//! Every warning carries the `.spp`'s file name (`file`) and full path (`spp`), so a later derive that keeps an
//! unchanged project's export can keep its warnings too ([`warnings_of`]).

pub mod preset;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::derived::{
    ImageFormat, PainterChannel, Severity, Subject, TextureMap, TextureSet, TextureSetSource,
    Warning,
};
use crate::tools::painter_session::PainterSession;
use crate::tools::{RunOptions, Script, ToolError};
use preset::{PlannedMap, ProjectInfo, SetInfo};

/// Lists texture sets, channels and the project's export preset (read-only).
pub const INSPECT_SCRIPT: Script<'static> = Script {
    name: "inspect_project.py",
    code: include_str!("../../../../scripts/painter/inspect_project.py"),
};

/// Runs an export configuration the app built.
pub const EXPORT_SCRIPT: Script<'static> = Script {
    name: "export_textures.py",
    code: include_str!("../../../../scripts/painter/export_textures.py"),
};

/// Fluent keys of the warnings this module writes (`locales/en/painter.ftl`). All take `file` (the `.spp`'s
/// name).
pub mod codes {
    /// A file the export should have written is not there. Args: `set`, `map`.
    pub const MAP_MISSING: &str = "warn-painter-map-missing";
    /// A standard map is a single colour, so it is not used. Args: `set`, `map`.
    pub const MAP_EMPTY: &str = "warn-painter-map-empty";
    /// A raw channel exported as a single colour. Args: `set`, `channel`, `label`.
    pub const CHANNEL_EMPTY: &str = "warn-painter-channel-empty";
    /// Painter's export did not report success. Args: `status`, `message`.
    pub const EXPORT_STATUS: &str = "warn-painter-export-status";
    /// A texture set with UDIM tiles is not exported. Args: `set`.
    pub const UV_TILES: &str = "warn-painter-uv-tiles";
    /// A layered material: only the default stack is read. Args: `set`.
    pub const LAYERED: &str = "warn-painter-layered";
    /// The project's export preset is not installed, so its rules are unknown. Args: `preset`.
    pub const PRESET_MISSING: &str = "warn-painter-preset-missing";
    /// The project has no texture sets.
    pub const NO_TEXTURE_SETS: &str = "warn-painter-no-texture-sets";
    /// No supported Painter is installed (derive step).
    pub const NOT_FOUND: &str = "warn-painter-not-found";
    /// The Painter found is too old (derive step). Args: `version`.
    pub const UNSUPPORTED: &str = "warn-painter-unsupported";
    /// The user chose not to open Painter for this run (derive step).
    pub const SKIPPED: &str = "warn-painter-skipped";
    /// The setting "never launch Painter" is on (derive step).
    pub const DISABLED: &str = "warn-painter-disabled";

    /// Every key, for the translation test.
    pub const ALL: &[&str] = &[
        MAP_MISSING,
        MAP_EMPTY,
        CHANNEL_EMPTY,
        EXPORT_STATUS,
        UV_TILES,
        LAYERED,
        PRESET_MISSING,
        NO_TEXTURE_SETS,
        NOT_FOUND,
        UNSUPPORTED,
        SKIPPED,
        DISABLED,
    ];
}

/// What [`export`] read from one `.spp`.
#[derive(Debug, Clone, PartialEq)]
pub struct SppExport {
    pub texture_sets: Vec<TextureSet>,
    pub warnings: Vec<Warning>,
}

/// What `export_textures.py` reports.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub status: String,
    #[serde(default)]
    pub message: String,
    /// Written files per texture set (`<set>` or `<set>/<stack>`).
    #[serde(default)]
    pub files: std::collections::BTreeMap<String, Vec<String>>,
}

/// Opens a copy of `spp` in the session, exports every texture set into `out_dir` (emptied first) and reads the
/// files back. The original `.spp` is only copied; the copy is never saved.
pub fn export(
    session: &mut PainterSession,
    spp: &Path,
    out_dir: &Path,
    options: &RunOptions,
) -> Result<SppExport, ToolError> {
    let opened = session.open_copy(spp, options)?;
    let mut warnings: Vec<Warning> = opened.warnings.into_iter().map(|w| tag(w, spp)).collect();
    let info: ProjectInfo = session.run(&INSPECT_SCRIPT, &(), options)?.result;

    match std::fs::remove_dir_all(out_dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(ToolError::io(format!("clearing {}", out_dir.display()), e));
        }
        _ => {}
    }
    std::fs::create_dir_all(out_dir)
        .map_err(|e| ToolError::io(format!("creating {}", out_dir.display()), e))?;

    let plans: Vec<(&SetInfo, Vec<PlannedMap>)> = info
        .texture_sets
        .iter()
        .filter(|set| {
            if set.uv_tiles {
                warnings.push(warning(
                    Severity::Warning,
                    codes::UV_TILES,
                    spp,
                    Some(&set.name),
                    &[("set", &set.name)],
                ));
            }
            !set.uv_tiles
        })
        .map(|set| (set, preset::plan(set)))
        .collect();
    let report = if plans.is_empty() {
        None
    } else {
        #[derive(Serialize)]
        struct Args {
            config: serde_json::Value,
        }
        let refs: Vec<(&SetInfo, &[PlannedMap])> =
            plans.iter().map(|(s, m)| (*s, m.as_slice())).collect();
        let config = preset::export_config(&refs, out_dir);
        Some(
            session
                .run::<_, ExportReport>(&EXPORT_SCRIPT, &Args { config }, options)?
                .result,
        )
    };
    let mut result = read_export(spp, &info, &plans, report.as_ref(), out_dir);
    warnings.append(&mut result.warnings);
    result.warnings = warnings;
    Ok(result)
}

/// Builds the texture sets from an export in `out_dir`: checks every planned file, records channels, labels and
/// the project preset's rules. Separate from [`export`] so it can be tested without Painter.
pub fn read_export(
    spp: &Path,
    info: &ProjectInfo,
    plans: &[(&SetInfo, Vec<PlannedMap>)],
    report: Option<&ExportReport>,
    out_dir: &Path,
) -> SppExport {
    let mut warnings = Vec::new();
    if info.texture_sets.is_empty() {
        warnings.push(warning(
            Severity::Warning,
            codes::NO_TEXTURE_SETS,
            spp,
            None,
            &[],
        ));
    }
    let preset_info = &info.export_preset;
    if let Some(id) = &preset_info.id
        && !preset_info.installed
    {
        warnings.push(warning(
            Severity::Info,
            codes::PRESET_MISSING,
            spp,
            None,
            &[("preset", id)],
        ));
    }
    if let Some(report) = report
        && !report.status.eq_ignore_ascii_case("success")
    {
        warnings.push(warning(
            Severity::Warning,
            codes::EXPORT_STATUS,
            spp,
            None,
            &[("status", &report.status), ("message", &report.message)],
        ));
    }

    let mut sets = Vec::new();
    for (set, maps) in plans {
        if set.layered {
            warnings.push(warning(
                Severity::Warning,
                codes::LAYERED,
                spp,
                Some(&set.name),
                &[("set", &set.name)],
            ));
        }
        let channels = set
            .channels
            .iter()
            .map(|c| PainterChannel {
                name: c.map_name(),
                label: c.label.clone(),
                format: c.format.clone(),
                preset_maps: preset::preset_uses(preset_info, &c.map_name()),
            })
            .collect();
        let reported = report.and_then(|r| r.files.get(&set.name));
        let mut texture_maps = Vec::new();
        for planned in maps {
            let Some(path) = find_file(out_dir, &set.name, &planned.file, reported) else {
                if planned.optional {
                    continue;
                }
                warnings.push(warning(
                    Severity::Warning,
                    codes::MAP_MISSING,
                    spp,
                    Some(&set.name),
                    &[("set", &set.name), ("map", &planned.file)],
                ));
                continue;
            };
            let Some(mut image) = crate::textures::ingest::read_image(&path, ImageFormat::Png)
            else {
                warnings.push(warning(
                    Severity::Warning,
                    codes::MAP_MISSING,
                    spp,
                    Some(&set.name),
                    &[("set", &set.name), ("map", &planned.file)],
                ));
                continue;
            };
            image.color_space = planned.color_space;
            if !image.has_content {
                if planned.raw {
                    let label = set
                        .channels
                        .iter()
                        .find(|c| c.map_name() == planned.channel)
                        .map(|c| c.label.as_str())
                        .unwrap_or_default();
                    warnings.push(warning(
                        Severity::Warning,
                        codes::CHANNEL_EMPTY,
                        spp,
                        Some(&set.name),
                        &[
                            ("set", &set.name),
                            ("channel", &planned.channel),
                            ("label", label),
                        ],
                    ));
                } else {
                    warnings.push(warning(
                        Severity::Info,
                        codes::MAP_EMPTY,
                        spp,
                        Some(&set.name),
                        &[("set", &set.name), ("map", &planned.file)],
                    ));
                }
            }
            texture_maps.push(TextureMap {
                role: planned.role,
                channel: planned.channel.clone(),
                image,
            });
        }
        sets.push(TextureSet {
            name: set.name.clone(),
            source: TextureSetSource::Painter {
                spp: spp.to_string_lossy().into_owned(),
                export_preset: preset_info.id.clone(),
                export_preset_installed: preset_info.installed,
            },
            resolution: set.width.max(set.height),
            channels,
            maps: texture_maps,
        });
    }
    SppExport {
        texture_sets: sets,
        warnings,
    }
}

/// The file Painter wrote for `file` of texture set `set`: `<out>/<set>/<file>.png`, else a reported file with
/// that name (Painter may change characters in the set's folder name).
fn find_file(out: &Path, set: &str, file: &str, reported: Option<&Vec<String>>) -> Option<PathBuf> {
    let expected = out.join(set).join(format!("{file}.png"));
    if expected.is_file() {
        return Some(expected);
    }
    let want = format!("{file}.png").to_lowercase();
    reported?.iter().map(PathBuf::from).find(|p| {
        p.file_name()
            .is_some_and(|n| n.to_string_lossy().to_lowercase() == want)
            && p.is_file()
    })
}

/// The previous derive's warnings about `spp` (those that carry its path), without the "original is open" one,
/// which is checked again.
pub fn warnings_of<'a>(warnings: &'a [Warning], spp: &Path) -> impl Iterator<Item = &'a Warning> {
    let spp = spp.to_string_lossy().into_owned();
    warnings.iter().filter(move |w| {
        w.args.get("spp") == Some(&spp)
            && w.code != crate::tools::painter_session::codes::ORIGINAL_OPEN
    })
}

/// Adds the `.spp`'s `file` and `spp` arguments to a warning.
pub fn tag(mut w: Warning, spp: &Path) -> Warning {
    w.args.insert("file".into(), file_name(spp));
    w.args
        .insert("spp".into(), spp.to_string_lossy().into_owned());
    w
}

/// A warning about `spp` (or one of its texture sets).
pub fn warning(
    severity: Severity,
    code: &str,
    spp: &Path,
    set: Option<&str>,
    args: &[(&str, &str)],
) -> Warning {
    let subject = match set {
        Some(name) => Subject::TextureSet { name: name.into() },
        None => Subject::Texture {
            path: spp.to_string_lossy().into_owned(),
        },
    };
    tag(
        Warning {
            severity,
            code: code.into(),
            args: args
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            subject: Some(subject),
        },
        spp,
    )
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests;
