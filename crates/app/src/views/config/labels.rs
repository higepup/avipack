//! Fluent keys for the config's enum values, as `(value, key)` choice lists for [`super::choice_combo`].

use avipack_core::config::{ChainKind, ChainOrigin, Eyelid, ResoniteShader, Viseme};
use avipack_core::derived::TextureRole;

pub const VISEMES: [(Viseme, &str); 15] = [
    (Viseme::Sil, "viseme-sil"),
    (Viseme::Pp, "viseme-pp"),
    (Viseme::Ff, "viseme-ff"),
    (Viseme::Th, "viseme-th"),
    (Viseme::Dd, "viseme-dd"),
    (Viseme::Kk, "viseme-kk"),
    (Viseme::Ch, "viseme-ch"),
    (Viseme::Ss, "viseme-ss"),
    (Viseme::Nn, "viseme-nn"),
    (Viseme::Rr, "viseme-rr"),
    (Viseme::Aa, "viseme-aa"),
    (Viseme::E, "viseme-e"),
    (Viseme::I, "viseme-i"),
    (Viseme::O, "viseme-o"),
    (Viseme::U, "viseme-u"),
];

pub const EYELIDS: [(Eyelid, &str); 5] = [
    (Eyelid::Blink, "eyelid-blink"),
    (Eyelid::BlinkLeft, "eyelid-blink-left"),
    (Eyelid::BlinkRight, "eyelid-blink-right"),
    (Eyelid::LowerLidLeft, "eyelid-lower-left"),
    (Eyelid::LowerLidRight, "eyelid-lower-right"),
];

pub const CHAIN_KINDS: [(ChainKind, &str); 6] = [
    (ChainKind::Hair, "chain-kind-hair"),
    (ChainKind::Tail, "chain-kind-tail"),
    (ChainKind::Ear, "chain-kind-ear"),
    (ChainKind::Skirt, "chain-kind-skirt"),
    (ChainKind::Breast, "chain-kind-breast"),
    (ChainKind::Custom, "chain-kind-custom"),
];

pub fn origin(o: ChainOrigin) -> &'static str {
    match o {
        ChainOrigin::User => "chain-origin-user",
        ChainOrigin::UnityProject => "chain-origin-unity",
        ChainOrigin::Guessed => "chain-origin-guessed",
    }
}

pub const SHADERS: [(ResoniteShader, &str); 3] = [
    (ResoniteShader::XiexeToon, "shader-xiexe"),
    (ResoniteShader::PbsMetallic, "shader-pbs-metallic"),
    (ResoniteShader::PbsSpecular, "shader-pbs-specular"),
];

/// Without height: such maps are left out (doc/generation/textures.md, height maps).
pub const ROLES: [(TextureRole, &str); 13] = [
    (TextureRole::BaseColor, "role-base-color"),
    (TextureRole::Opacity, "role-opacity"),
    (TextureRole::Normal, "role-normal"),
    (TextureRole::NormalDirectX, "role-normal-directx"),
    (TextureRole::Metallic, "role-metallic"),
    (TextureRole::Roughness, "role-roughness"),
    (TextureRole::Smoothness, "role-smoothness"),
    (TextureRole::MetallicSmoothness, "role-metallic-smoothness"),
    (TextureRole::Emission, "role-emission"),
    (TextureRole::Occlusion, "role-occlusion"),
    (TextureRole::OutlineMask, "role-outline-mask"),
    (TextureRole::ShadowRampMask, "role-shadow-ramp-mask"),
    (TextureRole::Mask, "role-mask"),
];

/// Every key above, for the translation test.
#[cfg(test)]
pub fn all_keys() -> Vec<&'static str> {
    let mut keys: Vec<&str> = VISEMES.iter().map(|(_, k)| *k).collect();
    keys.extend(EYELIDS.iter().map(|(_, k)| *k));
    keys.extend(CHAIN_KINDS.iter().map(|(_, k)| *k));
    keys.extend(SHADERS.iter().map(|(_, k)| *k));
    keys.extend(ROLES.iter().map(|(_, k)| *k));
    for o in [
        ChainOrigin::User,
        ChainOrigin::UnityProject,
        ChainOrigin::Guessed,
    ] {
        keys.push(origin(o));
    }
    keys
}
