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
    /// The app version that wrote this file. Earlier results are only reused for an unchanged input when it is
    /// this app's version, since a newer app may read the inputs differently. Empty in files from before it.
    pub app_version: String,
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
    /// Read from the optional Unity project folder; none without one.
    pub unity_project: Option<UnityProjectData>,
    /// Triangle counts of the decimated meshes and the clones, from the last export
    /// (`avipack_core::model::export::Outcome::decimation`); empty until a model was exported.
    pub decimation: Vec<MeshDecimation>,
    /// Every exported mesh (clones included) with its counts after the modifiers and decimation, from the last
    /// generation (`avipack_core::generate`); empty until one ran.
    pub exported_meshes: Vec<ExportedMeshCount>,
    /// Additional models (task 043, doc/generation/additional_models.md, additional models), merged into [`Self::model`]: how each
    /// was read and how its names map into the merged model. Empty without any (left out of the file).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub additional_models: Vec<AdditionalModel>,
    /// The main model alone, as Blender read it, while additional models are merged into [`Self::model`] (an
    /// unchanged main model is merged again without Blender). None without additional models.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_model: Option<ModelData>,
}

impl Default for DerivedData {
    fn default() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            app_version: String::new(),
            model: None,
            texture_sets: Vec::new(),
            texture_files: Vec::new(),
            assignments: Vec::new(),
            warnings: Vec::new(),
            unity_project: None,
            decimation: Vec::new(),
            exported_meshes: Vec::new(),
            additional_models: Vec::new(),
            main_model: None,
        }
    }
}

impl DerivedData {
    /// Read `derived.json`, refusing files from a newer app.
    pub fn from_json(json: &str) -> Result<Self, FormatError> {
        let mut derived: Self = versioned::from_json(json, FORMAT_VERSION)?;
        crate::textures::drop_height_maps(&mut derived);
        Ok(derived)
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
    /// A `.blend`'s collections in the active scene (task 071), parents before children; empty for the other kinds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<ModelCollection>,
    /// What the export's Resonite GLB makes of the model (task 134: the live comparison's stand-in for the GLB).
    /// None from a read before it: such a model is read again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glb: Option<GlbShape>,
}

/// The parts of the Resonite GLB the package tree reads besides the names (task 134, doc/resonite_link.md, the
/// project's side): enough to build the tree without exporting.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GlbShape {
    /// The export turns the model around the up axis (it faces +Y: its left-side bones are at -X).
    #[serde(default)]
    pub turned: bool,
    /// Per bone its rest rotation once the armature's transform is baked in (Blender's `matrix_local` after
    /// normalising, without the turn-around), quaternion `x, y, z, w` in Blender axes.
    #[serde(default)]
    pub rest: BTreeMap<String, [f32; 4]>,
    /// Per mesh (object name) what its GLB mesh holds.
    #[serde(default)]
    pub meshes: BTreeMap<String, GlbMesh>,
}

/// One mesh in the Resonite GLB.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GlbMesh {
    /// The export skins it to the main armature (deformed by it, or held by a bone).
    #[serde(default)]
    pub skinned: bool,
    /// The material slots that have faces after the modifiers, in slot order: one glTF primitive each (an index
    /// past the slots, or of an empty slot, is a primitive without a material).
    #[serde(default)]
    pub slots: Vec<u32>,
    /// The morph target names: the shape keys but the reference, keys relative to themselves and muted keys.
    #[serde(default)]
    pub targets: Vec<String>,
    /// A vertex of its faces has no weight for any bone (the glTF exporter then adds a `neutral_bone`).
    #[serde(default)]
    pub unweighted: bool,
}

/// A collection of a `.blend`'s active scene (task 071, doc/generation/model_file.md, derive).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModelCollection {
    /// The collection's name (unique in a `.blend`).
    pub name: String,
    /// The collection it sits in; none directly under the scene's own collection.
    #[serde(default)]
    pub parent: Option<String>,
    /// Meshes directly in it.
    #[serde(default)]
    pub meshes: u32,
    /// Armatures directly in it.
    #[serde(default)]
    pub armatures: u32,
    /// Excluded in the view layer (the checkbox in Blender's outliner): left out unless the user picks it.
    #[serde(default)]
    pub excluded: bool,
    /// Whether it was read: picked by the user (or by default) and so are its parents.
    #[serde(default)]
    pub picked: bool,
}

/// A mesh the export decimated, or a clone (doc/generation/model_file.md, decimation).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MeshDecimation {
    /// The exported mesh (the clone's name for a clone).
    pub mesh: String,
    /// For a clone: the mesh it was copied from; none for a decimated mesh.
    #[serde(default)]
    pub source: Option<String>,
    /// Share of triangles asked to keep (1 for an exact clone).
    pub ratio: f32,
    /// Triangles before decimating (after the modifiers).
    pub triangles_before: u32,
    /// Triangles in the exported mesh.
    pub triangles_after: u32,
}

/// A mesh as the last generation exported it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportedMeshCount {
    /// The exported mesh (a clone's name for a clone).
    pub mesh: String,
    /// Vertices after the modifiers and decimation.
    pub vertices: u32,
    /// Triangles after the modifiers and decimation.
    pub triangles: u32,
}

/// An armature and its bones.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Armature {
    /// Object name.
    pub name: String,
    /// Bones, parents before children (Blender's order).
    pub bones: Vec<Bone>,
    /// Bones an additional model added to the main armature (task 043), each with that model's path. The humanoid
    /// mapping leaves them out: the main model defines it. Empty for a model alone (left out of the file).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub added_bones: BTreeMap<String, String>,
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
    /// The bone's rest X and Y axes (Y along the bone; Z = X × Y) in the same space as `head`, unit length (task
    /// 081: the PhysBones preview places a collider's offset and a capsule's axis by them). None from a derive
    /// before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axes: Option<[[f32; 3]; 2]>,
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
    /// In no collection the user picked (task 071): left out as if it were not in the file.
    CollectionNotPicked,
}

/// How an additional model is attached to the main model (task 043).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AttachMode {
    /// Rigged to bones named like the main armature's (clothing): its meshes are bound to the main armature by
    /// bone name; bones the main armature lacks are added to it.
    #[default]
    ArmatureLinked,
    /// A rigid or separately rigged piece (hair) attached to one bone of the main armature, keeping its place; its
    /// own bones, if any, are added below that bone.
    Parented,
}

/// Whether an additional model's offset is none (left out of the JSON files).
pub fn is_zero_offset(offset: &[f32; 3]) -> bool {
    offset.iter().all(|v| *v == 0.0)
}

/// An additional model as the last derive merged it into the main model (task 043).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdditionalModel {
    /// The input's absolute path.
    pub path: String,
    /// How it is attached.
    pub mode: AttachMode,
    /// The bone the user chose for a parented model; none = automatic.
    #[serde(default)]
    pub bone: Option<String>,
    /// The bone of the main armature it is attached to (parented, or linked without an armature of its own); none
    /// when it is bound by bone names, or the main model has no armature.
    #[serde(default)]
    pub attached_to: Option<String>,
    /// The user's offset (task 050): metres in Blender's axes, added to every point of the file (meshes and bones).
    #[serde(default, skip_serializing_if = "is_zero_offset")]
    pub offset: [f32; 3],
    /// The scene Blender read (a `.blend`'s active scene), so the export takes the same objects.
    #[serde(default)]
    pub scene: Option<String>,
    /// What Blender read from the file, with the file's own names.
    pub data: ModelData,
    /// The warnings of reading it (`warn-blender-*`), kept for an unchanged file.
    #[serde(default)]
    pub warnings: Vec<Warning>,
    /// Mesh name in the file -> name in the merged model (the same unless it clashed).
    #[serde(default)]
    pub meshes: BTreeMap<String, String>,
    /// Material name in the file -> name in the merged model.
    #[serde(default)]
    pub materials: BTreeMap<String, String>,
    /// Bone name in the file -> bone of the main armature it becomes (a shared bone, or an added one).
    #[serde(default)]
    pub bones: BTreeMap<String, String>,
    /// The shared bones found through the humanoid mapping of both armatures rather than by name (task 044): bone
    /// name in the file -> the main armature's bone (also in `bones`). Bones in `bones` that are neither here, nor
    /// in `placed_bones`, nor in `added_bones` were matched by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub humanoid_bones: BTreeMap<String, String>,
    /// The shared bones found by place rather than by name or the humanoid mapping (task 055): bone name in the
    /// file -> the main armature's bone in its place, a child of the bone its parent matched (`Hip_R` ->
    /// `Hip.R<NoIK>`; also in `bones`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub placed_bones: BTreeMap<String, String>,
    /// Bones of the file added to the main armature, by their name in the file, parents first.
    #[serde(default)]
    pub added_bones: Vec<String>,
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
    /// Height. Only recognized, to leave such maps out (`textures::drop_height_maps`); nothing uses them for now.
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
    /// Not a single colour. A single-colour map is still assigned (as that colour, written as a small image), unless
    /// it changes nothing for its role ([`TextureImage::usable`]).
    pub has_content: bool,
    /// The colour of a single-colour image (RGBA, 8 bits per channel); none for one with content, or read before
    /// it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flat_color: Option<[u8; 4]>,
    /// Has an alpha channel with values below 1 (-> cutout material for a base colour map).
    #[serde(default)]
    pub alpha_used: bool,
    /// EXR/HDR values above 1 that will be clipped (mostly emission).
    #[serde(default)]
    pub values_above_one: bool,
}

impl TextureImage {
    /// Whether the map is used for `role` (none: not known yet): any map with content, and a single-colour one
    /// unless that colour changes nothing for the role: a flat normal map (128, 128, 255), a black emission map, a
    /// white occlusion map. A single colour read before its colour was recorded counts as used.
    pub fn usable(&self, role: Option<TextureRole>) -> bool {
        if self.has_content {
            return true;
        }
        let Some([r, g, b, _]) = self.flat_color else {
            return true;
        };
        let near = |v: u8, to: u8| v.abs_diff(to) <= 3;
        let neutral = match role {
            Some(TextureRole::Normal | TextureRole::NormalDirectX) => {
                near(r, 128) && near(g, 128) && b >= 250
            }
            Some(TextureRole::Emission) => r <= 1 && g <= 1 && b <= 1,
            Some(TextureRole::Occlusion) => r >= 254 && g >= 254 && b >= 254,
            _ => false,
        };
        !neutral
    }
}

/// Where a texture set came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TextureSetSource {
    /// A Painter project's texture set.
    Painter {
        /// The user's `.spp` (the copy in the cache is what Painter opened).
        spp: String,
        /// The project's export preset as Painter names it (`alg.mapexport.getProjectExportPreset()`); none when
        /// the project has none or it could not be read.
        #[serde(default)]
        export_preset: Option<String>,
        /// The export preset is still installed, so its map rules ([`PainterChannel::preset_maps`]) are known.
        #[serde(default)]
        export_preset_installed: bool,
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
    /// Output maps of the project's export preset that read this channel; empty when the preset is unknown or
    /// does not use it. Hints at what a `userN` channel means (e.g. `$textureSet_PoiyomiMasks`, channel `R`).
    #[serde(default)]
    pub preset_maps: Vec<PresetMapUse>,
}

/// One output map of a Painter export preset that reads a channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PresetMapUse {
    /// The preset's file name pattern, e.g. `$textureSet_PoiyomiMasks`.
    pub file_name: String,
    /// The output channels the channel is written to (`R`, `G`, `B`, `A`, `L`, or several, e.g. `RGB`).
    pub dest_channels: String,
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
    /// Only some words of the names are shared (`Jeans` / `Baggy_jeans_-_Black`): the fallback when nothing else
    /// matched, low confidence.
    WordMatch,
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
    /// Fluent message key, e.g. `warn-assign-file-unused`.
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
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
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

// ---------------------------------------------------------------- unity project

/// What was read from the optional Unity project folder (`avipack_core::unity::project`). Nothing in the project
/// is ever written.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct UnityProjectData {
    /// Absolute path of the project folder.
    pub path: String,
    /// Unity editor version from `ProjectSettings/ProjectVersion.txt` (e.g. `2022.3.22f1`).
    pub editor_version: Option<String>,
    /// Installed packages the generated package depends on.
    pub dependencies: Vec<InstalledDependency>,
    /// Script references of the VRChat components as the project's prefabs use them, to compare with the ones the
    /// app ships.
    pub scripts: Vec<ScriptRef>,
    /// Every avatar (VRChat Avatar Descriptor) found in the project's prefabs and scenes.
    pub avatars: Vec<UnityAvatarRef>,
    /// The avatar matched to this project's avatar, read in full; none if no avatar matched.
    pub avatar: Option<UnityAvatar>,
    /// Project path -> GUID of every asset under `Assets/<display name>` (earlier imports of the app's package),
    /// so a new package overwrites them in place.
    pub guids: BTreeMap<String, String>,
}

/// A package the generated `.unitypackage` depends on.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum UnityDependency {
    /// VRChat Avatars SDK (`com.vrchat.avatars`).
    VrchatAvatars,
    /// VRChat Base SDK (`com.vrchat.base`, holds the PhysBones).
    VrchatBase,
    /// VRCFury (`com.vrcfury.vrcfury`).
    Vrcfury,
    /// Poiyomi Toon, free (`com.poiyomi.toon`).
    PoiyomiToon,
    /// Poiyomi Pro (`com.poiyomi.pro`); materials made for the free version work with it.
    PoiyomiPro,
    /// A value this app doesn't know.
    #[serde(other)]
    Unknown,
}

/// How a dependency is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum DependencySource {
    /// Listed in `Packages/vpm-manifest.json` (VRChat Creator Companion).
    Vpm,
    /// Listed in `Packages/manifest.json` (Unity Package Manager).
    Upm,
    /// A package folder under `Packages/` not listed in either manifest.
    Embedded,
    /// Imported into `Assets/` from a `.unitypackage`.
    Assets,
}

/// One installed dependency.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InstalledDependency {
    /// Which dependency.
    pub dependency: UnityDependency,
    /// Package id (`com.vrchat.avatars`, ...).
    pub package: String,
    /// Installed version; none when it could not be read.
    #[serde(default)]
    pub version: Option<String>,
    /// How it is installed.
    pub source: DependencySource,
    /// Project path of the package folder (`Packages/com.vrchat.avatars`, `Assets/_PoiyomiShaders`).
    #[serde(default)]
    pub path: String,
}

/// A component's `m_Script` reference as found in the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScriptRef {
    /// Component (`VRCAvatarDescriptor`, `VRCPhysBone`, `VRCPhysBoneCollider`).
    pub component: String,
    /// Script or DLL GUID.
    pub guid: String,
    /// File id inside it (`11500000` for a script file, a hash for a class in a DLL).
    pub file_id: i64,
}

/// An avatar found in the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnityAvatarRef {
    /// Project path of the prefab or scene (`Assets/.../Avatar.prefab`).
    pub file: String,
    /// Name of the GameObject with the Avatar Descriptor.
    pub root: String,
}

/// One avatar of the Unity project, read in full.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct UnityAvatar {
    /// Project path of the prefab or scene.
    pub file: String,
    /// Name of the GameObject with the Avatar Descriptor.
    pub root: String,
    /// Project paths of the model files (FBX, ...) the avatar instantiates.
    pub models: Vec<String>,
    /// Its PhysBones and colliders (chains have origin `unityProject`).
    pub physbones: crate::config::PhysBoneConfig,
    /// Materials the avatar uses, each once.
    pub materials: Vec<UnityMaterial>,
    /// Materials on renderers, per slot.
    pub renderer_slots: Vec<UnityRendererSlot>,
    /// Material remaps in the models' import settings (model material name -> project material).
    pub model_remaps: Vec<UnityMaterialRemap>,
}

/// A Unity material (`.mat`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct UnityMaterial {
    /// Material GUID.
    pub guid: String,
    /// Project path; empty if the GUID is not in the project.
    pub path: String,
    /// Material name.
    pub name: String,
    /// Shader name (`.poiyomi/Poiyomi Toon`, `Hidden/Locked/...`), or `builtin:<fileID>` for a built-in shader;
    /// empty when the shader is not in the project.
    pub shader: String,
    /// Project path of the shader file, if it is in the project.
    pub shader_path: Option<String>,
    /// The shader is a Poiyomi shader (also a locked one).
    pub poiyomi: bool,
    /// Texture property (`_MainTex`, `_BumpMap`, ...) -> texture; only properties with a texture.
    pub textures: BTreeMap<String, UnityTexture>,
    /// Float properties.
    pub floats: BTreeMap<String, f32>,
    /// Colour properties (r, g, b, a).
    pub colors: BTreeMap<String, [f32; 4]>,
}

/// A texture referenced by a material.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnityTexture {
    /// Texture GUID.
    pub guid: String,
    /// Project path; none if the GUID is not in the project.
    #[serde(default)]
    pub path: Option<String>,
}

/// The material on one renderer slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnityRendererSlot {
    /// Renderer's GameObject name; none if it could not be resolved (an object inside a model file).
    #[serde(default)]
    pub renderer: Option<String>,
    /// Slot index.
    pub slot: u32,
    /// Material GUID (see [`UnityAvatar::materials`]).
    pub material: String,
}

/// A model import setting that remaps one of the model's materials to a project material.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnityMaterialRemap {
    /// Project path of the model.
    pub model: String,
    /// Material name inside the model (the Blender material name).
    pub source: String,
    /// Material GUID.
    pub material: String,
}
