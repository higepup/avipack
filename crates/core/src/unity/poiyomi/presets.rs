//! Poiyomi Toon 10.0.31's rendering presets (`_Mode`) and what its editor sets for each.
//!
//! Poiyomi's editor (Thry) runs the preset's `on_value_actions` when `_Mode` changes in the inspector; nothing
//! runs them for a written material, so the writer sets the same values itself (doc/unity_formats.md, Poiyomi
//! materials). Copied from the shader's `_Mode("Rendering Preset--{on_value_actions:[...]}")` line; the tests
//! check them against `tests/fixtures/poiyomi-10.0.31`.

/// A rendering preset, by its `_Mode` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenderingPreset {
    Opaque,
    Cutout,
    TransClipping,
    Fade,
    Transparent,
    Additive,
    SoftAdditive,
    Multiplicative,
    Multiplicative2x,
}

/// The floats every preset sets, in the shader's order.
pub const PRESET_FLOATS: [&str; 22] = [
    "_AlphaForceOpaque",
    "_BlendOp",
    "_BlendOpAlpha",
    "_Cutoff",
    "_SrcBlend",
    "_DstBlend",
    "_SrcBlendAlpha",
    "_DstBlendAlpha",
    "_AddSrcBlend",
    "_AddDstBlend",
    "_AddSrcBlendAlpha",
    "_AddDstBlendAlpha",
    "_AlphaToCoverage",
    "_ZWrite",
    "_ZTest",
    "_AlphaPremultiply",
    "_OutlineSrcBlend",
    "_OutlineDstBlend",
    "_OutlineSrcBlendAlpha",
    "_OutlineDstBlendAlpha",
    "_OutlineBlendOp",
    "_OutlineBlendOpAlpha",
];

/// What a preset sets besides `_Mode`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresetValues {
    /// The material's render queue (`m_CustomRenderQueue`).
    pub render_queue: u32,
    /// The `RenderType` tag.
    pub render_type: &'static str,
    /// Values of [`PRESET_FLOATS`], in that order.
    pub floats: [f32; 22],
}

impl RenderingPreset {
    /// Every preset, in the shader's order.
    pub const ALL: [RenderingPreset; 9] = [
        Self::Opaque,
        Self::Cutout,
        Self::TransClipping,
        Self::Fade,
        Self::Transparent,
        Self::Additive,
        Self::SoftAdditive,
        Self::Multiplicative,
        Self::Multiplicative2x,
    ];

    /// The `_Mode` value.
    pub fn mode(self) -> u32 {
        match self {
            Self::Opaque => 0,
            Self::Cutout => 1,
            Self::TransClipping => 9,
            Self::Fade => 2,
            Self::Transparent => 3,
            Self::Additive => 4,
            Self::SoftAdditive => 5,
            Self::Multiplicative => 6,
            Self::Multiplicative2x => 7,
        }
    }

    /// What the preset's `on_value_actions` set.
    pub fn values(self) -> PresetValues {
        // _AlphaForceOpaque, _BlendOp, _BlendOpAlpha, _Cutoff, _SrcBlend, _DstBlend, _SrcBlendAlpha,
        // _DstBlendAlpha, _AddSrcBlend, _AddDstBlend, _AddSrcBlendAlpha, _AddDstBlendAlpha, _AlphaToCoverage,
        // _ZWrite, _ZTest, _AlphaPremultiply, _OutlineSrcBlend, _OutlineDstBlend, _OutlineSrcBlendAlpha,
        // _OutlineDstBlendAlpha, _OutlineBlendOp, _OutlineBlendOpAlpha
        #[rustfmt::skip]
        let (render_queue, render_type, floats) = match self {
            Self::Opaque => (2000, "Opaque",
                [1., 0., 4., 0., 1., 0., 1., 1., 1., 1., 0., 1., 0., 1., 4., 0., 1., 0., 1., 0., 0., 4.]),
            Self::Cutout => (2450, "TransparentCutout",
                [0., 0., 4., 0.5, 1., 0., 1., 1., 1., 1., 0., 1., 0., 1., 4., 0., 1., 0., 1., 1., 0., 4.]),
            Self::TransClipping => (2460, "TransparentCutout",
                [0., 0., 4., 0.01, 5., 10., 1., 1., 5., 1., 0., 1., 0., 1., 4., 0., 5., 10., 1., 1., 0., 4.]),
            Self::Fade => (3000, "Transparent",
                [0., 0., 4., 0.002, 5., 10., 1., 1., 5., 1., 0., 1., 0., 0., 4., 0., 5., 10., 1., 1., 0., 4.]),
            Self::Transparent => (3000, "Transparent",
                [0., 0., 4., 0., 1., 10., 1., 1., 1., 1., 0., 1., 0., 0., 4., 1., 1., 10., 1., 1., 0., 4.]),
            Self::Additive => (3000, "Transparent",
                [0., 0., 4., 0., 1., 1., 1., 1., 1., 1., 0., 1., 0., 0., 4., 0., 1., 1., 1., 1., 0., 4.]),
            Self::SoftAdditive => (3000, "Transparent",
                [0., 0., 4., 0., 4., 1., 1., 1., 4., 1., 0., 1., 0., 0., 4., 0., 4., 1., 1., 1., 0., 4.]),
            Self::Multiplicative => (3000, "Transparent",
                [0., 0., 4., 0., 2., 0., 1., 1., 2., 1., 0., 1., 0., 0., 4., 0., 2., 0., 1., 1., 0., 4.]),
            Self::Multiplicative2x => (3000, "Transparent",
                [0., 0., 4., 0., 2., 3., 1., 1., 2., 1., 0., 1., 0., 0., 4., 0., 2., 3., 1., 1., 0., 4.]),
        };
        PresetValues {
            render_queue,
            render_type,
            floats,
        }
    }
}
