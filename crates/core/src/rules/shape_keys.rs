//! Shape key purposes (doc/config.md, default rules, shape keys).
//!
//! - visemes and eyelid shapes are only taken from one mesh, the face mesh: the mesh with the most distinct
//!   viseme and eyelid matches (the first on a tie). The Avatar Descriptor reads them from a single renderer.
//!   Several keys for one viseme or eyelid: the best-matching name wins (`vrc.v_aa` before `v_aa` before `aa`
//!   before a name that only contains `v_aa`), then the first; the others stay unassigned (info).
//! - toggles: keys ending in `_on`, `_off` or `_toggle`, one toggle per key, on any mesh
//! - separator keys are never listed; every other key is listed as unassigned

use std::collections::BTreeMap;

use crate::config::{Eyelid, ShapeKeyConfig, ShapeKeyPurpose, ShapeKeyToggle, Viseme};
use crate::derived::{ModelData, Severity, Subject, Warning};

use super::{codes, warning};

/// What the shape key rules decided.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShapeKeyRules {
    /// One entry per shape key of every mesh (separators left out), in mesh and key order.
    pub shape_keys: Vec<ShapeKeyConfig>,
    /// The mesh the visemes and eyelids are taken from; none when no key matched.
    pub face_mesh: Option<String>,
    /// Info about missing or duplicate visemes.
    pub warnings: Vec<Warning>,
}

/// The name the VRChat SDK's auto-detect looks for (`vrc.v_<code>`), per viseme.
fn sdk_code(v: Viseme) -> &'static str {
    match v {
        Viseme::Sil => "sil",
        Viseme::Pp => "pp",
        Viseme::Ff => "ff",
        Viseme::Th => "th",
        Viseme::Dd => "dd",
        Viseme::Kk => "kk",
        Viseme::Ch => "ch",
        Viseme::Ss => "ss",
        Viseme::Nn => "nn",
        Viseme::Rr => "rr",
        Viseme::Aa => "aa",
        Viseme::E => "e",
        Viseme::I => "ih",
        Viseme::O => "oh",
        Viseme::U => "ou",
    }
}

/// Names accepted for each viseme after the optional `vrc.v_` / `v_` prefix (lower case).
fn aliases(v: Viseme) -> &'static [&'static str] {
    match v {
        Viseme::Sil => &["sil", "silence"],
        Viseme::Pp => &["pp"],
        Viseme::Ff => &["ff"],
        Viseme::Th => &["th"],
        Viseme::Dd => &["dd"],
        Viseme::Kk => &["kk"],
        Viseme::Ch => &["ch"],
        Viseme::Ss => &["ss"],
        Viseme::Nn => &["nn"],
        Viseme::Rr => &["rr"],
        Viseme::Aa => &["aa", "a", "あ"],
        Viseme::E => &["e", "eh", "え"],
        Viseme::I => &["ih", "i", "い"],
        Viseme::O => &["oh", "o", "お"],
        Viseme::U => &["ou", "u", "uu", "う"],
    }
}

/// The viseme a shape key name stands for, with a rank (lower is a better match): 0 `vrc.v_<name>`,
/// 1 `v_<name>`, 2 `<name>`, 3 a name that only contains `v_<sdk code>` (the SDK's own auto-detect).
pub fn viseme_match(name: &str) -> Option<(Viseme, u8)> {
    let lower = name.trim().to_lowercase();
    let (rest, rank) = if let Some(r) = lower.strip_prefix("vrc.v_") {
        (r, 0)
    } else if let Some(r) = lower.strip_prefix("v_") {
        (r, 1)
    } else {
        (lower.as_str(), 2)
    };
    if let Some(v) = Viseme::ALL
        .into_iter()
        .find(|v| aliases(*v).contains(&rest))
    {
        return Some((v, rank));
    }
    Viseme::ALL
        .into_iter()
        .find(|v| lower.contains(&format!("v_{}", sdk_code(*v))))
        .map(|v| (v, 3))
}

/// The eyelid shape a shape key name stands for, with a rank (0 with the `vrc.` prefix, 1 without).
/// Case, `_`, `.`, `-` and spaces are ignored: `vrc.blink_left`, `Blink_L`, `wink`, MMD `まばたき`.
pub fn eyelid_match(name: &str) -> Option<(Eyelid, u8)> {
    let lower = name.trim().to_lowercase();
    let (rest, rank) = match lower.strip_prefix("vrc.") {
        Some(r) => (r, 0),
        None => (lower.as_str(), 1),
    };
    let squashed: String = rest
        .chars()
        .filter(|c| !matches!(c, '_' | '.' | '-' | ' '))
        .collect();
    let eyelid = match squashed.as_str() {
        "blink" | "まばたき" => Eyelid::Blink,
        "blinkleft" | "blinkl" | "wink" | "winkleft" | "winkl" | "ウィンク" => {
            Eyelid::BlinkLeft
        }
        "blinkright" | "blinkr" | "winkright" | "winkr" | "ウィンク右" => Eyelid::BlinkRight,
        "lowerlidleft" | "lowerlidl" => Eyelid::LowerLidLeft,
        "lowerlidright" | "lowerlidr" => Eyelid::LowerLidRight,
        _ => return None,
    };
    Some((eyelid, rank))
}

/// A toggle for a key ending in `_on`, `_off` or `_toggle` (case-insensitive, with a name before it).
/// `_on` / `_toggle`: off 0, on 1, starts off. `_off`: off 1, on 0, starts on. Either way the avatar starts
/// with the key at 0, as modelled.
fn toggle_for(name: &str) -> Option<ShapeKeyToggle> {
    let lower = name.to_lowercase();
    let inverted = if ["_on", "_toggle"]
        .iter()
        .any(|s| lower.len() > s.len() && lower.ends_with(s))
    {
        false
    } else if lower.len() > 4 && lower.ends_with("_off") {
        true
    } else {
        return None;
    };
    Some(ShapeKeyToggle {
        off_value: if inverted { 1.0 } else { 0.0 },
        on_value: if inverted { 0.0 } else { 1.0 },
        default_on: inverted,
        ..ShapeKeyToggle::default()
    })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    Viseme(usize),
    /// Index in [`EYELIDS`].
    Eyelid(usize),
}

fn slot_of(name: &str) -> Option<(Slot, u8)> {
    if let Some((v, r)) = viseme_match(name) {
        let i = Viseme::ALL.iter().position(|x| *x == v).expect("in ALL");
        return Some((Slot::Viseme(i), r));
    }
    eyelid_match(name).map(|(e, r)| {
        let i = EYELIDS.iter().position(|x| *x == e).expect("in EYELIDS");
        (Slot::Eyelid(i), r)
    })
}

const EYELIDS: [Eyelid; 5] = [
    Eyelid::Blink,
    Eyelid::BlinkLeft,
    Eyelid::BlinkRight,
    Eyelid::LowerLidLeft,
    Eyelid::LowerLidRight,
];

/// Applies the shape key rules to every exported mesh.
pub fn shape_keys(model: &ModelData) -> ShapeKeyRules {
    // Face mesh: most distinct viseme / eyelid slots.
    let mut face: Option<(usize, usize)> = None; // (mesh index, slot count)
    for (i, mesh) in model.meshes.iter().enumerate() {
        let mut slots: Vec<Slot> = mesh
            .shape_keys
            .iter()
            .filter(|k| !k.separator)
            .filter_map(|k| slot_of(&k.name).map(|(s, _)| s))
            .collect();
        slots.sort();
        slots.dedup();
        if !slots.is_empty() && face.is_none_or(|(_, n)| slots.len() > n) {
            face = Some((i, slots.len()));
        }
    }

    // Best key per slot on the face mesh: (rank, key index).
    let mut best: BTreeMap<Slot, (u8, usize)> = BTreeMap::new();
    let mut warnings = Vec::new();
    if let Some((fi, _)) = face {
        let mesh = &model.meshes[fi];
        for (ki, key) in mesh.shape_keys.iter().enumerate() {
            if key.separator {
                continue;
            }
            if let Some((slot, rank)) = slot_of(&key.name) {
                let e = best.entry(slot).or_insert((rank, ki));
                if rank < e.0 {
                    *e = (rank, ki);
                }
            }
        }
        for (ki, key) in mesh.shape_keys.iter().enumerate() {
            if key.separator {
                continue;
            }
            if let Some((slot, _)) = slot_of(&key.name) {
                let (_, used) = best[&slot];
                if used != ki {
                    warnings.push(warning(
                        Severity::Info,
                        codes::DUPLICATE_KEY,
                        &[
                            ("key", key.name.clone()),
                            ("used", mesh.shape_keys[used].name.clone()),
                            ("mesh", mesh.name.clone()),
                        ],
                        Some(Subject::ShapeKey {
                            mesh: mesh.name.clone(),
                            key: key.name.clone(),
                        }),
                    ));
                }
            }
        }
    }

    let mut out = Vec::new();
    for (mi, mesh) in model.meshes.iter().enumerate() {
        for (ki, key) in mesh.shape_keys.iter().enumerate() {
            if key.separator {
                continue;
            }
            let on_face = face.is_some_and(|(fi, _)| fi == mi);
            let chosen = if on_face {
                slot_of(&key.name).filter(|(slot, _)| best[slot].1 == ki)
            } else {
                None
            };
            let purpose = match chosen {
                Some((Slot::Viseme(i), _)) => ShapeKeyPurpose::Viseme {
                    viseme: Viseme::ALL[i],
                },
                Some((Slot::Eyelid(i), _)) => ShapeKeyPurpose::Eyelid { eyelid: EYELIDS[i] },
                None => match toggle_for(&key.name) {
                    Some(t) => ShapeKeyPurpose::Toggle(t),
                    None => ShapeKeyPurpose::Unassigned,
                },
            };
            out.push(ShapeKeyConfig {
                mesh: mesh.name.clone(),
                key: key.name.clone(),
                purpose,
            });
        }
    }

    let face_mesh = face.map(|(fi, _)| model.meshes[fi].name.clone());
    let found: Vec<usize> = best
        .keys()
        .filter_map(|s| match s {
            Slot::Viseme(i) => Some(*i),
            Slot::Eyelid(_) => None,
        })
        .collect();
    match (&face_mesh, found.len()) {
        (_, 0) => warnings.insert(0, warning(Severity::Info, codes::NO_VISEMES, &[], None)),
        (Some(mesh), n) if n < Viseme::ALL.len() => {
            let missing: Vec<&str> = (0..Viseme::ALL.len())
                .filter(|i| !found.contains(i))
                .map(|i| sdk_code(Viseme::ALL[i]))
                .collect();
            warnings.insert(
                0,
                warning(
                    Severity::Info,
                    codes::VISEMES_PARTIAL,
                    &[
                        ("mesh", mesh.clone()),
                        ("found", n.to_string()),
                        ("missing", missing.join(", ")),
                    ],
                    Some(Subject::Mesh { name: mesh.clone() }),
                ),
            )
        }
        _ => {}
    }

    ShapeKeyRules {
        shape_keys: out,
        face_mesh,
        warnings,
    }
}
