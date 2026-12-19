//! What the pixels of a decoded image say: bit depth, single colour, alpha use, HDR values.

use image::DynamicImage;

/// Read from an image's pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelInfo {
    /// Bits per channel of the decoded data (8, 16, 32).
    pub bit_depth: u8,
    /// Not every pixel is the same (alpha included).
    pub has_content: bool,
    /// Has an alpha channel with a value below its maximum.
    pub alpha_used: bool,
    /// A float image with a colour value above 1.
    pub values_above_one: bool,
    /// The first pixel, 8 bits per channel (RGBA): the colour of a single-colour image.
    pub first: [u8; 4],
}

/// Analyse a decoded image.
pub fn analyse(image: &DynamicImage) -> PixelInfo {
    use DynamicImage::*;
    let (has_content, alpha_used) = match image {
        ImageLuma8(i) => scan(i.as_raw(), 1, false, u8::MAX),
        ImageLumaA8(i) => scan(i.as_raw(), 2, true, u8::MAX),
        ImageRgb8(i) => scan(i.as_raw(), 3, false, u8::MAX),
        ImageRgba8(i) => scan(i.as_raw(), 4, true, u8::MAX),
        ImageLuma16(i) => scan(i.as_raw(), 1, false, u16::MAX),
        ImageLumaA16(i) => scan(i.as_raw(), 2, true, u16::MAX),
        ImageRgb16(i) => scan(i.as_raw(), 3, false, u16::MAX),
        ImageRgba16(i) => scan(i.as_raw(), 4, true, u16::MAX),
        ImageRgb32F(i) => scan(i.as_raw(), 3, false, 1.0),
        ImageRgba32F(i) => scan(i.as_raw(), 4, true, 1.0),
        other => {
            let i = other.to_rgba32f();
            scan(i.as_raw(), 4, other.color().has_alpha(), 1.0)
        }
    };
    let values_above_one = match image {
        ImageRgb32F(i) => i.as_raw().iter().any(|v| *v > 1.0),
        ImageRgba32F(i) => i
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[..3].iter().any(|v| *v > 1.0)),
        _ => false,
    };
    let first = if image.width() > 0 && image.height() > 0 {
        use image::GenericImageView;
        image.get_pixel(0, 0).0
    } else {
        [0; 4]
    };
    let color = image.color();
    PixelInfo {
        first,
        bit_depth: (color.bytes_per_pixel() / color.channel_count() * 8),
        has_content,
        alpha_used,
        values_above_one,
    }
}

/// (any pixel differs from the first, alpha below `max` somewhere)
fn scan<T: Copy + PartialOrd>(samples: &[T], channels: usize, alpha: bool, max: T) -> (bool, bool) {
    let mut pixels = samples.chunks_exact(channels);
    let Some(first) = pixels.next() else {
        return (false, false);
    };
    let alpha_used = alpha && first[channels - 1] < max;
    let mut content = false;
    let mut used = alpha_used;
    for p in pixels {
        content = content || p != first;
        used = used || (alpha && p[channels - 1] < max);
        if content && (used || !alpha) {
            break;
        }
    }
    (content, used)
}
