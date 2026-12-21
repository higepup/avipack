//! Texture assignment: which texture set and maps feed each material (doc/generation/textures.md, image gathering;
//! doc/config/textures.md, texture assignment).
//!
//! Pure functions over [`DerivedData`]; nothing is read from disk. Two parts:
//! - [`resolve_channel_roles`]: gives the raw Painter channel maps (`Channel_userN`, role none) a role from the
//!   channel's label or the project preset's file name, when that names one; the rest get a warning
//! - [`assign`]: matches materials to textures, in this order:
//!     1. the user's overrides from the config ([`TextureConfig::assignments`], confidence 1)
//!     2. the Unity project's material for this material (model remap, renderer slot, or same name): its
//!        textures are found among the inputs by file name (confidence 1); the set holding them fills the
//!        roles the Unity material leaves empty
//!     3. names: texture set name against the material name, then against the Unity material's name, then
//!        against the name of a mesh whose only material it is (see [`name_score`] for the confidence)
//!     4. loose files with a role fill roles still empty, by the same name rules
//!     5. word matching, for materials still without textures (and no override): the texture set or loose file
//!        that nothing else uses and shares the most words with a name of the material (see [`name_words`],
//!        [`word_score`]); low confidence and a `warn-assign-word-match` note
//!
//! Every material ends up with maps or a `warn-assign-material-no-textures` warning; every texture set, map and
//! file that no material uses ends up in a warning (unless an earlier step already warned about that file).
//!
//! [`apply`] runs [`assign`] and puts the result into the derived data, replacing an earlier result. The derive
//! step stores the automatic result (no overrides); the UI and the generation call [`apply`] / [`assign`] with
//! the user's config.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::config::TextureConfig;
use crate::derived::{
    DerivedData, MatchSource, MaterialAssignment, Severity, Subject, TextureMap, TextureRole,
    TextureSet, UnityMaterial, Warning,
};
use crate::textures::ingest::{folder_name, role_id};
use crate::textures::parse_name;

/// Fluent keys of the warnings (`locales/en/assign.ftl`).
pub mod codes {
    /// Every warning [`super::assign`] makes starts with this; [`super::apply`] replaces them.
    pub const PREFIX: &str = "warn-assign-";
    /// A material got no textures. Args: `material`.
    pub const MATERIAL_NO_TEXTURES: &str = "warn-assign-material-no-textures";
    /// Several texture sets match a material equally well. Args: `material`, `set` (used), `other`.
    pub const AMBIGUOUS: &str = "warn-assign-ambiguous";
    /// No material uses a texture set. Args: `set`.
    pub const SET_UNUSED: &str = "warn-assign-set-unused";
    /// A map of a used texture set is not used (another map has its role). Args: `file`, `set`, `role`.
    pub const MAP_UNUSED: &str = "warn-assign-map-unused";
    /// No material uses a loose texture file. Args: `file`.
    pub const FILE_UNUSED: &str = "warn-assign-file-unused";
    /// An override names a material the model does not have. Args: `material`.
    pub const OVERRIDE_UNKNOWN_MATERIAL: &str = "warn-assign-override-unknown-material";
    /// An override names a texture set that is not among the inputs. Args: `material`, `set`.
    pub const OVERRIDE_UNKNOWN_SET: &str = "warn-assign-override-unknown-set";
    /// An override names a file that is not among the texture inputs. Args: `material`, `file`, `role`.
    pub const OVERRIDE_UNKNOWN_FILE: &str = "warn-assign-override-unknown-file";
    /// A material got its textures only by shared words of the names. Args: `material`, `set` (a texture set or
    /// file name).
    pub const WORD_MATCH: &str = "warn-assign-word-match";
    /// A raw Painter channel whose meaning is not known (label / preset don't say). Args: `file`, `set`,
    /// `channel`, `label`.
    pub const CHANNEL_UNKNOWN: &str = "warn-texture-channel-unknown";
    /// A raw Painter channel names a role the set already has. Args: `file`, `set`, `channel`, `label`, `role`.
    pub const CHANNEL_DUPLICATE: &str = "warn-texture-channel-duplicate";

    /// Every key.
    pub const ALL: &[&str] = &[
        MATERIAL_NO_TEXTURES,
        AMBIGUOUS,
        WORD_MATCH,
        SET_UNUSED,
        MAP_UNUSED,
        FILE_UNUSED,
        OVERRIDE_UNKNOWN_MATERIAL,
        OVERRIDE_UNKNOWN_SET,
        OVERRIDE_UNKNOWN_FILE,
        CHANNEL_UNKNOWN,
        CHANNEL_DUPLICATE,
    ];
}

/// Lowest score a name match needs.
pub const MIN_SCORE: f32 = 0.45;
/// Confidence factor for a match through a mesh name.
const MESH_FACTOR: f32 = 0.8;
/// Confidence factor for a match through the Unity material's name.
const UNITY_NAME_FACTOR: f32 = 0.9;
/// Confidence factor when another texture set matched equally well.
const AMBIGUOUS_FACTOR: f32 = 0.75;

/// Lowest [`word_score`] (times the alias factor) a word match needs.
pub const MIN_WORD_SCORE: f32 = 0.4;
/// Confidence of a word match: `WORD_CONFIDENCE_BASE + WORD_CONFIDENCE_SPAN * score`, so always below
/// [`MIN_SCORE`] and any name match.
const WORD_CONFIDENCE_BASE: f32 = 0.2;
const WORD_CONFIDENCE_SPAN: f32 = 0.2;
/// Weight of a word that is only a prefix of the other (`jean` / `jeans`), against 1 for the same word.
const WORD_PREFIX_WEIGHT: f32 = 0.6;
/// Share of [`word_score`] from how many of the material's words are found; the rest from the candidate's.
const WORD_MATERIAL_SHARE: f32 = 0.75;

/// The result of [`assign`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Assignment {
    /// One per material of the model, in the model's order.
    pub assignments: Vec<MaterialAssignment>,
    /// `warn-assign-*` warnings.
    pub warnings: Vec<Warning>,
}

/// Runs [`assign`] with `config` and stores the result in `derived`, replacing earlier assignments and
/// `warn-assign-*` warnings.
pub fn apply(derived: &mut DerivedData, config: &TextureConfig) {
    derived
        .warnings
        .retain(|w| !w.code.starts_with(codes::PREFIX));
    let result = assign(derived, config);
    derived.assignments = result.assignments;
    derived.warnings.extend(result.warnings);
}

// ---------------------------------------------------------------- channel roles

/// Roles a raw Painter channel may get from its label or preset file name. Base colour and normal come from
/// Painter's own channels, an unknown mask stays unknown. Height is recognized and then left out
/// (`textures::drop_height_maps`).
const CHANNEL_ROLES: &[TextureRole] = &[
    TextureRole::Opacity,
    TextureRole::Metallic,
    TextureRole::Roughness,
    TextureRole::Smoothness,
    TextureRole::Emission,
    TextureRole::Occlusion,
    TextureRole::Height,
    TextureRole::OutlineMask,
    TextureRole::ShadowRampMask,
];

/// Gives the raw channel maps of Painter texture sets (role none, a `channel`) a role from the channel's user
/// label, else from the file name of a project-preset output map that holds only this channel (`L`, `RGB` or
/// `RGBA`; a channel packed with others into one file says nothing about itself). Maps that get none, or whose
/// role the set already has, get a warning. Maps that already have a role are left alone, so running it again
/// changes nothing.
pub fn resolve_channel_roles(sets: &mut [TextureSet]) -> Vec<Warning> {
    let mut warnings = Vec::new();
    for set in sets.iter_mut() {
        for i in 0..set.maps.len() {
            let map = &set.maps[i];
            // a single-colour channel gets a role too (it is used as that colour), but no warning when it has none
            if map.role.is_some() || map.channel.is_empty() {
                continue;
            }
            let channel = set.channels.iter().find(|c| c.name == map.channel);
            let label = channel.map(|c| c.label.clone()).unwrap_or_default();
            let from_label = role_of_name(&label);
            let from_preset = || {
                channel?
                    .preset_maps
                    .iter()
                    .filter(|p| matches!(p.dest_channels.as_str(), "L" | "RGB" | "RGBA"))
                    .find_map(|p| role_of_name(&preset_file_stem(&p.file_name)))
            };
            let role = from_label.or_else(from_preset);
            let mut args = vec![
                ("set", set.name.clone()),
                ("channel", map.channel.clone()),
                ("label", label),
            ];
            let path = map.image.path.clone();
            match role {
                Some(role) if set_has_role(set, role) => {
                    args.push(("role", role_id(role)));
                    warnings.push(texture_warning(
                        Severity::Info,
                        codes::CHANNEL_DUPLICATE,
                        &path,
                        args,
                    ));
                }
                Some(role) => set.maps[i].role = Some(role),
                None if !set.maps[i].image.has_content => {}
                None => warnings.push(texture_warning(
                    Severity::Warning,
                    codes::CHANNEL_UNKNOWN,
                    &path,
                    args,
                )),
            }
        }
    }
    warnings
}

fn set_has_role(set: &TextureSet, role: TextureRole) -> bool {
    set.maps
        .iter()
        .any(|m| m.role == Some(role) && m.image.usable(m.role))
}

/// A channel role from a label or file stem (`Outline Mask`, `ShadowRamp`), if it names one in
/// [`CHANNEL_ROLES`].
fn role_of_name(name: &str) -> Option<TextureRole> {
    if name.trim().is_empty() {
        return None;
    }
    parse_name(name.trim())
        .role
        .filter(|r| CHANNEL_ROLES.contains(r))
}

/// A preset file-name pattern without Painter's variables and folders: `Resonite/$textureSet_OutlineMask` ->
/// `OutlineMask`.
fn preset_file_stem(pattern: &str) -> String {
    let last = pattern.rsplit(['/', '\\']).next().unwrap_or(pattern);
    let mut out = String::new();
    let mut chars = last.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '$' {
            while chars.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
                chars.next();
            }
            out.push('_');
        } else {
            out.push(c);
        }
    }
    out.trim_matches(['_', '-', '.', ' ']).to_owned()
}

// ---------------------------------------------------------------- names

/// Words that only say "material" or "texture", dropped at the start of a name.
const PREFIX_WORDS: &[&str] = &["m", "mat", "mtl", "material", "t", "tex", "tx", "texture"];
/// Words that only say "material" or "texture", dropped at the end of a name.
const SUFFIX_WORDS: &[&str] = &[
    "mat",
    "mtl",
    "material",
    "tex",
    "texture",
    "textures",
    "set",
    "textureset",
    "ts",
];

/// The words of a name for comparing: split at anything not a letter or digit, at lower-to-upper case and at
/// letter/digit changes, lowercased; then words that only say "material" or "texture" dropped (`M_`, `Mat_`, `T_`, `_mat`, `_tex`, `_set`, ...) (numbers at the end are
/// set aside for that, `Body_mat.001` -> `body 001`). With `numbers` false the numbers at the end are left out
/// too (`body`). When dropping leaves nothing, the words before dropping are kept.
pub fn name_key(name: &str, numbers: bool) -> Vec<String> {
    let words = split_words(name);
    let digits = words
        .iter()
        .rev()
        .take_while(|w| w.chars().all(|c| c.is_ascii_digit()))
        .count();
    let (mut key, tail) = words.split_at(words.len() - digits);
    loop {
        let before = key.len();
        if let [rest @ .., last] = key
            && SUFFIX_WORDS.contains(&last.as_str())
        {
            key = rest;
        }
        if let [first, rest @ ..] = key
            && PREFIX_WORDS.contains(&first.as_str())
        {
            key = rest;
        }
        if key.len() == before {
            break;
        }
    }
    if key.is_empty() {
        return words;
    }
    let mut out = key.to_vec();
    if numbers {
        out.extend_from_slice(tail);
    }
    out
}

fn split_words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            prev = None;
            continue;
        }
        if let Some(p) = prev {
            let case_change = p.is_lowercase() && c.is_uppercase();
            let digit_change = p.is_ascii_digit() != c.is_ascii_digit();
            if (case_change || digit_change) && !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
        }
        cur.extend(c.to_lowercase());
        prev = Some(c);
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

/// How well two names match, 0-1, and whether it counts as the same name:
/// - same name: 1; same apart from case: 0.95 (both [`MatchSource::MaterialName`])
/// - same [`name_key`] (prefixes, suffixes, separators and case ignored): 0.85
/// - same apart from the numbers at the end too (`Body.001` / `Body`, `Outfit_1` / `Outfit_2`): 0.7
/// - one key is a run of the other's words (`Avatar_Body` / `Body`), the shorter at least 3 letters: 0.6
///
/// The last two are [`MatchSource::SimilarName`]; no match is 0 with [`MatchSource::None`].
pub fn name_score(a: &str, b: &str) -> (f32, MatchSource) {
    if a.is_empty() || b.is_empty() {
        return (0.0, MatchSource::None);
    }
    if a == b {
        return (1.0, MatchSource::MaterialName);
    }
    if a.to_lowercase() == b.to_lowercase() {
        return (0.95, MatchSource::MaterialName);
    }
    if name_key(a, true) == name_key(b, true) {
        return (0.85, MatchSource::SimilarName);
    }
    let (ka, kb) = (name_key(a, false), name_key(b, false));
    if ka == kb {
        return (0.7, MatchSource::SimilarName);
    }
    let (short, long) = if ka.len() <= kb.len() {
        (&ka, &kb)
    } else {
        (&kb, &ka)
    };
    let letters: usize = short.iter().map(|w| w.chars().count()).sum();
    if !short.is_empty() && letters >= 3 && long.windows(short.len()).any(|w| w == short.as_slice())
    {
        return (0.6, MatchSource::SimilarName);
    }
    (0.0, MatchSource::None)
}

// ---------------------------------------------------------------- words

/// Image file extensions dropped from the end of a name by [`name_words`].
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "tga", "tif", "tiff", "exr", "psd"];
/// Pieces of texture-slot names that [`name_words`] drops besides the file-name suffixes of ingest
/// (`Base Color`, `Ambient Occlusion`, `Normal_GL`, `Shadow_Ramp`, ...).
const SLOT_WORDS: &[&str] = &[
    "base", "ambient", "map", "gl", "dx", "opengl", "directx", "mixed", "shadow", "ramp", "main",
];

/// The words of a file, texture set, material or mesh name for word matching: split like [`name_key`] (at
/// spaces, `_ - . ( ) [ ]` and anything else not a letter or digit, at camelCase and letter/digit changes),
/// lowercased, with the image extension dropped, then without the words that name a texture slot (`basecolor`,
/// `albedo`, `normal`, `roughness`, `ao`, `mask`, ...; the slot comes from the suffix, not from here), words that
/// only say "material" or "texture" (`mat`, `tex`, `texture`, `set`, ...), numbers, single ASCII letters and
/// repeats. `Baggy_jeans_-_Black_-_Dragon.png` -> `baggy jeans black dragon`.
pub fn name_words(name: &str) -> Vec<String> {
    let name = match name.rsplit_once('.') {
        Some((stem, ext)) if IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) => stem,
        _ => name,
    };
    let mut out: Vec<String> = Vec::new();
    for w in split_words(name) {
        let noise = w.chars().all(|c| c.is_ascii_digit())
            || (w.len() == 1 && w.is_ascii())
            || PREFIX_WORDS.contains(&w.as_str())
            || SUFFIX_WORDS.contains(&w.as_str())
            || SLOT_WORDS.contains(&w.as_str())
            || super::names::SUFFIXES.iter().any(|(s, _)| *s == w);
        if !noise && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// How well one word matches a list: 1 for the same word, [`WORD_PREFIX_WEIGHT`] when one starts with the
/// other and the shorter has at least 3 letters (`jean` / `jeans`), else 0.
fn word_weight(word: &str, others: &[String]) -> f32 {
    others
        .iter()
        .map(|o| {
            if o == word {
                return 1.0;
            }
            let (short, long) = if o.len() < word.len() {
                (o.as_str(), word)
            } else {
                (word, o.as_str())
            };
            if short.chars().count() >= 3 && long.starts_with(short) {
                WORD_PREFIX_WEIGHT
            } else {
                0.0
            }
        })
        .fold(0.0, f32::max)
}

/// How many words two names share, 0-1: [`WORD_MATERIAL_SHARE`] of it from the share of `material`'s words
/// found in `candidate`, the rest from the share of `candidate`'s words found in `material` (so of two
/// candidates holding the material's words, the one with fewer other words wins). Words from [`name_words`],
/// compared by [`word_weight`]. `Jeans` / `Baggy_jeans_-_Black_-_Dragon.png`: 0.75 + 0.25 / 4 = 0.8125.
pub fn word_score(material: &str, candidate: &str) -> f32 {
    let (a, b) = (name_words(material), name_words(candidate));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let found_a: f32 = a.iter().map(|w| word_weight(w, &b)).sum();
    let found_b: f32 = b.iter().map(|w| word_weight(w, &a)).sum();
    WORD_MATERIAL_SHARE * found_a / a.len() as f32
        + (1.0 - WORD_MATERIAL_SHARE) * found_b / b.len() as f32
}

/// A name a material is known by, with the confidence factor and source of a match through it.
struct Alias<'a> {
    name: &'a str,
    factor: f32,
    /// Source for an exact-name match; a similar-name match is always [`MatchSource::SimilarName`] except for
    /// meshes.
    source: MatchSource,
}

fn alias_score(aliases: &[Alias], name: &str) -> (f32, MatchSource) {
    let mut best = (0.0, MatchSource::None);
    for a in aliases {
        let (score, how) = name_score(a.name, name);
        let score = score * a.factor;
        let how = match (a.source, how) {
            (_, MatchSource::None) => MatchSource::None,
            (MatchSource::MeshName, _) => MatchSource::MeshName,
            (MatchSource::MaterialName, how) => how,
            _ => MatchSource::SimilarName,
        };
        if score > best.0 {
            best = (score, how);
        }
    }
    best
}

// ---------------------------------------------------------------- unity

/// Unity material texture property -> role (Standard, Poiyomi, Xiexe names).
fn unity_role(property: &str) -> Option<TextureRole> {
    Some(match property {
        "_MainTex" | "_BaseMap" | "_BaseColorMap" => TextureRole::BaseColor,
        "_BumpMap" | "_NormalMap" => TextureRole::Normal,
        "_EmissionMap" => TextureRole::Emission,
        "_OcclusionMap" => TextureRole::Occlusion,
        "_MetallicGlossMap" => TextureRole::MetallicSmoothness,
        "_AlphaMask" => TextureRole::Opacity,
        "_OutlineMask" => TextureRole::OutlineMask,
        "_ShadowRampMask" => TextureRole::ShadowRampMask,
        _ => return None,
    })
}

/// The Unity project's material for a model material: the model's remap for it, else the material on a renderer
/// slot that holds it (renderer named like the mesh), else a project material of the same name.
pub(crate) fn unity_material<'a>(
    derived: &'a DerivedData,
    material: &str,
) -> Option<&'a UnityMaterial> {
    let avatar = derived.unity_project.as_ref()?.avatar.as_ref()?;
    let by_guid = |guid: &str| avatar.materials.iter().find(|m| m.guid == guid);
    if let Some(m) = avatar
        .model_remaps
        .iter()
        .filter(|r| r.source == material)
        .find_map(|r| by_guid(&r.material))
    {
        return Some(m);
    }
    let meshes = derived.model.iter().flat_map(|m| &m.meshes);
    for mesh in meshes {
        for (i, slot) in mesh.material_slots.iter().enumerate() {
            if slot.as_deref() != Some(material) {
                continue;
            }
            if let Some(m) = avatar
                .renderer_slots
                .iter()
                .filter(|s| s.renderer.as_deref() == Some(&mesh.name) && s.slot as usize == i)
                .find_map(|s| by_guid(&s.material))
            {
                return Some(m);
            }
        }
    }
    avatar
        .materials
        .iter()
        .find(|m| name_score(&m.name, material).0 >= 0.85)
}

fn file_stem(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- assignment

/// An image among the inputs: in a texture set (index) or a loose file.
struct Image<'a> {
    set: Option<usize>,
    path: &'a str,
    /// Used for its role ([`TextureImage::usable`]).
    usable: bool,
}

/// Matches every material of the model to textures. See the module documentation for the order.
pub fn assign(derived: &DerivedData, config: &TextureConfig) -> Assignment {
    let mut out = Assignment::default();
    let sets = &derived.texture_sets;
    let files = &derived.texture_files;
    let images: Vec<Image> = sets
        .iter()
        .enumerate()
        .flat_map(|(i, s)| {
            s.maps.iter().map(move |m| Image {
                set: Some(i),
                path: &m.image.path,
                usable: m.image.usable(m.role),
            })
        })
        .chain(files.iter().map(|f| Image {
            set: None,
            path: &f.image.path,
            usable: f.image.usable(f.role),
        }))
        .collect();

    let materials = material_names(derived);
    let file_names: Vec<String> = files
        .iter()
        .map(|f| loose_file_name(&f.image.path))
        .collect();

    let mut auto: Vec<MaterialAssignment> = Vec::new();
    for material in &materials {
        let unity = unity_material(derived, material);
        let mut a = unity
            .and_then(|u| from_unity(material, u, &images, sets))
            .unwrap_or_else(|| {
                by_name(
                    derived,
                    material,
                    unity.map(|u| u.name.as_str()),
                    &mut out.warnings,
                )
            });
        // loose files fill empty roles
        let aliases = aliases(derived, material, unity.map(|u| u.name.as_str()));
        for (f, name) in files.iter().zip(&file_names) {
            let Some(role) = f.role else { continue };
            if !f.image.usable(Some(role)) || a.maps.contains_key(&role) {
                continue;
            }
            let (score, how) = alias_score(&aliases, name);
            if score < MIN_SCORE || !best_material_for(derived, &materials, name, score) {
                continue;
            }
            a.maps.insert(role, f.image.path.clone());
            if a.matched_by == MatchSource::None {
                a.matched_by = how;
                a.confidence = score;
            }
        }
        auto.push(a);
    }

    // user overrides
    for (material, ov) in &config.assignments {
        let Some(a) = auto.iter_mut().find(|a| &a.material == material) else {
            out.warnings.push(warning(
                Severity::Warning,
                codes::OVERRIDE_UNKNOWN_MATERIAL,
                [("material", material.clone())],
                Some(Subject::Material {
                    name: material.clone(),
                }),
            ));
            continue;
        };
        if ov.none {
            *a = MaterialAssignment {
                material: material.clone(),
                texture_set: None,
                maps: BTreeMap::new(),
                matched_by: MatchSource::User,
                confidence: 1.0,
            };
            continue;
        }
        if !ov.texture_set.is_empty() {
            match sets.iter().find(|s| s.name == ov.texture_set) {
                Some(set) => {
                    a.texture_set = Some(set.name.clone());
                    a.maps = set_maps(set);
                    a.matched_by = MatchSource::User;
                    a.confidence = 1.0;
                }
                None => out.warnings.push(warning(
                    Severity::Warning,
                    codes::OVERRIDE_UNKNOWN_SET,
                    [
                        ("material", material.clone()),
                        ("set", ov.texture_set.clone()),
                    ],
                    Some(Subject::Material {
                        name: material.clone(),
                    }),
                )),
            }
        }
        for (role, path) in &ov.maps {
            if images.iter().any(|i| i.path == path) {
                a.maps.insert(*role, path.clone());
                a.matched_by = MatchSource::User;
                a.confidence = 1.0;
            } else {
                out.warnings.push(warning(
                    Severity::Warning,
                    codes::OVERRIDE_UNKNOWN_FILE,
                    [
                        ("material", material.clone()),
                        ("file", display_name(path)),
                        ("role", role_id(*role)),
                    ],
                    Some(Subject::Texture { path: path.clone() }),
                ));
            }
        }
    }

    // word matching for materials still without textures
    let taken: BTreeSet<String> = auto.iter().flat_map(|a| a.maps.values().cloned()).collect();
    for a in &mut auto {
        if !a.maps.is_empty() || a.matched_by == MatchSource::User {
            continue;
        }
        let unity = unity_material(derived, &a.material).map(|u| u.name.as_str());
        let aliases = aliases(derived, &a.material, unity);
        if let Some(found) = by_words(derived, &aliases, &taken, &mut out.warnings) {
            *a = found;
        }
    }

    // materials without textures
    let any_textures = images.iter().any(|i| i.usable);
    for a in &mut auto {
        if a.maps.is_empty() && a.matched_by != MatchSource::User {
            a.texture_set = None;
            a.matched_by = MatchSource::None;
            a.confidence = 0.0;
            out.warnings.push(warning(
                if any_textures {
                    Severity::Warning
                } else {
                    Severity::Info
                },
                codes::MATERIAL_NO_TEXTURES,
                [("material", a.material.clone())],
                Some(Subject::Material {
                    name: a.material.clone(),
                }),
            ));
        }
    }

    unused_warnings(derived, &auto, &mut out.warnings);
    out.assignments = auto;
    out
}

/// Materials of the model in order: the material list, then any slot material missing from it.
fn material_names(derived: &DerivedData) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if let Some(model) = &derived.model {
        let slots = model
            .meshes
            .iter()
            .flat_map(|m| m.material_slots.iter().flatten());
        for name in model.materials.iter().map(|m| &m.name).chain(slots) {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
    }
    names
}

/// The name a loose file is matched by: its name without the role suffix (the folder name when that leaves
/// nothing).
fn loose_file_name(path: &str) -> String {
    let p = Path::new(path);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = parse_name(&stem).set_name;
    if name.is_empty() {
        folder_name(p)
    } else {
        name
    }
}

/// The names a material is known by: its own, the Unity material's, and meshes whose only material it is.
fn aliases<'a>(
    derived: &'a DerivedData,
    material: &'a str,
    unity: Option<&'a str>,
) -> Vec<Alias<'a>> {
    let mut out = vec![Alias {
        name: material,
        factor: 1.0,
        source: MatchSource::MaterialName,
    }];
    if let Some(u) = unity.filter(|u| *u != material) {
        out.push(Alias {
            name: u,
            factor: UNITY_NAME_FACTOR,
            source: MatchSource::SimilarName,
        });
    }
    for mesh in derived.model.iter().flat_map(|m| &m.meshes) {
        let used: BTreeSet<&str> = mesh
            .material_slots
            .iter()
            .flatten()
            .map(String::as_str)
            .collect();
        if used.len() == 1 && used.contains(material) {
            out.push(Alias {
                name: &mesh.name,
                factor: MESH_FACTOR,
                source: MatchSource::MeshName,
            });
        }
    }
    out
}

/// Whether no other material matches `name` better than `score` (a file goes to the best material, or to all
/// that tie).
fn best_material_for(derived: &DerivedData, materials: &[String], name: &str, score: f32) -> bool {
    materials.iter().all(|m| {
        let unity = unity_material(derived, m).map(|u| u.name.as_str());
        alias_score(&aliases(derived, m, unity), name).0 <= score + 1e-6
    })
}

/// Role -> path of a set's maps that have a role and content (the first map of each role).
fn set_maps(set: &TextureSet) -> BTreeMap<TextureRole, String> {
    let mut maps = BTreeMap::new();
    for m in &set.maps {
        if let (Some(role), true) = (m.role, m.image.usable(m.role)) {
            maps.entry(role).or_insert_with(|| m.image.path.clone());
        }
    }
    maps
}

/// The assignment from the Unity project's material, when at least one of its textures is among the inputs.
fn from_unity(
    material: &str,
    unity: &UnityMaterial,
    images: &[Image],
    sets: &[TextureSet],
) -> Option<MaterialAssignment> {
    let mut maps = BTreeMap::new();
    let mut found_sets: Vec<(usize, TextureRole)> = Vec::new();
    for (property, tex) in &unity.textures {
        let (Some(role), Some(path)) = (unity_role(property), &tex.path) else {
            continue;
        };
        let stem = file_stem(path);
        let Some(img) = images
            .iter()
            .find(|i| i.usable && file_stem(i.path) == stem)
        else {
            continue;
        };
        maps.insert(role, img.path.to_owned());
        if let Some(s) = img.set {
            found_sets.push((s, role));
        }
    }
    if maps.is_empty() {
        return None;
    }
    // the set of the base colour map, else the one holding most of the found maps
    let set = found_sets
        .iter()
        .find(|(_, r)| *r == TextureRole::BaseColor)
        .map(|(s, _)| *s)
        .or_else(|| {
            let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
            for (s, _) in &found_sets {
                *counts.entry(*s).or_default() += 1;
            }
            counts
                .into_iter()
                .max_by_key(|(s, n)| (*n, std::cmp::Reverse(*s)))
                .map(|(s, _)| s)
        });
    if let Some(s) = set {
        for (role, path) in set_maps(&sets[s]) {
            maps.entry(role).or_insert(path);
        }
    }
    Some(MaterialAssignment {
        material: material.to_owned(),
        texture_set: set.map(|s| sets[s].name.clone()),
        maps,
        matched_by: MatchSource::UnityProject,
        confidence: 1.0,
    })
}

/// The best texture set by name.
fn by_name(
    derived: &DerivedData,
    material: &str,
    unity_name: Option<&str>,
    warnings: &mut Vec<Warning>,
) -> MaterialAssignment {
    let aliases = aliases(derived, material, unity_name);
    let mut ranked: Vec<(f32, MatchSource, usize, usize)> = derived
        .texture_sets
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let maps = set_maps(s).len();
            if maps == 0 {
                return None;
            }
            let (score, how) = alias_score(&aliases, &s.name);
            (score >= MIN_SCORE).then_some((score, how, maps, i))
        })
        .collect();
    // best score, then most maps, then input order
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.2.cmp(&a.2)).then(a.3.cmp(&b.3)));
    let Some(&(mut score, how, _, best)) = ranked.first() else {
        return MaterialAssignment {
            material: material.to_owned(),
            texture_set: None,
            maps: BTreeMap::new(),
            matched_by: MatchSource::None,
            confidence: 0.0,
        };
    };
    let set = &derived.texture_sets[best];
    if let Some(&(_, _, _, other)) = ranked.get(1).filter(|r| (r.0 - score).abs() < 1e-6) {
        score *= AMBIGUOUS_FACTOR;
        warnings.push(warning(
            Severity::Info,
            codes::AMBIGUOUS,
            [
                ("material", material.to_owned()),
                ("set", set.name.clone()),
                ("other", derived.texture_sets[other].name.clone()),
            ],
            Some(Subject::Material {
                name: material.to_owned(),
            }),
        ));
    }
    MaterialAssignment {
        material: material.to_owned(),
        texture_set: Some(set.name.clone()),
        maps: set_maps(set),
        matched_by: how,
        confidence: score,
    }
}

/// A texture set or loose file a word match may pick.
struct WordCandidate {
    score: f32,
    /// Shown in warnings: the set name or the file name.
    label: String,
    texture_set: Option<String>,
    maps: BTreeMap<TextureRole, String>,
}

/// The texture set or loose file sharing the most words with a name of the material (at least
/// [`MIN_WORD_SCORE`]), among those no other match uses (`taken` paths). A loose file without a role is taken as
/// the base colour. Ties: more maps, then input order (sets first), and `warn-assign-ambiguous`. Adds a
/// `warn-assign-word-match` note for the match.
fn by_words(
    derived: &DerivedData,
    aliases: &[Alias],
    taken: &BTreeSet<String>,
    warnings: &mut Vec<Warning>,
) -> Option<MaterialAssignment> {
    let material = aliases.first()?.name;
    let best_alias = |name: &str| {
        aliases
            .iter()
            .map(|a| word_score(a.name, name) * a.factor)
            .fold(0.0, f32::max)
    };
    let free = |maps: &BTreeMap<TextureRole, String>| {
        !maps.is_empty() && maps.values().all(|p| !taken.contains(p))
    };
    let mut ranked: Vec<WordCandidate> = Vec::new();
    for set in &derived.texture_sets {
        let maps = set_maps(set);
        if free(&maps) {
            ranked.push(WordCandidate {
                score: best_alias(&set.name),
                label: set.name.clone(),
                texture_set: Some(set.name.clone()),
                maps,
            });
        }
    }
    for f in &derived.texture_files {
        let role = f.role.unwrap_or(TextureRole::BaseColor);
        if !f.image.usable(Some(role)) {
            continue;
        }
        let maps = BTreeMap::from([(role, f.image.path.clone())]);
        if free(&maps) {
            let label = display_name(&f.image.path);
            ranked.push(WordCandidate {
                score: best_alias(&label),
                label,
                texture_set: None,
                maps,
            });
        }
    }
    ranked.retain(|c| c.score >= MIN_WORD_SCORE);
    // a stable sort: input order among equals
    ranked.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(b.maps.len().cmp(&a.maps.len()))
    });
    let mut ranked = ranked.into_iter();
    let best = ranked.next()?;
    let mut confidence = WORD_CONFIDENCE_BASE + WORD_CONFIDENCE_SPAN * best.score.min(1.0);
    if let Some(other) = ranked
        .next()
        .filter(|o| (o.score - best.score).abs() < 1e-6)
    {
        confidence *= AMBIGUOUS_FACTOR;
        warnings.push(warning(
            Severity::Info,
            codes::AMBIGUOUS,
            [
                ("material", material.to_owned()),
                ("set", best.label.clone()),
                ("other", other.label),
            ],
            Some(Subject::Material {
                name: material.to_owned(),
            }),
        ));
    }
    warnings.push(warning(
        Severity::Info,
        codes::WORD_MATCH,
        [
            ("material", material.to_owned()),
            ("set", best.label.clone()),
        ],
        Some(Subject::Material {
            name: material.to_owned(),
        }),
    ));
    Some(MaterialAssignment {
        material: material.to_owned(),
        texture_set: best.texture_set,
        maps: best.maps,
        matched_by: MatchSource::WordMatch,
        confidence,
    })
}

/// Warnings for every set, map and file no material uses, unless an earlier step (ingest, Painter, channel
/// roles) already warned about that file.
fn unused_warnings(
    derived: &DerivedData,
    used: &[MaterialAssignment],
    warnings: &mut Vec<Warning>,
) {
    let used: BTreeSet<&str> = used
        .iter()
        .flat_map(|a| a.maps.values().map(String::as_str))
        .collect();
    let warned: BTreeSet<&str> = derived
        .warnings
        .iter()
        .filter(|w| !w.code.starts_with(codes::PREFIX))
        .filter_map(|w| match &w.subject {
            Some(Subject::Texture { path }) => Some(path.as_str()),
            _ => None,
        })
        .collect();
    for set in &derived.texture_sets {
        let content: Vec<&TextureMap> =
            set.maps.iter().filter(|m| m.image.usable(m.role)).collect();
        if content.is_empty() {
            continue;
        }
        if !content.iter().any(|m| used.contains(m.image.path.as_str())) {
            warnings.push(warning(
                Severity::Warning,
                codes::SET_UNUSED,
                [("set", set.name.clone())],
                Some(Subject::TextureSet {
                    name: set.name.clone(),
                }),
            ));
            continue;
        }
        for m in content {
            let path = m.image.path.as_str();
            if used.contains(path) || warned.contains(path) {
                continue;
            }
            let role = m.role.map(role_id).unwrap_or_default();
            warnings.push(texture_warning(
                Severity::Info,
                codes::MAP_UNUSED,
                path,
                vec![("set", set.name.clone()), ("role", role)],
            ));
        }
    }
    for f in &derived.texture_files {
        let path = f.image.path.as_str();
        if used.contains(path) || warned.contains(path) {
            continue;
        }
        warnings.push(texture_warning(
            Severity::Warning,
            codes::FILE_UNUSED,
            path,
            Vec::new(),
        ));
    }
}

fn display_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

fn warning<const N: usize>(
    severity: Severity,
    code: &str,
    args: [(&str, String); N],
    subject: Option<Subject>,
) -> Warning {
    Warning {
        severity,
        code: code.to_owned(),
        args: args.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        subject,
    }
}

/// A warning about one image, with its `file` name.
fn texture_warning(
    severity: Severity,
    code: &str,
    path: &str,
    extra: Vec<(&str, String)>,
) -> Warning {
    let mut args: BTreeMap<String, String> =
        BTreeMap::from([("file".to_owned(), display_name(path))]);
    args.extend(extra.into_iter().map(|(k, v)| (k.to_owned(), v)));
    Warning {
        severity,
        code: code.to_owned(),
        args,
        subject: Some(Subject::Texture {
            path: path.to_owned(),
        }),
    }
}
