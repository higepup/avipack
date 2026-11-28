//! TextureImporter settings of the output textures (doc/config.md, textures).

use crate::config::TextureOutput;
use crate::derived::TextureRole;
use crate::unity::Meta;

/// How Unity reads a texture's pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureKind {
    /// Colour in sRGB (base colour, emission).
    Color,
    /// Data in linear space (masks, metallic / smoothness, occlusion, height).
    Data,
    /// Normal map (texture type "Normal map", linear; always OpenGL convention, DirectX maps are flipped when
    /// they are repacked).
    Normal,
}

impl TextureKind {
    /// The kind for a map role.
    pub fn for_role(role: TextureRole) -> Self {
        match role {
            TextureRole::BaseColor | TextureRole::Emission => Self::Color,
            TextureRole::Normal | TextureRole::NormalDirectX => Self::Normal,
            TextureRole::Opacity
            | TextureRole::Metallic
            | TextureRole::Roughness
            | TextureRole::Smoothness
            | TextureRole::MetallicSmoothness
            | TextureRole::Occlusion
            | TextureRole::Height
            | TextureRole::OutlineMask
            | TextureRole::ShadowRampMask
            | TextureRole::Mask => Self::Data,
        }
    }
}

/// Import settings of one texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureImport {
    pub kind: TextureKind,
    /// Max size in pixels, one of Unity's sizes (see [`unity_max_size`]).
    pub max_size: u32,
    /// The alpha channel is transparency (a base colour map whose alpha is used): Unity then fills the colour of
    /// transparent pixels from their neighbours, so mipmaps don't get dark edges.
    pub alpha_is_transparency: bool,
}

impl TextureImport {
    /// Settings for a map of `role` written as `file_name` (the output file name, the key of the per-texture
    /// max sizes in the config).
    pub fn new(
        role: TextureRole,
        file_name: &str,
        output: &TextureOutput,
        alpha_used: bool,
    ) -> Self {
        let kind = TextureKind::for_role(role);
        Self {
            kind,
            max_size: unity_max_size(output, file_name),
            alpha_is_transparency: kind == TextureKind::Color && alpha_used,
        }
    }
}

/// Smallest and largest max size Unity offers.
const MIN_SIZE: u32 = 32;
const MAX_SIZE: u32 = 16384;

/// Unity max size of a texture from the config: the per-texture value if there is one, else the value for all
/// (2048 by default). Unity only offers powers of two from 32 to 16384; other values go down to the next one.
pub fn unity_max_size(output: &TextureOutput, file_name: &str) -> u32 {
    let size = output
        .unity_max_size_per_texture
        .get(file_name)
        .copied()
        .unwrap_or(output.unity_max_size);
    let size = size.clamp(MIN_SIZE, MAX_SIZE);
    1 << (31 - size.leading_zeros())
}

/// The `.meta` importer settings of a texture.
///
/// Mipmaps on with streaming (the VRChat SDK asks for streaming mipmaps on avatar textures), compression "Normal
/// quality" with Unity's automatic format per platform, no crunch, not readable, wrap repeat, bilinear filter.
pub fn texture_meta(t: &TextureImport) -> Meta {
    let srgb = u8::from(t.kind == TextureKind::Color);
    let texture_type = u8::from(t.kind == TextureKind::Normal);
    let alpha_transparency = u8::from(t.alpha_is_transparency);
    let max = t.max_size;
    Meta::Importer(format!(
        "TextureImporter:
  internalIDToNameTable: []
  externalObjects: {{}}
  serializedVersion: 12
  mipmaps:
    mipMapMode: 0
    enableMipMap: 1
    sRGBTexture: {srgb}
    linearTexture: 0
    fadeOut: 0
    borderMipMap: 0
    mipMapsPreserveCoverage: 0
    alphaTestReferenceValue: 0.5
    mipMapFadeDistanceStart: 1
    mipMapFadeDistanceEnd: 3
  bumpmap:
    convertToNormalMap: 0
    externalNormalMap: 0
    heightScale: 0.25
    normalMapFilter: 0
    flipGreenChannel: 0
  isReadable: 0
  streamingMipmaps: 1
  streamingMipmapsPriority: 0
  vTOnly: 0
  ignoreMipmapLimit: 0
  grayScaleToAlpha: 0
  generateCubemap: 6
  cubemapConvolution: 0
  seamlessCubemap: 0
  textureFormat: 1
  maxTextureSize: {max}
  textureSettings:
    serializedVersion: 2
    filterMode: 1
    aniso: 1
    mipBias: 0
    wrapU: 0
    wrapV: 0
    wrapW: 0
  nPOTScale: 1
  lightmap: 0
  compressionQuality: 50
  spriteMode: 0
  spriteExtrude: 1
  spriteMeshType: 1
  alignment: 0
  spritePivot: {{x: 0.5, y: 0.5}}
  spritePixelsToUnits: 100
  spriteBorder: {{x: 0, y: 0, z: 0, w: 0}}
  spriteGenerateFallbackPhysicsShape: 1
  alphaUsage: 1
  alphaIsTransparency: {alpha_transparency}
  spriteTessellationDetail: -1
  textureType: {texture_type}
  textureShape: 1
  singleChannelComponent: 0
  flipbookRows: 1
  flipbookColumns: 1
  maxTextureSizeSet: 0
  compressionQualitySet: 0
  textureFormatSet: 0
  ignorePngGamma: 0
  applyGammaDecoding: 0
  swizzle: 50462976
  cookieLightType: 0
  platformSettings:
  - serializedVersion: 3
    buildTarget: DefaultTexturePlatform
    maxTextureSize: {max}
    resizeAlgorithm: 0
    textureFormat: -1
    textureCompression: 1
    compressionQuality: 50
    crunchedCompression: 0
    allowsAlphaSplitting: 0
    overridden: 0
    ignorePlatformSupport: 0
    androidETC2FallbackOverride: 0
    forceMaximumCompressionQuality_BC6H_BC7: 0
  spriteSheet:
    serializedVersion: 2
    sprites: []
    outline: []
    physicsShape: []
    bones: []
    spriteID: {e}
    internalID: 0
    vertices: []
    indices: {e}
    edges: []
    weights: []
    secondaryTextures: []
    nameFileIdTable: {{}}
  mipmapLimitGroupName: {e}
  pSDRemoveMatte: 0
  userData: {e}
  assetBundleName: {e}
  assetBundleVariant: {e}
",
        e = ""
    ))
}
