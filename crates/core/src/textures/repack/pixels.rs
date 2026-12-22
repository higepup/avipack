//! The pixel work of one output file.
//!
//! - sources are decoded once per file and read channel by channel as 16-bit planes (8-bit values `v * 257`, so
//!   8-bit sources come out exactly as they went in)
//! - a single-channel source role (metallic, roughness, masks, ...) reads the first channel (gray or R)
//! - EXR is linear and clamped to 0-1; colour channels (base colour, emission) from a linear source are encoded
//!   to sRGB. Data channels are never converted (PNG/TGA/... data maps hold linear values)
//! - normal maps: DirectX maps get their green channel flipped (`1 - g`); output is OpenGL (Y+)
//! - smoothness: the smoothness map, else `1 - roughness`, else the alpha of a metallic/smoothness map, else 0.5;
//!   metallic: the metallic map, else the red channel of a metallic/smoothness map, else 0
//! - bit depth: the deepest source, capped at 16 (float -> 16), never below 8: 8-bit sources stay 8-bit
//! - size: the largest source (by area), scaled down to the file's max size (longer side, aspect kept,
//!   `textures::size::fit`); smaller sources of the same file are scaled up to it (bilinear), with an info warning
//! - written as PNG through a temp file and a rename; [`compose`] is the image before that, also made smaller for the
//!   UI's previews (`preview.rs`)

use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::{DynamicImage, ImageBuffer, Luma};

use super::{FileJob, Layout, OutputFile, codes};
use crate::derived::{ImageFormat, Severity, Subject, TextureRole, Warning};
use crate::textures::ingest;

const MAX: u16 = u16::MAX;
/// 0.5, exactly 128 when written as 8-bit.
const HALF: u16 = 128 * 257;
/// Unity's dielectric specular (linear), as in its `DiffuseAndSpecularFromMetallic`.
const DIELECTRIC: f32 = 0.04;

/// The result of one file.
#[derive(Debug, Clone)]
pub(super) struct Rendered {
    /// `None` when no source could be read.
    pub file: Option<OutputFile>,
    pub warnings: Vec<Warning>,
}

/// Why a file could not be made (stops the run).
#[derive(Debug)]
pub(super) enum Failure {
    Write { path: PathBuf, message: String },
    Panic,
}

/// A decoded source map.
pub(super) struct Source {
    image: DynamicImage,
    /// Stored linear (EXR): colour channels need sRGB encoding.
    linear: bool,
    /// Bits per channel used for the output, 8 or 16.
    depth: u8,
}

impl Source {
    /// Memory the pixels take.
    pub fn bytes(&self) -> usize {
        self.image.as_bytes().len()
    }
}

/// The decoded sources of a file, by role.
type Sources = BTreeMap<TextureRole, Arc<Source>>;

/// One channel, 16-bit.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Plane {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u16>,
}

impl Plane {
    fn constant(width: u32, height: u32, value: u16) -> Self {
        Self {
            width,
            height,
            data: vec![value; (width as usize) * (height as usize)],
        }
    }

    /// Bilinear scale to the given size (no-op when it already has it).
    fn resized(self, width: u32, height: u32) -> Self {
        if (self.width, self.height) == (width, height) {
            return self;
        }
        let buf: ImageBuffer<Luma<u16>, Vec<u16>> =
            ImageBuffer::from_raw(self.width, self.height, self.data).expect("plane size");
        let r = image::imageops::resize(&buf, width, height, image::imageops::FilterType::Triangle);
        Self {
            width,
            height,
            data: r.into_raw(),
        }
    }

    fn map(mut self, f: impl Fn(u16) -> u16) -> Self {
        self.data.iter_mut().for_each(|v| *v = f(*v));
        self
    }
}

pub(super) fn to_srgb(l: f32) -> f32 {
    if l <= 0.003_130_8 {
        12.92 * l
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

pub(super) fn to_linear(s: f32) -> f32 {
    if s <= 0.040_45 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn quantize(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

fn unit(v: u16) -> f32 {
    f32::from(v) / 65535.0
}

/// Decodes a source map. The error is English technical text.
pub(super) fn load(path: &str) -> Result<Source, String> {
    let path = Path::new(path);
    let format = ingest::format_of(path).ok_or_else(|| "not a supported image".to_owned())?;
    let (image, _) = ingest::decode(path, format)?;
    let color = image.color();
    let bits = color.bytes_per_pixel() / color.channel_count() * 8;
    Ok(Source {
        image,
        linear: format == ImageFormat::Exr,
        depth: bits.clamp(8, 16),
    })
}

/// Channel `c` (0 R, 1 G, 2 B, 3 A) of a source as a plane. Gray images give their gray value for R, G and B; a
/// missing alpha is 1. `colour`: an sRGB colour channel (encoded when the source is linear).
fn channel(src: &Source, c: usize, colour: bool) -> Plane {
    use DynamicImage::*;
    let img = &src.image;
    let (width, height) = (img.width(), img.height());
    let color = img.color();
    let n = usize::from(color.channel_count());
    let alpha = color.has_alpha();
    if c == 3 && !alpha {
        return Plane::constant(width, height, MAX);
    }
    let i = match (n, c) {
        (1 | 2, 3) => 1,
        (1 | 2, _) => 0,
        _ => c,
    };
    let encode = colour && src.linear && c < 3;
    let tf = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        quantize(if encode { to_srgb(v) } else { v })
    };
    let data: Vec<u16> = match img {
        ImageLuma8(b) => pick(b.as_raw(), n, i, |v| conv8(v, encode, &tf)),
        ImageLumaA8(b) => pick(b.as_raw(), n, i, |v| conv8(v, encode, &tf)),
        ImageRgb8(b) => pick(b.as_raw(), n, i, |v| conv8(v, encode, &tf)),
        ImageRgba8(b) => pick(b.as_raw(), n, i, |v| conv8(v, encode, &tf)),
        ImageLuma16(b) => pick(b.as_raw(), n, i, |v| conv16(v, encode, &tf)),
        ImageLumaA16(b) => pick(b.as_raw(), n, i, |v| conv16(v, encode, &tf)),
        ImageRgb16(b) => pick(b.as_raw(), n, i, |v| conv16(v, encode, &tf)),
        ImageRgba16(b) => pick(b.as_raw(), n, i, |v| conv16(v, encode, &tf)),
        ImageRgb32F(b) => pick(b.as_raw(), n, i, tf),
        ImageRgba32F(b) => pick(b.as_raw(), n, i, tf),
        other => {
            let b = other.to_rgba32f();
            pick(b.as_raw(), 4, c, tf)
        }
    };
    Plane {
        width,
        height,
        data,
    }
}

fn conv8(v: u8, encode: bool, tf: &impl Fn(f32) -> u16) -> u16 {
    if encode {
        tf(f32::from(v) / 255.0)
    } else {
        u16::from(v) * 257
    }
}

fn conv16(v: u16, encode: bool, tf: &impl Fn(f32) -> u16) -> u16 {
    if encode { tf(unit(v)) } else { v }
}

fn pick<T: Copy>(raw: &[T], n: usize, i: usize, f: impl Fn(T) -> u16) -> Vec<u16> {
    raw.iter().skip(i).step_by(n).map(|v| f(*v)).collect()
}

/// The size a file is written at; `None` when no source could be read.
pub(super) fn written_size(job: &FileJob, sources: &Sources) -> Option<(u32, u32)> {
    let largest = sources
        .values()
        .max_by_key(|s| u64::from(s.image.width()) * u64::from(s.image.height()))?;
    let (w, h) =
        crate::textures::size::fit(largest.image.width(), largest.image.height(), job.max_size);
    // only single colours: a small image of that colour (`size::FLAT_SIZE`)
    let flat = sources
        .values()
        .all(|s| !crate::textures::pixels::analyse(&s.image).has_content);
    Some(if flat {
        let flat = crate::textures::size::FLAT_SIZE;
        (w.min(flat), h.min(flat))
    } else {
        (w, h)
    })
}

/// Bits per channel of a file: the deepest source's.
fn depth(sources: &Sources) -> u8 {
    sources.values().map(|s| s.depth).max().unwrap_or(8)
}

/// The image of a file written at `written`, made at `size`: the same, or smaller for a preview.
pub(super) fn compose(
    layout: Layout,
    sources: &Sources,
    written: (u32, u32),
    size: (u32, u32),
) -> DynamicImage {
    let (w, h) = size;
    let planes = pack(layout, sources, w, h, size != written);
    assemble(&planes, depth(sources), w, h)
}

/// Makes and writes one file.
pub(super) fn render(job: &FileJob, dir: &Path) -> Result<Rendered, Failure> {
    let mut warnings = Vec::new();
    let warn = |severity, code: &str, file: &str, extra: Vec<(&str, String)>| {
        let mut args = BTreeMap::from([
            ("material".to_owned(), job.material.clone()),
            ("file".to_owned(), super::file_name_of(file)),
        ]);
        args.extend(extra.into_iter().map(|(k, v)| (k.to_owned(), v)));
        Warning {
            severity,
            code: code.to_owned(),
            args,
            subject: Some(Subject::Texture {
                path: file.to_owned(),
            }),
        }
    };
    let mut sources = Sources::new();
    for (role, path) in &job.sources {
        match load(path) {
            Ok(s) => {
                sources.insert(*role, Arc::new(s));
            }
            Err(_) => warnings.push(warn(Severity::Warning, codes::UNREADABLE, path, vec![])),
        }
    }
    let Some((w, h)) = written_size(job, &sources) else {
        return Ok(Rendered {
            file: None,
            warnings,
        });
    };
    for (role, s) in &sources {
        // only a source that is scaled up (scaling down to the max size is what was asked for)
        if s.image.width() < w || s.image.height() < h {
            warnings.push(warn(
                Severity::Info,
                codes::RESIZED,
                &job.sources[role],
                vec![("width", w.to_string()), ("height", h.to_string())],
            ));
        }
    }

    let image = compose(job.layout, &sources, (w, h), (w, h));
    let file_name = job.file_name.clone();
    let path = dir.join(&file_name);
    let (channels, alpha_used) = write(&path, &image)?;
    Ok(Rendered {
        file: Some(OutputFile {
            file_name,
            path,
            layout: job.layout,
            width: w,
            height: h,
            channels,
            bit_depth: depth(&sources),
            alpha_used,
        }),
        warnings,
    })
}

/// The output channels of a layout at size `w` x `h`, from the decoded sources. `reduced`: smaller than the file is
/// written (a preview).
fn pack(layout: Layout, sources: &Sources, w: u32, h: u32, reduced: bool) -> Vec<Plane> {
    use TextureRole as R;
    let get = |role: R, c: usize, colour: bool| {
        sources
            .get(&role)
            .map(|s| channel(s, c, colour).resized(w, h))
    };
    let constant = |v: u16| Plane::constant(w, h, v);
    let rgb = |role: R, colour: bool| -> Option<[Plane; 3]> {
        Some([
            get(role, 0, colour)?,
            get(role, 1, colour)?,
            get(role, 2, colour)?,
        ])
    };
    let base =
        || rgb(R::BaseColor, true).unwrap_or_else(|| [constant(MAX), constant(MAX), constant(MAX)]);
    let alpha = || {
        get(R::Opacity, 0, false).or_else(|| {
            let src = sources.get(&R::BaseColor)?;
            if !src.image.color().has_alpha() {
                return None;
            }
            let used = |a: &Plane| a.data.iter().any(|v| *v < MAX);
            let a = channel(src, 3, false);
            // a few see-through pixels may not survive a preview's size; the written file still has its alpha
            let kept = reduced && used(&a);
            let a = a.resized(w, h);
            (kept || used(&a)).then_some(a)
        })
    };
    let metallic = || get(R::Metallic, 0, false).or_else(|| get(R::MetallicSmoothness, 0, false));
    let smoothness = || {
        get(R::Smoothness, 0, false)
            .or_else(|| get(R::Roughness, 0, false).map(|p| p.map(|v| MAX - v)))
            .or_else(|| get(R::MetallicSmoothness, 3, false))
            .unwrap_or_else(|| constant(HALF))
    };
    // colour planes (sRGB) x f(metallic) in linear space
    let tint = |rgb: [Plane; 3], m: &Plane, f: &dyn Fn(f32, f32) -> f32| -> Vec<Plane> {
        rgb.into_iter()
            .map(|mut p| {
                for (v, m) in p.data.iter_mut().zip(&m.data) {
                    *v = quantize(to_srgb(f(to_linear(unit(*v)), unit(*m))));
                }
                p
            })
            .collect()
    };
    let gray = |role: R| vec![get(role, 0, false).unwrap_or_else(|| constant(0))];

    match layout {
        Layout::BaseColor => {
            let mut out: Vec<Plane> = base().into();
            out.extend(alpha());
            out
        }
        Layout::BaseColorSpecular => {
            let m = metallic().unwrap_or_else(|| constant(0));
            let mut out = tint(base(), &m, &|albedo, m| albedo * (1.0 - m));
            out.extend(alpha());
            out
        }
        Layout::Normal => {
            if let Some(n) = rgb(R::Normal, false) {
                n.into()
            } else if let Some([r, g, b]) = rgb(R::NormalDirectX, false) {
                vec![r, g.map(|v| MAX - v), b]
            } else {
                vec![constant(HALF), constant(HALF), constant(MAX)]
            }
        }
        Layout::PoiyomiPacked => vec![
            metallic().unwrap_or_else(|| constant(0)),
            smoothness(),
            constant(MAX),
            constant(MAX),
        ],
        Layout::MetallicGloss => vec![
            metallic().unwrap_or_else(|| constant(0)),
            constant(0),
            constant(0),
            smoothness(),
        ],
        Layout::SpecularGloss => {
            let m = metallic().unwrap_or_else(|| constant(0));
            let mut out = tint(base(), &m, &|albedo, m| {
                DIELECTRIC + (albedo - DIELECTRIC) * m
            });
            out.push(smoothness());
            out
        }
        Layout::Emission => rgb(R::Emission, true)
            .map(Vec::from)
            .unwrap_or_else(|| vec![constant(0), constant(0), constant(0)]),
        Layout::Occlusion => gray(R::Occlusion),
        Layout::OutlineMask => gray(R::OutlineMask),
        Layout::ShadowRampMask => gray(R::ShadowRampMask),
    }
}

/// The planes as one image (1, 3 or 4 channels) at `depth` bits.
fn assemble(planes: &[Plane], depth: u8, w: u32, h: u32) -> DynamicImage {
    let n = planes.len();
    let pixels = (w as usize) * (h as usize);
    let mut samples: Vec<u16> = Vec::with_capacity(pixels * n);
    for i in 0..pixels {
        samples.extend(planes.iter().map(|p| p.data[i]));
    }
    if depth <= 8 {
        let s: Vec<u8> = samples
            .iter()
            .map(|v| ((u32::from(*v) + 128) / 257) as u8)
            .collect();
        match n {
            1 => DynamicImage::ImageLuma8(ImageBuffer::from_raw(w, h, s).expect("size")),
            3 => DynamicImage::ImageRgb8(ImageBuffer::from_raw(w, h, s).expect("size")),
            _ => DynamicImage::ImageRgba8(ImageBuffer::from_raw(w, h, s).expect("size")),
        }
    } else {
        match n {
            1 => DynamicImage::ImageLuma16(ImageBuffer::from_raw(w, h, samples).expect("size")),
            3 => DynamicImage::ImageRgb16(ImageBuffer::from_raw(w, h, samples).expect("size")),
            _ => DynamicImage::ImageRgba16(ImageBuffer::from_raw(w, h, samples).expect("size")),
        }
    }
}

/// Writes the image as a PNG. Gives (channels, alpha used).
fn write(path: &Path, image: &DynamicImage) -> Result<(u8, bool), Failure> {
    let alpha_used = match image {
        DynamicImage::ImageRgba8(b) => b.pixels().any(|p| p.0[3] < u8::MAX),
        DynamicImage::ImageRgba16(b) => b.pixels().any(|p| p.0[3] < MAX),
        _ => false,
    };
    let fail = |p: &Path, e: &dyn std::fmt::Display| Failure::Write {
        path: p.to_path_buf(),
        message: e.to_string(),
    };
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let file = std::fs::File::create(&tmp).map_err(|e| fail(&tmp, &e))?;
    let mut writer = BufWriter::new(file);
    image
        .write_to(&mut writer, image::ImageFormat::Png)
        .map_err(|e| fail(&tmp, &e))?;
    writer.flush().map_err(|e| fail(&tmp, &e))?;
    drop(writer);
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        fail(path, &e)
    })?;
    Ok((image.color().channel_count(), alpha_used))
}
