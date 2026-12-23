//! Dev tool: makes the app icon's `icon.ico` (Windows) and `icon.icns` (macOS) from the two drawings
//! `icon-16.png` and `icon-32.png` in `assets/icon/` (doc/distribution.md, app icon).
//!
//! ```text
//! cargo run -p avipack --example app_icon
//! ```
//!
//! The icon is pixel art: every size is one of the drawings enlarged by a whole number, never smoothed.
//! `cargo test -p avipack --example app_icon` checks that the committed files are in step with the drawings.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::imageops::{FilterType, resize};
use image::{ImageFormat, RgbaImage};

/// The sizes in the `.ico`. 20, 24 and 40 are left out: no drawing fits them by a whole number, and Windows' own
/// scaling looks better there than a small drawing with a wide margin.
const ICO_SIZES: &[u32] = &[16, 32, 48, 64, 128, 256];
/// From this size on `.ico` entries are PNG, below they are bitmaps, which every reader of icons understands.
const ICO_PNG_FROM: u32 = 128;

/// The entries of the `.icns`: type, size in pixels. The `@2x` types repeat a size for Retina screens.
const ICNS_ENTRIES: &[(&[u8; 4], u32)] = &[
    (b"ic04", 16),
    (b"ic05", 32),
    (b"ic11", 32), // 16@2x
    (b"ic12", 64), // 32@2x
    (b"ic07", 128),
    (b"ic13", 256), // 128@2x
    (b"ic08", 256),
    (b"ic14", 512), // 256@2x
    (b"ic09", 512),
    (b"ic10", 1024), // 512@2x
];

fn main() {
    let dir = icon_dir();
    let drawings = Drawings::read(&dir);
    for (name, bytes) in [("icon.ico", ico(&drawings)), ("icon.icns", icns(&drawings))] {
        std::fs::write(dir.join(name), &bytes).expect("write the icon");
        println!("{name}: {} bytes", bytes.len());
    }
}

fn icon_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icon")
}

struct Drawings {
    small: RgbaImage,
    large: RgbaImage,
}

impl Drawings {
    fn read(dir: &Path) -> Self {
        let read = |size: u32| {
            let image = image::open(dir.join(format!("icon-{size}.png")))
                .expect("read the drawing")
                .into_rgba8();
            assert_eq!(image.dimensions(), (size, size));
            image
        };
        Self {
            small: read(16),
            large: read(32),
        }
    }

    /// The icon at `size` pixels: the 32 px drawing where it fits by a whole number, else the 16 px one.
    fn at(&self, size: u32) -> RgbaImage {
        let drawing = if size.is_multiple_of(32) {
            &self.large
        } else {
            &self.small
        };
        assert!(size.is_multiple_of(drawing.width()), "{size} px");
        resize(drawing, size, size, FilterType::Nearest)
    }
}

fn png(image: &RgbaImage) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("encode a PNG");
    bytes.into_inner()
}

fn ico(drawings: &Drawings) -> Vec<u8> {
    let entries: Vec<(u32, Vec<u8>)> = ICO_SIZES
        .iter()
        .map(|&size| {
            let image = drawings.at(size);
            let data = if size >= ICO_PNG_FROM {
                png(&image)
            } else {
                ico_bitmap(&image)
            };
            (size, data)
        })
        .collect();

    let mut out = Vec::new();
    for value in [0, 1, entries.len() as u16] {
        out.extend(value.to_le_bytes());
    }
    let mut offset = 6 + 16 * entries.len();
    for (size, data) in &entries {
        let side = if *size == 256 { 0 } else { *size as u8 };
        out.extend([side, side, 0, 0]);
        out.extend(1u16.to_le_bytes()); // planes
        out.extend(32u16.to_le_bytes()); // bits per pixel
        out.extend((data.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in entries {
        out.extend(data);
    }
    out
}

/// A bitmap as `.ico` files hold it: header, BGRA rows from the bottom up, then the 1-bit transparency mask.
fn ico_bitmap(image: &RgbaImage) -> Vec<u8> {
    let (width, height) = image.dimensions();
    let mut out = Vec::new();
    out.extend(40u32.to_le_bytes()); // header size
    out.extend(width.to_le_bytes());
    out.extend((height * 2).to_le_bytes()); // colour and mask
    out.extend(1u16.to_le_bytes()); // planes
    out.extend(32u16.to_le_bytes()); // bits per pixel
    out.extend([0; 24]); // uncompressed, no palette
    for y in (0..height).rev() {
        for x in 0..width {
            let [r, g, b, a] = image.get_pixel(x, y).0;
            out.extend([b, g, r, a]);
        }
    }
    let mask_row = width.div_ceil(32) as usize * 4;
    for y in (0..height).rev() {
        let mut row = vec![0u8; mask_row];
        for x in 0..width {
            if image.get_pixel(x, y).0[3] == 0 {
                row[x as usize / 8] |= 0x80 >> (x % 8);
            }
        }
        out.extend(row);
    }
    out
}

fn icns(drawings: &Drawings) -> Vec<u8> {
    let mut body = Vec::new();
    for (kind, size) in ICNS_ENTRIES {
        let image = drawings.at(*size);
        let data = match *kind {
            b"ic04" | b"ic05" => icns_argb(&image),
            _ => png(&image),
        };
        body.extend(*kind);
        body.extend((data.len() as u32 + 8).to_be_bytes());
        body.extend(data);
    }
    let mut out = b"icns".to_vec();
    out.extend((body.len() as u32 + 8).to_be_bytes());
    out.extend(body);
    out
}

/// The format of the two smallest `.icns` types: the alpha, red, green and blue planes, each run-length encoded.
fn icns_argb(image: &RgbaImage) -> Vec<u8> {
    let mut out = b"ARGB".to_vec();
    for channel in [3, 0, 1, 2] {
        let plane: Vec<u8> = image.pixels().map(|p| p.0[channel]).collect();
        run_length(&plane, &mut out);
    }
    out
}

/// A control byte below 128 is followed by that many + 1 plain bytes; from 128 on, by one byte repeated
/// control - 125 times (3 to 130).
fn run_length(plane: &[u8], out: &mut Vec<u8>) {
    let run_at = |at: usize| {
        plane[at..]
            .iter()
            .take(130)
            .take_while(|b| **b == plane[at])
            .count()
    };
    let mut at = 0;
    while at < plane.len() {
        let run = run_at(at);
        if run >= 3 {
            out.extend([(run + 125) as u8, plane[at]]);
            at += run;
        } else {
            let start = at;
            while at < plane.len() && at - start < 128 && run_at(at) < 3 {
                at += 1;
            }
            out.push((at - start - 1) as u8);
            out.extend(&plane[start..at]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file's parts; PNGs as their pixels, so another version of the encoder doesn't count as a change.
    fn parts(file: &[u8], ranges: Vec<std::ops::Range<usize>>) -> Vec<Vec<u8>> {
        ranges
            .into_iter()
            .map(
                |range| match image::load_from_memory(&file[range.clone()]) {
                    Ok(image) => image.into_rgba8().into_raw(),
                    Err(_) => file[range].to_vec(),
                },
            )
            .collect()
    }

    fn ico_parts(file: &[u8]) -> Vec<Vec<u8>> {
        let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let ranges = (0..usize::from(file[4]))
            .map(|i| 6 + 16 * i)
            .map(|entry| number(entry + 12)..number(entry + 12) + number(entry + 8))
            .collect();
        parts(file, ranges)
    }

    fn icns_parts(file: &[u8]) -> Vec<Vec<u8>> {
        let mut ranges = Vec::new();
        let mut at = 8;
        while at < file.len() {
            let length = u32::from_be_bytes(file[at + 4..at + 8].try_into().unwrap()) as usize;
            ranges.push(at + 8..at + length);
            at += length;
        }
        parts(file, ranges)
    }

    #[test]
    fn committed_icons_are_in_step_with_the_drawings() {
        let dir = icon_dir();
        let drawings = Drawings::read(&dir);
        let read = |name: &str| std::fs::read(dir.join(name)).unwrap();
        let hint = "run `cargo run -p avipack --example app_icon`";
        assert!(
            ico_parts(&read("icon.ico")) == ico_parts(&ico(&drawings)),
            "icon.ico: {hint}"
        );
        assert!(
            icns_parts(&read("icon.icns")) == icns_parts(&icns(&drawings)),
            "icon.icns: {hint}"
        );
    }
}
