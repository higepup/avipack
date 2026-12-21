//! TextureImporter settings of the output textures (doc/config/textures.md, textures).

use crate::config::{TextureOutput, TextureQuality};
use crate::derived::TextureRole;
use crate::textures::size;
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
    /// Max size in pixels, one of Unity's sizes (see [`size::max_size`]).
    pub max_size: u32,
    /// The alpha channel is transparency (a base colour map whose alpha is used): Unity then fills the colour of
    /// transparent pixels from their neighbours, so mipmaps don't get dark edges.
    pub alpha_is_transparency: bool,
    /// Compression on every platform but Android (task 129): the default platform entry's `textureCompression`
    /// and, when forced, a `Standalone` override with the format.
    pub format: size::UnityFormat,
    /// Max size on Android (Quest variants, doc/app_control.md, import settings): an Android platform override
    /// with this size and ASTC 6x6; none = no override (Unity's defaults, the same as every platform).
    pub android_max_size: Option<u32>,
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
            max_size: size::max_size(output, file_name),
            alpha_is_transparency: kind == TextureKind::Color && alpha_used,
            format: size::unity_format(
                size::quality(output, file_name),
                output.crunch,
                size::TextureUse::of_role(role, alpha_used),
            ),
            android_max_size: None,
        }
    }

    /// With the Android override of a project that builds Quest variants: the smaller of the max size and the
    /// config's `questMaxSize` (a Unity size, see [`size::round`]).
    pub fn with_android(mut self, output: &TextureOutput) -> Self {
        self.android_max_size = Some(android_max_size(output, self.max_size));
        self
    }
}

/// The `.meta` of a menu icon (task 056): a colour texture whose alpha is transparency, at most
/// [`crate::menu::ICON_MAX_SIZE`] (the PNG is already that small), with the Android override when the project
/// builds Quest variants.
pub fn menu_icon_meta(config: &crate::config::AvatarConfig) -> Meta {
    let mut t = TextureImport {
        kind: TextureKind::Color,
        max_size: crate::menu::ICON_MAX_SIZE,
        alpha_is_transparency: true,
        // as before task 129: Normal quality, Unity's automatic format
        format: size::unity_format(
            TextureQuality::CompressedAsBefore,
            false,
            size::TextureUse::Color { alpha: true },
        ),
        android_max_size: None,
    };
    if config.builds_quest() {
        t = t.with_android(&config.textures.output);
    }
    texture_meta(&t)
}

/// Unity's ASTC 6x6 format (`TextureImporterFormat.ASTC_6x6`), the Android override's format.
pub const ANDROID_FORMAT_ASTC_6X6: i32 = 50;

/// Max size of a texture on Android: `questMaxSize` rounded down to a Unity size, never above `max_size`.
pub fn android_max_size(output: &TextureOutput, max_size: u32) -> u32 {
    size::round(output.quest_max_size).min(max_size)
}

/// The `.meta` importer settings of a texture.
///
/// Mipmaps on with streaming (the VRChat SDK asks for streaming mipmaps on avatar textures), compression from
/// [`TextureImport::format`]: the default platform entry's "Normal quality", "High quality" or none with Unity's
/// automatic format, and for a forced format (task 129) a `Standalone` override with it (crunched with
/// `crunchedCompression`); not readable, wrap repeat, bilinear filter.
/// With [`TextureImport::android_max_size`] an Android override follows the default platform: that size, ASTC 6x6
/// (VRChat's usual choice for Quest; Unity's automatic format would depend on the project's Android settings).
pub fn texture_meta(t: &TextureImport) -> Meta {
    let srgb = u8::from(t.kind == TextureKind::Color);
    let texture_type = u8::from(t.kind == TextureKind::Normal);
    let alpha_transparency = u8::from(t.alpha_is_transparency);
    let max = t.max_size;
    let compression = t.format.compression;
    let standalone = if t.format.forced {
        let code = t.format.code();
        let crunched = u8::from(t.format.crunched);
        format!(
            "  - serializedVersion: 3
    buildTarget: Standalone
    maxTextureSize: {max}
    resizeAlgorithm: 0
    textureFormat: {code}
    textureCompression: {compression}
    compressionQuality: 50
    crunchedCompression: {crunched}
    allowsAlphaSplitting: 0
    overridden: 1
    ignorePlatformSupport: 0
    androidETC2FallbackOverride: 0
    forceMaximumCompressionQuality_BC6H_BC7: 0
"
        )
    } else {
        String::new()
    };
    let android = t.android_max_size.map_or(String::new(), |size| {
        format!(
            "  - serializedVersion: 3
    buildTarget: Android
    maxTextureSize: {size}
    resizeAlgorithm: 0
    textureFormat: {ANDROID_FORMAT_ASTC_6X6}
    textureCompression: 1
    compressionQuality: 50
    crunchedCompression: 0
    allowsAlphaSplitting: 0
    overridden: 1
    ignorePlatformSupport: 0
    androidETC2FallbackOverride: 0
    forceMaximumCompressionQuality_BC6H_BC7: 0
"
        )
    });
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
    textureCompression: {compression}
    compressionQuality: 50
    crunchedCompression: 0
    allowsAlphaSplitting: 0
    overridden: 0
    ignorePlatformSupport: 0
    androidETC2FallbackOverride: 0
    forceMaximumCompressionQuality_BC6H_BC7: 0
{standalone}{android}  spriteSheet:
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
