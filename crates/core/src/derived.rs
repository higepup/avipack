//! What was derived from the inputs (`derived.json` in the project's data folder, see doc/storage.md).
//!
//! Written by the app (Blender derive, Painter export, texture ingest, texture assignment), never by the
//! user; rebuilt when an input changes. The user's decisions live in [`crate::config`].
//!
//! Unknown fields are ignored when reading, so a part filled by a newer task doesn't break older readers.
//! The JSON schema is generated from these types into `schema/derived.schema.json`.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::versioned::{self, FormatError};

/// Current `formatVersion` of `derived.json`.
pub const FORMAT_VERSION: u32 = 1;

/// The whole `derived.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct DerivedData {
    /// File format version, for migrations.
    pub format_version: u32,
    /// Read from the model input through Blender; none until it has been derived.
    pub model: Option<ModelData>,
    /// Texture sets: one per Painter texture set, or a group of loose files that share a name.
    pub texture_sets: Vec<TextureSet>,
    /// Loose texture files that could not be grouped into a texture set.
    pub texture_files: Vec<TextureFile>,
    /// Which textures feed which material.
    pub assignments: Vec<MaterialAssignment>,
    /// Everything the UI should point out: unassigned textures, unknown files, dropped features.
    pub warnings: Vec<Warning>,
}

impl Default for DerivedData {
    fn default() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            model: None,
            texture_sets: Vec::new(),
            texture_files: Vec::new(),
            assignments: Vec::new(),
            warnings: Vec::new(),
        }
    }
}

impl DerivedData {
    /// Read `derived.json`, refusing files from a newer app.
    pub fn from_json(json: &str) -> Result<Self, FormatError> {
        versioned::from_json(json, FORMAT_VERSION)
    }

    /// Write `derived.json` (pretty-printed).
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("derived data always serializes")
    }
}

// ---------------------------------------------------------------- model

/// Kind of model input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ModelKind {
    /// `.blend`
    Blend,
    /// `.fbx`
    Fbx,
    /// `.gltf`
    Gltf,
    /// `.glb`
    Glb,
}

/// Everything read from the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModelData {
    /// Kind of model input.
    pub kind: ModelKind,
    /// The main armature; none for a model without one.
    #[serde(default)]
    pub armature: Option<Armature>,
    /// Meshes picked for export (deformed by or parented to the main armature, hidden ones included), in
    /// the model's object order.
    #[serde(default)]
    pub meshes: Vec<Mesh>,
    /// Materials used by the meshes, each once.
    #[serde(default)]
    pub materials: Vec<Material>,
    /// Objects not picked for export, and why (shown in the UI).
    #[serde(default)]
    pub skipped_objects: Vec<SkippedObject>,
}

/// An armature and its bones.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Armature {
    /// Object name.
    pub name: String,
    /// Bones, parents before children (Blender's order).
    pub bones: Vec<Bone>,
}

/// One bone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Bone {
    /// Bone name.
    pub name: String,
    /// Parent bone; none for a root bone.
    #[serde(default)]
    pub parent: Option<String>,
    /// Head position in metres, armature space after normalisation (x, y, z; Blender axes, Z up).
    #[serde(default)]
    pub head: [f32; 3],
}

/// One mesh object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Mesh {
    /// Object name.
    pub name: String,
    /// Parent object, if any.
    #[serde(default)]
    pub parent: Option<String>,
    /// Hidden in the source (still exported: hidden outfit parts become toggles).
    #[serde(default)]
    pub hidden: bool,
    /// Material per slot, in slot order; none for an empty slot.
    #[serde(default)]
    pub material_slots: Vec<Option<String>>,
    /// Shape keys in order, without the basis.
    #[serde(default)]
    pub shape_keys: Vec<ShapeKey>,
    /// UV layer names in order. glTF stores no names, so they are the importer's (`UVMap`, `UVMap.001`, ...)
    /// and must be matched by order.
    #[serde(default)]
    pub uv_layers: Vec<String>,
    /// Vertex count (glTF splits vertices at seams, compare triangles instead).
    #[serde(default)]
    pub vertices: u32,
    /// Triangle count after triangulation.
    #[serde(default)]
    pub triangles: u32,
}

/// One shape key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShapeKey {
    /// Key name.
    pub name: String,
    /// Blender section separator key (`-----` name); groups the menu, never a toggle itself.
    #[serde(default)]
    pub separator: bool,
    /// Section the key sits in (the last separator above it, without the dashes); none before the first.
    #[serde(default)]
    pub section: Option<String>,
    /// Whether the key moves any vertex. Resonite drops keys that don't on import.
    #[serde(default)]
    pub moves_vertices: bool,
}

/// One material.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    /// Material name.
    pub name: String,
    /// No backface culling.
    #[serde(default)]
    pub double_sided: bool,
    /// Blender render / blend method.
    #[serde(default)]
    pub render_method: RenderMethod,
}

/// Blender's surface render method (4.2+) or legacy blend method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum RenderMethod {
    /// 4.2+ `DITHERED` (opaque or cutout).
    Dithered,
    /// 4.2+ `BLENDED` (transparent).
    Blended,
    /// Legacy `OPAQUE`.
    Opaque,
    /// Legacy `CLIP` (cutout).
    Clip,
    /// Legacy `HASHED`.
    Hashed,
    /// Legacy `BLEND` (transparent).
    Blend,
    /// Not known (FBX/glTF without the information, or a value this app doesn't know).
    #[default]
    #[serde(other)]
    Unknown,
}

/// An object that is not exported.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkippedObject {
    /// Object name.
    pub name: String,
    /// Why it is skipped.
    pub reason: SkipReason,
}

/// Why an object is not exported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum SkipReason {
    /// A mesh not deformed by or parented to the main armature.
    UnrelatedMesh,
    /// An armature other than the main one.
    OtherArmature,
    /// A widget / bone-shape object or importer helper (glTF `Icosphere` in `glTF_not_exported`).
    Helper,
    /// Camera, light, empty without children, or another non-mesh type.
    NotExportable,
}

// ---------------------------------------------------------------- textures

/// What a texture map is for.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum TextureRole {
    /// Base colour / albedo (RGB, alpha may hold opacity).
    BaseColor,
    /// Opacity alone.
    Opacity,
    /// Normal map (OpenGL convention).
    Normal,
    /// Normal map in DirectX convention (green flipped on output).
    NormalDirectX,
    /// Metallic alone.
    Metallic,
    /// Roughness alone.
    Roughness,
    /// Smoothness / glossiness alone.
    Smoothness,
    /// Unity-style packed map: R metallic, A smoothness.
    MetallicSmoothness,
    /// Emission colour.
    Emission,
    /// Ambient occlusion.
    Occlusion,
    /// Height.
    Height,
    /// Outline mask (Poiyomi outline, Xiexe `OutlineMask`).
    OutlineMask,
    /// Shadow ramp mask (Xiexe `ShadowRampMask`).
    ShadowRampMask,
    /// A mask whose meaning is not known; listed in the UI.
    Mask,
}

/// Colour space of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ColorSpace {
    /// sRGB (colour maps).
    #[default]
    Srgb,
    /// Linear (data maps, normals).
    Linear,
}

/// Image file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum ImageFormat {
    Png,
    Jpg,
    Tga,
    Tiff,
    Exr,
    Psd,
}

/// One image file and what was read from its pixels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TextureImage {
    /// Absolute path (the user's file, or the Painter export in the cache).
    pub path: String,
    /// File format.
    pub format: ImageFormat,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Bits per channel of the source (8, 16, 32).
    pub bit_depth: u8,
    /// Colour space.
    #[serde(default)]
    pub color_space: ColorSpace,
    /// Not a single colour. Maps without content are not assigned anywhere.
    pub has_content: bool,
    /// Has an alpha channel with values below 1 (-> cutout material for a base colour map).
    #[serde(default)]
    pub alpha_used: bool,
    /// EXR/HDR values above 1 that will be clipped (mostly emission).
    #[serde(default)]
    pub values_above_one: bool,
}

/// Where a texture set came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TextureSetSource {
    /// A Painter project's texture set.
    Painter {
        /// The user's `.spp` (the copy in the cache is what Painter opened).
        spp: String,
    },
    /// Loose files grouped by a shared name.
    Files,
}

/// A Painter texture set or a group of loose files with a shared name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TextureSet {
    /// Texture set name (Painter's name, or the file names' shared part).
    pub name: String,
    /// Where it came from.
    pub source: TextureSetSource,
    /// Painter resolution in pixels (0 for loose files).
    #[serde(default)]
    pub resolution: u32,
    /// Painter channels of the set's stack.
    #[serde(default)]
    pub channels: Vec<PainterChannel>,
    /// The maps of the set.
    #[serde(default)]
    pub maps: Vec<TextureMap>,
}

/// One channel of a Painter stack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PainterChannel {
    /// Channel type (`basecolor`, `normal`, `user0`, ...).
    pub name: String,
    /// User label, for `userN` channels; empty if none.
    #[serde(default)]
    pub label: String,
    /// Painter's channel format (e.g. `sRGB8`, `L16F`).
    #[serde(default)]
    pub format: String,
}

/// One map of a texture set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TextureMap {
    /// What the map is for; none when it could not be worked out.
    #[serde(default)]
    pub role: Option<TextureRole>,
    /// Painter channel it was exported from (`basecolor`, `user0`, ...); empty for loose files.
    #[serde(default)]
    pub channel: String,
    /// The image.
    pub image: TextureImage,
}

/// A loose texture file not in any texture set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TextureFile {
    /// Role from the file-name suffix; none when unknown.
    #[serde(default)]
    pub role: Option<TextureRole>,
    /// The image.
    pub image: TextureImage,
}

/// How a material's textures were matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum MatchSource {
    /// Set by the user in the config.
    User,
    /// Taken from the Unity project's material.
    UnityProject,
    /// Texture set or file name equals the material name.
    MaterialName,
    /// Texture set name equals a mesh name using the material.
    MeshName,
    /// Similar names (case, prefixes, suffixes, numbering).
    SimilarName,
    /// No match: the material gets no textures.
    None,
}

/// Which textures feed one material.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MaterialAssignment {
    /// Material name.
    pub material: String,
    /// Texture set used, if any.
    #[serde(default)]
    pub texture_set: Option<String>,
    /// Role -> image path, the maps actually used (from the set and loose files).
    #[serde(default)]
    pub maps: BTreeMap<TextureRole, String>,
    /// How it was matched.
    pub matched_by: MatchSource,
    /// Confidence of the match, 0-1 (1 for user and Unity project matches).
    pub confidence: f32,
}

// ---------------------------------------------------------------- warnings

/// How serious a warning is.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// Worth knowing, nothing is lost.
    Info,
    /// Something was dropped or guessed.
    Warning,
    /// Generation can't produce a correct result until this is fixed.
    Error,
}

/// A message for the UI. The text comes from the translations: `code` is the Fluent key, `args` its
/// variables, so derived data never contains display text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    /// How serious it is.
    pub severity: Severity,
    /// Fluent message key, e.g. `warn-texture-unassigned`.
    pub code: String,
    /// Fluent variables.
    #[serde(default)]
    pub args: BTreeMap<String, String>,
    /// What the warning is about, so the UI can link to it.
    #[serde(default)]
    pub subject: Option<Subject>,
}

/// The thing a warning is about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Subject {
    /// A mesh.
    Mesh {
        /// Mesh name.
        name: String,
    },
    /// A material.
    Material {
        /// Material name.
        name: String,
    },
    /// A shape key.
    ShapeKey {
        /// Mesh name.
        mesh: String,
        /// Key name.
        key: String,
    },
    /// A bone.
    Bone {
        /// Bone name.
        name: String,
    },
    /// A texture set.
    TextureSet {
        /// Texture set name.
        name: String,
    },
    /// A texture file.
    Texture {
        /// Image path.
        path: String,
    },
}
