//! PhysBone chains (doc/config/default_rules.md, default rules, physbones).
//!
//! 1. The Unity project's avatar was matched: its PhysBones and colliders are taken over as they are (chains
//!    whose root bone is not in the model are dropped with a warning; a chain of kind `other` gets the kind
//!    its root bone's name suggests, its settings stay the project's).
//! 2. Otherwise chains are guessed from bone names: a bone whose name says hair, tail, ear, skirt or breast,
//!    whose parent does not, and that is not already inside a chosen chain, is a chain root; the chain is the
//!    root and everything below it. A bone an additional model added whose name says none of these takes the kind
//!    its model file's name says (`Wolftail.01` from `Wolf-tail.fbx`). Bones mapped to Unity human bones are never
//!    chain roots. No colliders.
//! 3. Neither: no physbones (info).

use std::collections::{HashMap, HashSet};

use crate::config::{ChainKind, ChainOrigin, PhysBoneChain, PhysBoneConfig, PhysBoneSettings};
use crate::derived::{Armature, DerivedData, Severity, Subject, Warning};
use crate::unity::meta::map_humanoid;

use super::{codes, warning};

/// Splits a bone name into lower-case words: at non-alphanumerics, lower-to-upper case changes and between
/// letters and digits (`HairFront_L.001` -> `hair`, `front`, `l`, `001`).
fn words(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev = None;
            continue;
        }
        if let Some(p) = prev {
            let split = (p.is_lowercase() && c.is_uppercase())
                || (p.is_ascii_digit() != c.is_ascii_digit());
            if split && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
        cur.extend(c.to_lowercase());
        prev = Some(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Words (whole) and CJK name parts (anywhere in the name) per kind, in the order they are checked.
const KINDS: &[(ChainKind, &[&str], &[&str])] = &[
    (
        ChainKind::Hair,
        &[
            "hair",
            "hairs",
            "ahoge",
            "bang",
            "bangs",
            "fringe",
            "ponytail",
            "twintail",
            "twintails",
            "braid",
            "braids",
            "pigtail",
            "pigtails",
        ],
        &["髪"],
    ),
    (
        ChainKind::Tail,
        &["tail", "tails"],
        &["尻尾", "しっぽ", "シッポ"],
    ),
    (ChainKind::Ear, &["ear", "ears", "kemomimi"], &["耳"]),
    (ChainKind::Skirt, &["skirt", "skirts"], &["スカート"]),
    (
        ChainKind::Breast,
        &["breast", "breasts", "boob", "boobs", "bust", "oppai"],
        &["乳"],
    ),
];

/// The chain kind a bone's name suggests; none for an ordinary bone.
pub fn chain_kind(bone: &str) -> Option<ChainKind> {
    let w = words(bone);
    KINDS
        .iter()
        .find(|(_, names, cjk)| {
            w.iter().any(|x| names.contains(&x.as_str())) || cjk.iter().any(|c| bone.contains(c))
        })
        .map(|(k, _, _)| *k)
}

/// The guessed settings per kind (PhysBone "Simplified" values; starting values, tune by testing).
pub fn preset(kind: ChainKind) -> PhysBoneSettings {
    let base = PhysBoneSettings::default();
    match kind {
        ChainKind::Hair => PhysBoneSettings {
            pull: 0.2,
            spring: 0.2,
            stiffness: 0.2,
            gravity: 0.1,
            radius: 0.02,
            ..base
        },
        ChainKind::Tail => PhysBoneSettings {
            pull: 0.3,
            spring: 0.4,
            stiffness: 0.1,
            gravity: 0.1,
            radius: 0.03,
            ..base
        },
        ChainKind::Ear => PhysBoneSettings {
            pull: 0.4,
            spring: 0.3,
            stiffness: 0.4,
            gravity: 0.0,
            radius: 0.02,
            ..base
        },
        ChainKind::Skirt => PhysBoneSettings {
            pull: 0.15,
            spring: 0.1,
            stiffness: 0.2,
            gravity: 0.25,
            radius: 0.03,
            allow_grabbing: false,
            ..base
        },
        ChainKind::Breast => PhysBoneSettings {
            pull: 0.3,
            spring: 0.6,
            stiffness: 0.2,
            gravity: 0.05,
            radius: 0.0,
            allow_grabbing: false,
            ..base
        },
        ChainKind::Custom => base,
    }
}

fn guess(armature: &Armature) -> Vec<PhysBoneChain> {
    let human: HashSet<String> = map_humanoid(armature)
        .0
        .map(|m| m.iter().map(|(_, b)| b.to_owned()).collect())
        .unwrap_or_default();
    // a bone an additional model added whose name says nothing takes the kind its file's name says (task 055:
    // `Wolftail.01` from `Wolf-tail.fbx`)
    let kinds: HashMap<&str, Option<ChainKind>> = armature
        .bones
        .iter()
        .map(|b| {
            let from_file = || {
                armature
                    .added_bones
                    .get(&b.name)
                    .and_then(|path| std::path::Path::new(path).file_stem())
                    .and_then(|stem| chain_kind(&stem.to_string_lossy()))
            };
            (b.name.as_str(), chain_kind(&b.name).or_else(from_file))
        })
        .collect();
    let mut covered: HashSet<&str> = HashSet::new();
    let mut chains = Vec::new();
    // Bones come parents first, so a parent is covered before its children are looked at.
    for bone in &armature.bones {
        let parent = bone.parent.as_deref();
        if parent.is_some_and(|p| covered.contains(p)) {
            covered.insert(&bone.name);
            continue;
        }
        let Some(kind) = kinds[bone.name.as_str()] else {
            continue;
        };
        if human.contains(&bone.name) {
            continue;
        }
        // A parent of the same kind that was not taken (a human bone) leaves this one as the root.
        covered.insert(&bone.name);
        chains.push(PhysBoneChain {
            root_bone: bone.name.clone(),
            ignored_bones: Vec::new(),
            kind,
            origin: ChainOrigin::Guessed,
            settings: preset(kind),
            colliders: Vec::new(),
            resonite_per_child: false,
            dynamic_bone: None,
            dynamic_bone_off: false,
        });
    }
    chains
}

/// The PhysBone setup: from the Unity project, else guessed from bone names, else none.
pub fn physbones(derived: &DerivedData) -> (PhysBoneConfig, Vec<Warning>) {
    let armature = derived.model.as_ref().and_then(|m| m.armature.as_ref());
    let mut warnings = Vec::new();

    if let Some(avatar) = derived
        .unity_project
        .as_ref()
        .and_then(|u| u.avatar.as_ref())
    {
        let mut config = avatar.physbones.clone();
        if let Some(armature) = armature {
            let bones: HashSet<&str> = armature.bones.iter().map(|b| b.name.as_str()).collect();
            config.chains.retain(|c| {
                let known = bones.contains(c.root_bone.as_str());
                if !known {
                    warnings.push(warning(
                        Severity::Warning,
                        codes::PHYSBONE_UNKNOWN_BONE,
                        &[("bone", c.root_bone.clone())],
                        Some(Subject::Bone {
                            name: c.root_bone.clone(),
                        }),
                    ));
                }
                known
            });
        }
        // the kind its name says while its values are that preset's, else Custom (task 110)
        for chain in &mut config.chains {
            if chain.kind == ChainKind::Custom {
                chain.kind = chain_kind(&chain.root_bone)
                    .filter(|k| preset(*k) == chain.settings)
                    .unwrap_or(ChainKind::Custom);
            }
        }
        warnings.insert(
            0,
            warning(
                Severity::Info,
                codes::PHYSBONES_FROM_UNITY,
                &[
                    ("count", config.chains.len().to_string()),
                    ("file", avatar.file.clone()),
                ],
                None,
            ),
        );
        return (config, warnings);
    }

    let chains = armature.map(guess).unwrap_or_default();
    if chains.is_empty() {
        warnings.push(warning(Severity::Info, codes::NO_PHYSBONES, &[], None));
    } else {
        warnings.push(warning(
            Severity::Info,
            codes::PHYSBONES_GUESSED,
            &[("count", chains.len().to_string())],
            None,
        ));
    }
    (
        PhysBoneConfig {
            chains,
            colliders: Vec::new(),
        },
        warnings,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words() {
        assert_eq!(words("HairFront_L.001"), ["hair", "front", "l", "001"]);
        assert_eq!(words("J_Sec_Hair1_01"), ["j", "sec", "hair", "1", "01"]);
        assert_eq!(words("TailBone"), ["tail", "bone"]);
        assert_eq!(words("earring"), ["earring"]);
    }
}
