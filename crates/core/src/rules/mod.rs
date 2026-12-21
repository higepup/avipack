//! Default rules: the first config the app guesses from the derived data, before the user edits anything
//! (doc/config/default_rules.md, default rules; doc/generation/build.md, avatar setup).
//!
//! Pure functions over [`DerivedData`]; nothing is read from disk and no tool runs. Everything guessed here is
//! shown in the UI and can be changed there. The parts:
//! - [`shape_keys`]: visemes and eyelid shapes on the face mesh, ordinary toggles for keys named
//!   "… on" / "… off" / "… toggle",
//!   everything else unassigned
//! - [`physbones`]: the Unity project's PhysBones, else chains guessed from bone names, else none
//! - [`avatar_setup`]: what the Avatar Descriptor gets that is not part of the config (eye bones, view
//!   position, face mesh); recomputed from the derived data whenever it is needed, never stored
//!
//! Warnings are Fluent keys in `locales/en/rules.ftl` ([`codes`]).

mod physbones;
mod setup;
mod shape_keys;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::config::AvatarConfig;
use crate::derived::{DerivedData, Severity, Subject, Warning};

pub use physbones::{chain_kind, physbones, preset};
pub use setup::{AvatarSetup, ViewSource, avatar_setup};
pub use shape_keys::{ShapeKeyRules, expression_match, eyelid_match, shape_keys, viseme_match};

/// Fluent keys of the warnings the rules produce (`locales/en/rules.ftl`).
pub mod codes {
    pub const NO_VISEMES: &str = "warn-rules-no-visemes";
    pub const VISEMES_PARTIAL: &str = "warn-rules-visemes-partial";
    pub const DUPLICATE_KEY: &str = "warn-rules-duplicate-key";
    pub const NO_EYE_BONES: &str = "warn-rules-no-eye-bones";
    pub const VIEW_FROM_HEAD: &str = "warn-rules-view-from-head";
    pub const NO_VIEW_POSITION: &str = "warn-rules-no-view-position";
    pub const PHYSBONES_FROM_UNITY: &str = "warn-rules-physbones-from-unity";
    pub const PHYSBONE_UNKNOWN_BONE: &str = "warn-rules-physbone-unknown-bone";
    pub const PHYSBONES_GUESSED: &str = "warn-rules-physbones-guessed";
    pub const NO_PHYSBONES: &str = "warn-rules-no-physbones";

    /// Every key above.
    pub const ALL: &[&str] = &[
        NO_VISEMES,
        VISEMES_PARTIAL,
        DUPLICATE_KEY,
        NO_EYE_BONES,
        VIEW_FROM_HEAD,
        NO_VIEW_POSITION,
        PHYSBONES_FROM_UNITY,
        PHYSBONE_UNKNOWN_BONE,
        PHYSBONES_GUESSED,
        NO_PHYSBONES,
    ];
}

/// The guessed config plus what the descriptor gets outside the config.
#[derive(Debug, Clone, PartialEq)]
pub struct Defaults {
    /// The first `avatar.json`.
    pub config: AvatarConfig,
    /// Eye bones, view position, face mesh.
    pub setup: AvatarSetup,
    /// What the UI should point out about the guesses.
    pub warnings: Vec<Warning>,
}

/// Fills a first config for the avatar `name` from the derived data.
pub fn defaults(name: &str, derived: &DerivedData) -> Defaults {
    let mut warnings = Vec::new();
    let mut config = AvatarConfig {
        name: name.to_owned(),
        ..AvatarConfig::default()
    };
    let rules = derived.model.as_ref().map(shape_keys);
    if let Some(rules) = &rules {
        config.shape_keys = rules.shape_keys.clone();
        config.toggles = rules.toggles.clone();
        warnings.extend(rules.warnings.iter().cloned());
    }
    let (pb, w) = physbones(derived);
    config.physbones = pb;
    warnings.extend(w);
    let (setup, w) = match &derived.model {
        Some(model) => avatar_setup(model, rules.as_ref().and_then(|r| r.face_mesh.clone())),
        None => (AvatarSetup::default(), Vec::new()),
    };
    warnings.extend(w);
    Defaults {
        config,
        setup,
        warnings,
    }
}

pub(crate) fn warning(
    severity: Severity,
    code: &str,
    args: &[(&str, String)],
    subject: Option<Subject>,
) -> Warning {
    Warning {
        severity,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect::<BTreeMap<_, _>>(),
        subject,
    }
}
