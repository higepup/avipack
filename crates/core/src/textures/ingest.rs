//! Loose texture files and folders -> texture sets, texture files and warnings.
//!
//! - inputs are files or folders (read recursively); nothing is ever written next to them
//! - formats: PNG, JPG, TGA, TIFF, EXR and PSD (flattened composite only)
//! - role from the file-name suffix ([`super::parse_name`]); files with a known role are grouped into a texture
//!   set by the rest of the name (the folder name when the file name is only a suffix, `Body/Normal.png`),
//!   case-insensitively. Files with no known role go to `texture_files` with a warning, so the UI can list them
//! - colour space: EXR is always linear; otherwise base colour, emission and unknown maps are sRGB, the rest
//!   linear (data maps)
//! - warnings: unknown role, a second map of the same role in a set, single-colour (empty) maps, EXR values
//!   above 1, unreadable files, unsupported files, missing inputs
//! - in folders, hidden files (`.name`), `Thumbs.db`, `desktop.ini` and Unity `.meta` files are skipped
//!   without a warning; every other non-image file gets an info warning
//! - files named like a height map are skipped too, without a warning (not used for now)

use std::collections::BTreeMap;
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use image::DynamicImage;

use crate::derived::{
    ColorSpace, ImageFormat, Severity, Subject, TextureFile, TextureImage, TextureMap, TextureRole,
    TextureSet, TextureSetSource, Warning,
};

use super::names::parse_name;
use super::pixels::analyse;
use super::psd;

/// Fluent keys of the warnings this module writes (`locales/en/textures.ftl`).
pub mod codes {
    /// An input path does not exist or can't be listed. Args: `file`.
    pub const INPUT_MISSING: &str = "warn-texture-input-missing";
    /// Not a supported image format. Args: `file`.
    pub const UNSUPPORTED_FILE: &str = "warn-texture-unsupported-file";
    /// A supported format that could not be decoded. Args: `file`.
    pub const UNREADABLE: &str = "warn-texture-unreadable";
    /// No role could be read from the file name. Args: `file`.
    pub const UNKNOWN_ROLE: &str = "warn-texture-unknown-role";
    /// A second map of the same role in one texture set. Args: `file`, `set`, `role`.
    pub const DUPLICATE_ROLE: &str = "warn-texture-duplicate-role";
    /// A single-colour map; not assigned anywhere. Args: `file`.
    pub const EMPTY: &str = "warn-texture-empty";
    /// EXR values above 1 that will be clipped. Args: `file`.
    pub const VALUES_CLIPPED: &str = "warn-texture-values-clipped";

    /// Every key, for the translation test.
    pub const ALL: &[&str] = &[
        INPUT_MISSING,
        UNSUPPORTED_FILE,
        UNREADABLE,
        UNKNOWN_ROLE,
        DUPLICATE_ROLE,
        EMPTY,
        VALUES_CLIPPED,
    ];
}

/// The result of [`ingest`]; goes into `DerivedData::texture_sets`, `texture_files` and `warnings`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ingest {
    /// Groups of files sharing a name, sorted by name; maps sorted by role.
    pub texture_sets: Vec<TextureSet>,
    /// Files with no known role, and second maps of a role already in their set; sorted by path.
    pub texture_files: Vec<TextureFile>,
    /// What the UI should point out.
    pub warnings: Vec<Warning>,
}

/// Read texture files and folders. Never fails: everything that can't be used becomes a warning.
pub fn ingest<P: AsRef<Path>>(inputs: &[P]) -> Ingest {
    ingest_with(inputs, &mut |_, _, _| {})
}

/// [`ingest`], telling `read` of each image file once it is read: its index (from 0, in the order they finish), how
/// many image files there are, and its path. Called on the caller's thread.
pub fn ingest_with<P: AsRef<Path>>(
    inputs: &[P],
    read: &mut dyn FnMut(usize, usize, &Path),
) -> Ingest {
    let mut out = Ingest::default();
    let mut files: Vec<(PathBuf, bool)> = Vec::new(); // (path, found in a folder)
    for input in inputs {
        let path = absolute(input.as_ref());
        if path.is_dir() {
            if !walk(&path, &mut files) {
                out.warnings
                    .push(warning(Severity::Error, codes::INPUT_MISSING, &path, []));
            }
        } else if path.is_file() {
            files.push((path, false));
        } else {
            out.warnings
                .push(warning(Severity::Error, codes::INPUT_MISSING, &path, []));
        }
    }
    // the same file given directly and inside a folder is read once
    files.sort();
    files.dedup_by(|a, b| a.0 == b.0);

    let mut images: Vec<(PathBuf, ImageFormat)> = Vec::new();
    for (path, in_folder) in files {
        if in_folder && ignored(&path) {
            continue;
        }
        match format_of(&path) {
            Some(_) if is_height(&path) => {}
            Some(format) => images.push((path, format)),
            None => {
                let severity = if in_folder {
                    Severity::Info
                } else {
                    Severity::Warning
                };
                out.warnings
                    .push(warning(severity, codes::UNSUPPORTED_FILE, &path, []));
            }
        }
    }

    let read = read_all(&images, read);

    // set key (lowercase) -> set
    let mut sets: BTreeMap<String, TextureSet> = BTreeMap::new();
    for ((path, _), result) in images.iter().zip(read) {
        let Some(image) = result else {
            out.warnings
                .push(warning(Severity::Warning, codes::UNREADABLE, path, []));
            continue;
        };
        if !image.has_content {
            out.warnings
                .push(warning(Severity::Info, codes::EMPTY, path, []));
        }
        if image.values_above_one {
            out.warnings
                .push(warning(Severity::Warning, codes::VALUES_CLIPPED, path, []));
        }
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let name = parse_name(&stem);
        let Some(role) = name.role else {
            out.warnings
                .push(warning(Severity::Warning, codes::UNKNOWN_ROLE, path, []));
            out.texture_files.push(TextureFile { role: None, image });
            continue;
        };
        let set_name = if name.set_name.is_empty() {
            folder_name(path)
        } else {
            name.set_name
        };
        let set = sets
            .entry(set_name.to_lowercase())
            .or_insert_with(|| TextureSet {
                name: set_name.clone(),
                source: TextureSetSource::Files,
                resolution: 0,
                channels: Vec::new(),
                maps: Vec::new(),
            });
        if set.maps.iter().any(|m| m.role == Some(role)) {
            out.warnings.push(warning(
                Severity::Warning,
                codes::DUPLICATE_ROLE,
                path,
                [("set", set.name.clone()), ("role", role_id(role))],
            ));
            out.texture_files.push(TextureFile {
                role: Some(role),
                image,
            });
            continue;
        }
        set.maps.push(TextureMap {
            role: Some(role),
            channel: String::new(),
            image,
        });
    }
    out.texture_sets = sets.into_values().collect();
    for set in &mut out.texture_sets {
        set.maps.sort_by_key(|m| m.role);
    }
    out
}

/// Decode every image, in parallel; `None` for files that can't be read.
fn read_all(
    images: &[(PathBuf, ImageFormat)],
    on_read: &mut dyn FnMut(usize, usize, &Path),
) -> Vec<Option<TextureImage>> {
    if images.is_empty() {
        return Vec::new();
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let chunk = images.len().div_ceil(threads);
    let (tx, rx) = std::sync::mpsc::channel::<&Path>();
    std::thread::scope(|s| {
        let handles: Vec<_> = images
            .chunks(chunk)
            .map(|c| {
                let tx = tx.clone();
                s.spawn(move || {
                    c.iter()
                        // a decoder bug on a broken file must not take the app down: that file is unreadable
                        .map(|(p, f)| {
                            let image =
                                std::panic::catch_unwind(|| read_image(p, *f)).unwrap_or(None);
                            let _ = tx.send(p.as_path());
                            image
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        drop(tx);
        // Ends once every reader is done (its sender dropped).
        for (i, path) in rx.iter().enumerate() {
            on_read(i, images.len(), path);
        }
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("decoder panics are caught per file"))
            .collect()
    })
}

/// Decodes an image file (PSD: the flattened composite). Also gives the PSD's bit depth per channel.
pub(crate) fn decode(
    path: &Path,
    format: ImageFormat,
) -> Result<(DynamicImage, Option<u8>), String> {
    match format {
        ImageFormat::Psd => {
            let data = fs::read(path).map_err(|e| e.to_string())?;
            let (image, depth) = psd::decode(&data).map_err(|e| e.to_string())?;
            Ok((image, Some(depth)))
        }
        _ => {
            let file = fs::File::open(path).map_err(|e| e.to_string())?;
            let reader =
                image::ImageReader::with_format(BufReader::new(file), decoder_format(format));
            Ok((reader.decode().map_err(|e| e.to_string())?, None))
        }
    }
}

/// A small RGBA 8-bit preview of an image file for the UI: at most `max_edge` pixels on its longer side, aspect
/// kept, never enlarged. Float images (EXR) are clamped to 0-1 as stored. Errors are English technical text.
pub fn thumbnail(path: &Path, max_edge: u32) -> Result<image::RgbaImage, String> {
    thumbnail_sized(path, max_edge).map(|t| t.image)
}

/// A [`thumbnail`] and what a preview says about its file.
pub struct Thumbnail {
    /// The stored channel values: colours are neither multiplied by alpha nor weighted by it when shrunk, so they
    /// survive under a transparent pixel.
    pub image: image::RgbaImage,
    /// Width and height of the image in the file.
    pub source: [u32; 2],
    /// Whether the file has an alpha channel (`image` always has one).
    pub alpha: bool,
}

/// [`thumbnail`] with the size and channels of the image in the file.
pub fn thumbnail_sized(path: &Path, max_edge: u32) -> Result<Thumbnail, String> {
    let format = format_of(path).ok_or_else(|| "not a supported image".to_owned())?;
    let (image, _) = decode(path, format)?;
    let source = [image.width(), image.height()];
    let alpha = image.color().has_alpha();
    let edge = max_edge.max(1);
    let image = if image.width() > edge || image.height() > edge {
        image.thumbnail(edge, edge)
    } else {
        image
    };
    Ok(Thumbnail {
        image: image.into_rgba8(),
        source,
        alpha,
    })
}

/// Decode one image and analyse its pixels.
pub fn read_image(path: &Path, format: ImageFormat) -> Option<TextureImage> {
    let (image, source_depth) = decode(path, format).ok()?;
    let px = analyse(&image);
    let role = path
        .file_stem()
        .and_then(|s| parse_name(&s.to_string_lossy()).role);
    Some(TextureImage {
        path: path.to_string_lossy().into_owned(),
        format,
        width: image.width(),
        height: image.height(),
        bit_depth: source_depth.unwrap_or(px.bit_depth),
        color_space: color_space(format, role),
        has_content: px.has_content,
        flat_color: (!px.has_content).then_some(px.first),
        alpha_used: px.alpha_used,
        values_above_one: px.values_above_one,
    })
}

/// Colour space of the file's pixels.
pub fn color_space(format: ImageFormat, role: Option<TextureRole>) -> ColorSpace {
    match (format, role) {
        (ImageFormat::Exr, _) => ColorSpace::Linear,
        (_, None | Some(TextureRole::BaseColor | TextureRole::Emission)) => ColorSpace::Srgb,
        _ => ColorSpace::Linear,
    }
}

/// Image format from the file extension (case-insensitive); none for anything else.
pub fn format_of(path: &Path) -> Option<ImageFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpg,
        "tga" => ImageFormat::Tga,
        "tif" | "tiff" => ImageFormat::Tiff,
        "exr" => ImageFormat::Exr,
        "psd" => ImageFormat::Psd,
        _ => return None,
    })
}

fn decoder_format(format: ImageFormat) -> image::ImageFormat {
    match format {
        ImageFormat::Png => image::ImageFormat::Png,
        ImageFormat::Jpg => image::ImageFormat::Jpeg,
        ImageFormat::Tga => image::ImageFormat::Tga,
        ImageFormat::Tiff => image::ImageFormat::Tiff,
        ImageFormat::Exr => image::ImageFormat::OpenExr,
        ImageFormat::Psd => unreachable!("PSD is read by textures::psd"),
    }
}

/// Whether the file name says height map.
fn is_height(path: &Path) -> bool {
    path.file_stem()
        .is_some_and(|s| parse_name(&s.to_string_lossy()).role == Some(TextureRole::Height))
}

/// Files in a folder that are skipped without a warning.
fn ignored(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    name.starts_with('.') || name == "thumbs.db" || name == "desktop.ini" || name.ends_with(".meta")
}

/// Collect every file under `dir` (sorted, recursive). False when `dir` can't be listed.
fn walk(dir: &Path, out: &mut Vec<(PathBuf, bool)>) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            walk(&p, out);
        } else if p.is_file() {
            out.push((p, true));
        }
    }
    true
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

pub(crate) fn folder_name(path: &Path) -> String {
    path.parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The role's JSON name (`baseColor`), the value the translations select on.
pub(crate) fn role_id(role: TextureRole) -> String {
    serde_json::to_value(role)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn warning<const N: usize>(
    severity: Severity,
    code: &str,
    path: &Path,
    extra: [(&str, String); N],
) -> Warning {
    let file = path
        .file_name()
        .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy())
        .into_owned();
    let mut args: BTreeMap<String, String> = BTreeMap::from([("file".to_owned(), file)]);
    args.extend(extra.into_iter().map(|(k, v)| (k.to_owned(), v)));
    Warning {
        severity,
        code: code.to_owned(),
        args,
        subject: Some(Subject::Texture {
            path: path.to_string_lossy().into_owned(),
        }),
    }
}
