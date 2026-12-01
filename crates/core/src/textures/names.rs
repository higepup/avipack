//! Texture role and texture-set name from a file name.
//!
//! The stem is split into words at `_`, `-`, `.` and spaces. The last one to three words, joined and lowercased,
//! are looked up in [`SUFFIXES`] (longest first), so `Body_BaseColor`, `body-base_color` and `Body Base Color`
//! all give the base colour. Trailing numbers and sizes (`1001`, `01`, `2k`, `4096`) are skipped for the lookup.
//! What is left before the suffix is the texture-set name (`T_Body_Normal` -> `T_Body`).

use crate::derived::TextureRole::{self, *};

/// Lowercased, separator-free suffix -> role. Single letters only where they are an established convention.
pub(crate) const SUFFIXES: &[(&str, TextureRole)] = &[
    // base colour
    ("basecolor", BaseColor),
    ("basecolour", BaseColor),
    ("basemap", BaseColor),
    ("albedo", BaseColor),
    ("albedotransparency", BaseColor),
    ("albedoalpha", BaseColor),
    ("diffuse", BaseColor),
    ("diff", BaseColor),
    ("color", BaseColor),
    ("colour", BaseColor),
    ("col", BaseColor),
    ("maintex", BaseColor),
    ("maintexture", BaseColor),
    ("d", BaseColor),
    // opacity
    ("opacity", Opacity),
    ("alpha", Opacity),
    ("transparency", Opacity),
    // normal (OpenGL unless marked DirectX)
    ("normal", Normal),
    ("normals", Normal),
    ("normalmap", Normal),
    ("normalgl", Normal),
    ("normalopengl", Normal),
    ("nrm", Normal),
    ("nor", Normal),
    ("norm", Normal),
    ("n", Normal),
    ("normaldx", NormalDirectX),
    ("normaldirectx", NormalDirectX),
    ("nrmdx", NormalDirectX),
    ("ndx", NormalDirectX),
    // metallic / roughness / smoothness
    ("metallic", Metallic),
    ("metalness", Metallic),
    ("metal", Metallic),
    ("roughness", Roughness),
    ("rough", Roughness),
    ("smoothness", Smoothness),
    ("smooth", Smoothness),
    ("glossiness", Smoothness),
    ("gloss", Smoothness),
    ("metallicsmoothness", MetallicSmoothness),
    ("metallicsmooth", MetallicSmoothness),
    ("metalsmoothness", MetallicSmoothness),
    ("metallicgloss", MetallicSmoothness),
    ("metallicglossmap", MetallicSmoothness),
    ("xiexemetallicgloss", MetallicSmoothness),
    // emission
    ("emission", Emission),
    ("emissionmap", Emission),
    ("emissive", Emission),
    ("emit", Emission),
    ("glow", Emission),
    ("e", Emission),
    // occlusion
    ("occlusion", Occlusion),
    ("ambientocclusion", Occlusion),
    ("ao", Occlusion),
    ("mixedao", Occlusion),
    ("aomixed", Occlusion),
    // height
    ("height", Height),
    ("heightmap", Height),
    ("displacement", Height),
    ("disp", Height),
    ("bump", Height),
    // toon masks
    ("outlinemask", OutlineMask),
    ("outline", OutlineMask),
    ("shadowrampmask", ShadowRampMask),
    ("shadowramp", ShadowRampMask),
    // masks of unknown meaning
    ("mask", Mask),
    ("masks", Mask),
    ("maskmap", Mask),
    ("poiyomimasks", Mask),
];

/// What a file name says about a texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameInfo {
    /// Role from the suffix; none when no known suffix was found.
    pub role: Option<TextureRole>,
    /// The name without the suffix. The whole stem when no suffix was found; empty when the stem is only a
    /// suffix (`Normal.png`), the caller then uses the folder name.
    pub set_name: String,
}

/// Parse a file stem (the file name without its extension).
pub fn parse_name(stem: &str) -> NameInfo {
    // (word, separator before it)
    let mut words: Vec<(&str, &str)> = Vec::new();
    let mut start = 0;
    let mut sep_start = 0;
    for (i, c) in stem.char_indices() {
        if matches!(c, '_' | '-' | '.' | ' ') {
            if start < i {
                words.push((&stem[start..i], &stem[sep_start..start]));
                sep_start = i;
            }
            start = i + c.len_utf8();
        }
    }
    if start < stem.len() {
        words.push((&stem[start..], &stem[sep_start..start]));
    }

    let mut end = words.len();
    while end > 1 && is_noise(words[end - 1].0) {
        end -= 1;
    }
    for k in (1..=end.min(3)).rev() {
        let key: String = words[end - k..end]
            .iter()
            .map(|(w, _)| w.to_lowercase())
            .collect();
        if let Some((_, role)) = SUFFIXES.iter().find(|(s, _)| *s == key) {
            let mut set_name = String::new();
            for (i, (w, sep)) in words[..end - k].iter().enumerate() {
                if i > 0 {
                    set_name.push_str(sep);
                }
                set_name.push_str(w);
            }
            return NameInfo {
                role: Some(*role),
                set_name,
            };
        }
    }
    NameInfo {
        role: None,
        set_name: stem.to_owned(),
    }
}

/// A trailing word that says nothing about the role: a number (UDIM tile, version) or a size (`2k`, `4K`).
fn is_noise(word: &str) -> bool {
    let digits = word.strip_suffix(['k', 'K']).unwrap_or(word);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}
