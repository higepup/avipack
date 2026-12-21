//! The flattened composite image of a Photoshop `.psd` file. Layers are not read (doc/config/textures.md, textures).
//!
//! Supports grayscale and RGB at 8, 16 and 32 bits per channel, raw or RLE (PackBits) compressed: what
//! Photoshop writes when "maximize compatibility" is on (the default). A fourth (RGB) or second (gray)
//! channel is read as alpha. PSB (large documents), bitmap, indexed, CMYK and Lab files are refused.

use image::{DynamicImage, ImageBuffer, Luma, LumaA, Rgb, Rgba};

/// Why a PSD could not be read.
#[derive(Debug, thiserror::Error)]
pub enum PsdError {
    /// Not a PSD file or cut short.
    #[error("not a valid PSD file")]
    Invalid,
    /// A valid PSD this reader does not handle.
    #[error("unsupported PSD: {0}")]
    Unsupported(&'static str),
}

/// The largest side Photoshop allows in a PSD.
const MAX_SIDE: u32 = 30_000;

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], PsdError> {
        let end = self.pos.checked_add(n).ok_or(PsdError::Invalid)?;
        let s = self.data.get(self.pos..end).ok_or(PsdError::Invalid)?;
        self.pos = end;
        Ok(s)
    }
    fn u16(&mut self) -> Result<u16, PsdError> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, PsdError> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn skip_section(&mut self) -> Result<(), PsdError> {
        let len = self.u32()? as usize;
        self.take(len).map(|_| ())
    }
}

/// Decode the composite image. Returns the image and the source bits per channel.
pub fn decode(data: &[u8]) -> Result<(DynamicImage, u8), PsdError> {
    let mut r = Reader { data, pos: 0 };
    if r.take(4)? != b"8BPS" {
        return Err(PsdError::Invalid);
    }
    match r.u16()? {
        1 => {}
        2 => return Err(PsdError::Unsupported("PSB")),
        _ => return Err(PsdError::Invalid),
    }
    r.take(6)?;
    let channels = r.u16()? as usize;
    let height = r.u32()?;
    let width = r.u32()?;
    let depth = r.u16()?;
    let mode = r.u16()?;
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE || channels == 0 {
        return Err(PsdError::Invalid);
    }
    let colors = match mode {
        1 => 1,
        3 => 3,
        _ => return Err(PsdError::Unsupported("colour mode")),
    };
    if channels < colors {
        return Err(PsdError::Invalid);
    }
    let bytes = match depth {
        8 => 1,
        16 => 2,
        32 => 4,
        _ => return Err(PsdError::Unsupported("bit depth")),
    };
    r.skip_section()?; // colour mode data
    r.skip_section()?; // image resources
    r.skip_section()?; // layer and mask information

    let alpha = channels > colors;
    let used = colors + usize::from(alpha);
    let (w, h) = (width as usize, height as usize);
    let row = w * bytes;
    let plane = row * h;
    let mut planes = vec![0u8; plane * used];
    match r.u16()? {
        0 => {
            for c in 0..used {
                planes[c * plane..(c + 1) * plane].copy_from_slice(r.take(plane)?);
            }
        }
        1 => {
            let mut counts = Vec::with_capacity(channels * h);
            for _ in 0..channels * h {
                counts.push(r.u16()? as usize);
            }
            for c in 0..used {
                for y in 0..h {
                    let packed = r.take(counts[c * h + y])?;
                    let start = c * plane + y * row;
                    unpack_bits(packed, &mut planes[start..start + row])?;
                }
            }
        }
        _ => return Err(PsdError::Unsupported("compression")),
    }

    // planar -> interleaved; gray is expanded to RGB only for 32-bit (image has no float gray type)
    let sample = |c: usize, i: usize| -> &[u8] {
        let at = c * plane + i * bytes;
        &planes[at..at + bytes]
    };
    let pixels = w * h;
    let image = match bytes {
        1 => {
            let v: Vec<u8> = (0..pixels)
                .flat_map(|i| (0..used).map(move |c| (c, i)))
                .map(|(c, i)| sample(c, i)[0])
                .collect();
            match (colors, alpha) {
                (1, false) => DynamicImage::ImageLuma8(buf::<Luma<u8>>(width, height, v)?),
                (1, true) => DynamicImage::ImageLumaA8(buf::<LumaA<u8>>(width, height, v)?),
                (_, false) => DynamicImage::ImageRgb8(buf::<Rgb<u8>>(width, height, v)?),
                (_, true) => DynamicImage::ImageRgba8(buf::<Rgba<u8>>(width, height, v)?),
            }
        }
        2 => {
            let v: Vec<u16> = (0..pixels)
                .flat_map(|i| (0..used).map(move |c| (c, i)))
                .map(|(c, i)| {
                    let s = sample(c, i);
                    u16::from_be_bytes([s[0], s[1]])
                })
                .collect();
            match (colors, alpha) {
                (1, false) => DynamicImage::ImageLuma16(buf::<Luma<u16>>(width, height, v)?),
                (1, true) => DynamicImage::ImageLumaA16(buf::<LumaA<u16>>(width, height, v)?),
                (_, false) => DynamicImage::ImageRgb16(buf::<Rgb<u16>>(width, height, v)?),
                (_, true) => DynamicImage::ImageRgba16(buf::<Rgba<u16>>(width, height, v)?),
            }
        }
        _ => {
            let out = if alpha { 4 } else { 3 };
            let mut v: Vec<f32> = Vec::with_capacity(pixels * out);
            for i in 0..pixels {
                let f = |c: usize| {
                    let s = sample(c, i);
                    f32::from_be_bytes([s[0], s[1], s[2], s[3]])
                };
                for c in 0..3 {
                    v.push(f(if colors == 1 { 0 } else { c }));
                }
                if alpha {
                    v.push(f(colors));
                }
            }
            if alpha {
                DynamicImage::ImageRgba32F(buf::<Rgba<f32>>(width, height, v)?)
            } else {
                DynamicImage::ImageRgb32F(buf::<Rgb<f32>>(width, height, v)?)
            }
        }
    };
    Ok((image, depth as u8))
}

type Buf<P> = ImageBuffer<P, Vec<<P as image::Pixel>::Subpixel>>;

fn buf<P: image::Pixel>(w: u32, h: u32, v: Vec<P::Subpixel>) -> Result<Buf<P>, PsdError> {
    ImageBuffer::from_raw(w, h, v).ok_or(PsdError::Invalid)
}

/// PackBits: a header byte n, then n+1 literal bytes (n < 128) or one byte repeated 257-n times (n > 128).
fn unpack_bits(mut packed: &[u8], out: &mut [u8]) -> Result<(), PsdError> {
    let mut o = 0;
    while o < out.len() {
        let (&n, rest) = packed.split_first().ok_or(PsdError::Invalid)?;
        packed = rest;
        match n {
            0..=127 => {
                let len = n as usize + 1;
                let lit = packed.get(..len).ok_or(PsdError::Invalid)?;
                out.get_mut(o..o + len)
                    .ok_or(PsdError::Invalid)?
                    .copy_from_slice(lit);
                packed = &packed[len..];
                o += len;
            }
            128 => {}
            _ => {
                let len = 257 - n as usize;
                let (&b, rest) = packed.split_first().ok_or(PsdError::Invalid)?;
                packed = rest;
                out.get_mut(o..o + len).ok_or(PsdError::Invalid)?.fill(b);
                o += len;
            }
        }
    }
    Ok(())
}
