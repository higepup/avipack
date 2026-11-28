//! Humanoid bone mapping from bone names (doc/generation.md, avatar setup).
//!
//! Each Unity human bone is looked up by name: the side (`L`/`Left`/`R`/`Right` as a separate part, a prefix
//! or a suffix) and common prefixes (`mixamorig:`, `J_Bip_C_`, `ValveBiped.Bip01_`, `DEF-`) are removed, the
//! rest is compared with known names per bone (Unity/VRM, Mixamo, Unreal, Rigify, MMD/Cats style). Spine bones
//! numbered in a chain (`Spine`, `Spine1`, `Spine2`) become Spine, Chest and UpperChest; fingers are numbered or
//! named proximal/intermediate/distal. The mapping is then checked against Unity's bone hierarchy.
//!
//! Nothing is guessed beyond the names: a required bone that is missing, matched by several bones or not
//! below its parent leaves the rig unmapped (it imports as Generic) with warnings saying why; an optional bone
//! with such a problem is left out with an info warning.

use std::collections::{BTreeMap, HashMap};

use crate::derived::{Armature, Severity, Subject, Warning};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    Left,
    Right,
}

/// The bones Unity has once per side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Limb {
    Shoulder,
    UpperArm,
    LowerArm,
    Hand,
    UpperLeg,
    LowerLeg,
    Foot,
    Toes,
    Eye,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Finger {
    Thumb,
    Index,
    Middle,
    Ring,
    Little,
}

/// A Unity human bone (`HumanTrait.BoneName`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HumanBone {
    Hips,
    Spine,
    Chest,
    UpperChest,
    Neck,
    Head,
    Jaw,
    Limb(Side, Limb),
    /// Phalanx 0 proximal, 1 intermediate, 2 distal.
    Finger(Side, Finger, u8),
}

const SIDES: [Side; 2] = [Side::Left, Side::Right];
const FINGERS: [Finger; 5] = [
    Finger::Thumb,
    Finger::Index,
    Finger::Middle,
    Finger::Ring,
    Finger::Little,
];

impl HumanBone {
    /// The name in the `.meta` (`humanName`): `LeftUpperArm`, `Left Thumb Proximal`.
    pub fn unity_name(self) -> String {
        let side = |s: Side| match s {
            Side::Left => "Left",
            Side::Right => "Right",
        };
        match self {
            Self::Hips => "Hips".into(),
            Self::Spine => "Spine".into(),
            Self::Chest => "Chest".into(),
            Self::UpperChest => "UpperChest".into(),
            Self::Neck => "Neck".into(),
            Self::Head => "Head".into(),
            Self::Jaw => "Jaw".into(),
            Self::Limb(s, l) => format!("{}{l:?}", side(s)),
            Self::Finger(s, f, p) => {
                let p = ["Proximal", "Intermediate", "Distal"][usize::from(p.min(2))];
                format!("{} {f:?} {p}", side(s))
            }
        }
    }

    /// Unity's parent of the bone in the human hierarchy (the nearest mapped one is used when it is optional).
    pub fn parent(self) -> Option<Self> {
        use Limb::*;
        Some(match self {
            Self::Hips => return None,
            Self::Spine => Self::Hips,
            Self::Chest => Self::Spine,
            Self::UpperChest => Self::Chest,
            Self::Neck => Self::UpperChest,
            Self::Head => Self::Neck,
            Self::Jaw => Self::Head,
            Self::Limb(s, l) => match l {
                Shoulder => Self::UpperChest,
                UpperArm => Self::Limb(s, Shoulder),
                LowerArm => Self::Limb(s, UpperArm),
                Hand => Self::Limb(s, LowerArm),
                UpperLeg => Self::Hips,
                LowerLeg => Self::Limb(s, UpperLeg),
                Foot => Self::Limb(s, LowerLeg),
                Toes => Self::Limb(s, Foot),
                Eye => Self::Head,
            },
            Self::Finger(s, _, 0) => Self::Limb(s, Hand),
            Self::Finger(s, f, p) => Self::Finger(s, f, p - 1),
        })
    }

    /// Whether Unity needs the bone for a humanoid avatar.
    pub fn required(self) -> bool {
        use Limb::*;
        match self {
            Self::Hips | Self::Spine | Self::Head => true,
            Self::Limb(_, l) => {
                matches!(l, UpperArm | LowerArm | Hand | UpperLeg | LowerLeg | Foot)
            }
            _ => false,
        }
    }

    /// Every human bone, parents before children.
    pub fn all() -> Vec<Self> {
        use Limb::*;
        let mut v = vec![
            Self::Hips,
            Self::Spine,
            Self::Chest,
            Self::UpperChest,
            Self::Neck,
            Self::Head,
            Self::Jaw,
        ];
        for s in SIDES {
            v.extend(
                [
                    Eye, Shoulder, UpperArm, LowerArm, Hand, UpperLeg, LowerLeg, Foot, Toes,
                ]
                .map(|l| Self::Limb(s, l)),
            );
            for f in FINGERS {
                v.extend((0..3).map(|p| Self::Finger(s, f, p)));
            }
        }
        v
    }
}

/// Unity human bone -> bone name of the armature.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HumanoidMap {
    bones: BTreeMap<HumanBone, String>,
}

impl HumanoidMap {
    pub fn get(&self, bone: HumanBone) -> Option<&str> {
        self.bones.get(&bone).map(String::as_str)
    }

    /// The mapping in a fixed order.
    pub fn iter(&self) -> impl Iterator<Item = (HumanBone, &str)> {
        self.bones.iter().map(|(h, b)| (*h, b.as_str()))
    }

    pub fn len(&self) -> usize {
        self.bones.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }
}

/// A bone name taken apart: side and the rest, lower case without separators.
#[derive(Debug, PartialEq, Eq)]
struct Parsed {
    side: Option<Side>,
    core: String,
}

/// Name parts dropped when they are not the last part (rig prefixes: VRM `J_Bip_C_`, Rigify `DEF-`).
const PREFIX_PARTS: &[&str] = &["j", "bip", "c", "def", "adj"];

fn parse(name: &str) -> Parsed {
    let raw: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    let mut side = None;
    let mut parts: Vec<String> = Vec::new();
    let n = raw.len();
    for (i, t) in raw.iter().enumerate() {
        let lower = t.to_lowercase();
        match lower.as_str() {
            "l" | "left" => side = Some(Side::Left),
            "r" | "right" => side = Some(Side::Right),
            p if i + 1 < n
                && (PREFIX_PARTS.contains(&p)
                    || p.starts_with("mixamorig")
                    || p == "valvebiped"
                    || p.starts_with("bip0")) => {}
            _ => parts.push(lower),
        }
    }
    let mut core = parts.concat();
    if side.is_none() {
        // `LeftUpLeg`, `UpperArmLeft`, `UpperArmL` (side glued to the name).
        let last = raw.last().copied().unwrap_or("");
        for (word, s) in [("left", Side::Left), ("right", Side::Right)] {
            if let Some(rest) = core.strip_prefix(word).filter(|r| !r.is_empty()) {
                side = Some(s);
                core = rest.to_owned();
                break;
            }
            if let Some(rest) = core.strip_suffix(word).filter(|r| !r.is_empty()) {
                side = Some(s);
                core = rest.to_owned();
                break;
            }
        }
        if side.is_none() {
            let b = last.as_bytes();
            if b.len() > 1 && b[b.len() - 2].is_ascii_lowercase() {
                let s = match b[b.len() - 1] {
                    b'L' => Some(Side::Left),
                    b'R' => Some(Side::Right),
                    _ => None,
                };
                if s.is_some() {
                    side = s;
                    core.pop();
                }
            }
        }
    }
    Parsed { side, core }
}

/// Known names of the bones Unity has once, best first.
fn center_aliases(bone: HumanBone) -> &'static [&'static str] {
    match bone {
        HumanBone::Hips => &["hips", "hip", "pelvis"],
        HumanBone::Neck => &["neck", "neck0", "neck00", "neck1", "neck01"],
        HumanBone::Head => &["head"],
        HumanBone::Jaw => &["jaw"],
        _ => &[],
    }
}

/// Known names of the bones Unity has per side, best first. `leg` is the upper leg (MMD) unless an `upleg` /
/// `thigh` is there (Mixamo), then it is the lower leg.
fn limb_aliases(limb: Limb) -> &'static [&'static str] {
    match limb {
        Limb::Shoulder => &["shoulder", "clavicle", "collarbone", "collar"],
        Limb::UpperArm => &["upperarm", "uparm", "arm"],
        Limb::LowerArm => &["lowerarm", "lowarm", "forearm", "elbow"],
        Limb::Hand => &["hand", "wrist"],
        Limb::UpperLeg => &["upperleg", "upleg", "thigh", "leg"],
        Limb::LowerLeg => &["lowerleg", "lowleg", "calf", "shin", "knee", "leg"],
        Limb::Foot => &["foot", "ankle"],
        Limb::Toes => &["toes", "toe", "toebase", "ball"],
        Limb::Eye => &["eye", "faceeye"],
    }
}

/// `(finger, number)` of a finger bone name core: `thumb1`, `handindex2`, `findex01`, `littlefinger3`,
/// `middleproximal`, `pinky02`. Metacarpals and unnumbered names are not finger bones.
fn parse_finger(core: &str) -> Option<(Finger, u32)> {
    let s = core.strip_prefix("hand").unwrap_or(core);
    let words = [
        ("thumb", Finger::Thumb),
        ("index", Finger::Index),
        ("middle", Finger::Middle),
        ("ring", Finger::Ring),
        ("little", Finger::Little),
        ("pinky", Finger::Little),
        ("pinkie", Finger::Little),
    ];
    for (word, finger) in words {
        let rest = s
            .strip_prefix(word)
            .or_else(|| s.strip_prefix('f').and_then(|r| r.strip_prefix(word)));
        let Some(rest) = rest else { continue };
        let rest = rest.strip_prefix("finger").unwrap_or(rest);
        let n = match rest {
            "proximal" | "prox" => 1,
            "intermediate" | "inter" | "middle" => 2,
            "distal" | "dist" => 3,
            d if !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) => d.parse().ok()?,
            _ => return None,
        };
        return Some((finger, n));
    }
    None
}

/// `Some(n)` for `spine`, `spine1`, `spine_02` (`None` for `spine` is 0).
fn spine_number(core: &str) -> Option<u32> {
    let rest = core.strip_prefix("spine")?;
    if rest.is_empty() {
        Some(0)
    } else if rest.bytes().all(|b| b.is_ascii_digit()) {
        rest.parse().ok()
    } else {
        None
    }
}

fn warning(severity: Severity, code: &str, args: &[(&str, String)], bone: Option<&str>) -> Warning {
    Warning {
        severity,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
        subject: bone.map(|b| Subject::Bone { name: b.to_owned() }),
    }
}

/// Maps the armature's bones to Unity's human bones. `None` when a required bone can't be mapped; the warnings
/// say why (and which optional bones were left out).
pub fn map_humanoid(armature: &Armature) -> (Option<HumanoidMap>, Vec<Warning>) {
    let index: HashMap<&str, usize> = armature
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| (b.name.as_str(), i))
        .collect();
    let parent: Vec<Option<usize>> = armature
        .bones
        .iter()
        .map(|b| b.parent.as_deref().and_then(|p| index.get(p).copied()))
        .collect();
    let is_ancestor = |a: usize, mut b: usize| {
        // Guard against parent cycles in hand-edited data.
        for _ in 0..parent.len() {
            match parent[b] {
                Some(p) if p == a => return true,
                Some(p) => b = p,
                None => return false,
            }
        }
        false
    };
    let depth = |mut b: usize| {
        let mut d = 0;
        while let Some(p) = parent[b] {
            d += 1;
            b = p;
            if d > parent.len() {
                break;
            }
        }
        d
    };
    let parsed: Vec<Parsed> = armature.bones.iter().map(|b| parse(&b.name)).collect();
    let name = |i: usize| armature.bones[i].name.as_str();

    let mut found: BTreeMap<HumanBone, usize> = BTreeMap::new();
    let mut taken = vec![false; armature.bones.len()];
    // Human bone -> the bones that matched it equally well.
    let mut ambiguous: BTreeMap<HumanBone, Vec<usize>> = BTreeMap::new();

    let mut pick = |bone: HumanBone,
                    side: Option<Side>,
                    aliases: &[&str],
                    found: &mut BTreeMap<HumanBone, usize>,
                    taken: &mut [bool]| {
        for alias in aliases {
            let hits: Vec<usize> = (0..parsed.len())
                .filter(|&i| !taken[i] && parsed[i].side == side && parsed[i].core == *alias)
                .collect();
            match hits.len() {
                0 => continue,
                1 => {
                    found.insert(bone, hits[0]);
                    taken[hits[0]] = true;
                }
                _ => {
                    ambiguous.insert(bone, hits);
                }
            }
            return;
        }
    };

    for bone in [
        HumanBone::Hips,
        HumanBone::Neck,
        HumanBone::Head,
        HumanBone::Jaw,
    ] {
        pick(bone, None, center_aliases(bone), &mut found, &mut taken);
    }
    pick(HumanBone::Chest, None, &["chest"], &mut found, &mut taken);
    pick(
        HumanBone::UpperChest,
        None,
        &["upperchest"],
        &mut found,
        &mut taken,
    );
    for s in SIDES {
        for limb in [
            Limb::Shoulder,
            Limb::UpperArm,
            Limb::LowerArm,
            Limb::Hand,
            Limb::UpperLeg,
            Limb::LowerLeg,
            Limb::Foot,
            Limb::Toes,
            Limb::Eye,
        ] {
            pick(
                HumanBone::Limb(s, limb),
                Some(s),
                limb_aliases(limb),
                &mut found,
                &mut taken,
            );
        }
    }

    // Spine chain: numbered spine bones in hierarchy order fill Spine, then Chest and UpperChest unless those
    // are named.
    let mut spines: Vec<(u32, usize)> = (0..parsed.len())
        .filter(|&i| !taken[i] && parsed[i].side.is_none())
        .filter_map(|i| spine_number(&parsed[i].core).map(|n| (n, i)))
        .collect();
    spines.sort_by_key(|&(n, i)| (depth(i), n));
    let chain = spines.windows(2).all(|w| is_ancestor(w[0].1, w[1].1));
    if !chain {
        ambiguous.insert(HumanBone::Spine, spines.iter().map(|s| s.1).collect());
    } else {
        let mut slots = vec![HumanBone::Spine];
        if !found.contains_key(&HumanBone::Chest) && !ambiguous.contains_key(&HumanBone::Chest) {
            slots.push(HumanBone::Chest);
            if !found.contains_key(&HumanBone::UpperChest)
                && !ambiguous.contains_key(&HumanBone::UpperChest)
            {
                slots.push(HumanBone::UpperChest);
            }
        }
        for (slot, (_, i)) in slots.into_iter().zip(&spines) {
            found.insert(slot, *i);
            taken[*i] = true;
        }
    }

    // Fingers: the first three numbers per finger (Mixamo's 4th is the tip, Cats starts at 0).
    for s in SIDES {
        for f in FINGERS {
            let mut hits: Vec<(u32, usize)> = (0..parsed.len())
                .filter(|&i| !taken[i] && parsed[i].side == Some(s))
                .filter_map(|i| match parse_finger(&parsed[i].core) {
                    Some((ff, n)) if ff == f => Some((n, i)),
                    _ => None,
                })
                .collect();
            hits.sort();
            if hits.windows(2).any(|w| w[0].0 == w[1].0) {
                ambiguous.insert(
                    HumanBone::Finger(s, f, 0),
                    hits.iter().map(|h| h.1).collect(),
                );
                continue;
            }
            for (p, (_, i)) in hits.iter().take(3).enumerate() {
                found.insert(HumanBone::Finger(s, f, p as u8), *i);
                taken[*i] = true;
            }
        }
    }

    let mut warnings = Vec::new();
    let mut failed = false;
    let severity = |b: HumanBone| {
        if b.required() {
            Severity::Warning
        } else {
            Severity::Info
        }
    };
    for (bone, hits) in &ambiguous {
        failed |= bone.required();
        warnings.push(warning(
            severity(*bone),
            "warn-humanoid-ambiguous-bone",
            &[
                ("bone", bone.unity_name()),
                (
                    "names",
                    hits.iter().map(|&i| name(i)).collect::<Vec<_>>().join(", "),
                ),
            ],
            None,
        ));
    }

    // Hierarchy: every bone below the nearest mapped bone of its Unity parent chain.
    let mut mapped: BTreeMap<HumanBone, usize> = BTreeMap::new();
    for bone in HumanBone::all() {
        let Some(&i) = found.get(&bone) else {
            if bone.required() && !ambiguous.contains_key(&bone) {
                failed = true;
                warnings.push(warning(
                    Severity::Warning,
                    "warn-humanoid-missing-bone",
                    &[("bone", bone.unity_name())],
                    None,
                ));
            }
            continue;
        };
        let mut up = bone.parent();
        while let Some(p) = up {
            if mapped.contains_key(&p) {
                break;
            }
            up = p.parent();
        }
        // Unity needs Chest under an UpperChest, and the previous phalanx under a finger's next one.
        let needs_direct = match bone {
            HumanBone::UpperChest => Some(HumanBone::Chest),
            HumanBone::Finger(s, f, p) if p > 0 => Some(HumanBone::Finger(s, f, p - 1)),
            _ => None,
        };
        let missing_direct = needs_direct.is_some_and(|d| !mapped.contains_key(&d));
        let parent_ok = up.is_none_or(|p| is_ancestor(mapped[&p], i));
        if parent_ok && !missing_direct {
            mapped.insert(bone, i);
            continue;
        }
        failed |= bone.required();
        let parent_name = needs_direct.filter(|_| missing_direct).or(up);
        warnings.push(warning(
            severity(bone),
            "warn-humanoid-wrong-parent",
            &[
                ("bone", bone.unity_name()),
                ("name", name(i).to_owned()),
                (
                    "parent",
                    parent_name.map(HumanBone::unity_name).unwrap_or_default(),
                ),
            ],
            Some(name(i)),
        ));
    }

    if failed {
        warnings.push(warning(
            Severity::Warning,
            "warn-humanoid-not-mapped",
            &[("armature", armature.name.clone())],
            None,
        ));
        return (None, warnings);
    }
    let bones = mapped
        .into_iter()
        .map(|(h, i)| (h, name(i).to_owned()))
        .collect();
    (Some(HumanoidMap { bones }), warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str) -> (Option<Side>, String) {
        let r = parse(name);
        (r.side, r.core)
    }

    #[test]
    fn parses_names() {
        let l = Some(Side::Left);
        let r = Some(Side::Right);
        assert_eq!(p("Hips"), (None, "hips".into()));
        assert_eq!(p("mixamorig:LeftUpLeg"), (l, "upleg".into()));
        assert_eq!(p("mixamorig:RightHandThumb1"), (r, "handthumb1".into()));
        assert_eq!(p("J_Bip_C_UpperChest"), (None, "upperchest".into()));
        assert_eq!(p("J_Bip_L_LowerArm"), (l, "lowerarm".into()));
        assert_eq!(p("ValveBiped.Bip01_R_Forearm"), (r, "forearm".into()));
        assert_eq!(p("upperarm_l"), (l, "upperarm".into()));
        assert_eq!(p("spine_02"), (None, "spine02".into()));
        assert_eq!(p("DEF-upper_arm.L"), (l, "upperarm".into()));
        assert_eq!(p("f_index.01.R"), (r, "findex01".into()));
        assert_eq!(p("Left knee"), (l, "knee".into()));
        assert_eq!(p("IndexFinger1_L"), (l, "indexfinger1".into()));
        assert_eq!(p("UpperArmR"), (r, "upperarm".into()));
        assert_eq!(p("HandLeft"), (l, "hand".into()));
        // A lone `L` / `R` part is a side, a plain word ending in `l` is not.
        assert_eq!(p("Ball"), (None, "ball".into()));
        assert_eq!(p("Pupil"), (None, "pupil".into()));
    }

    #[test]
    fn parses_fingers() {
        assert_eq!(parse_finger("thumb0"), Some((Finger::Thumb, 0)));
        assert_eq!(parse_finger("handindex3"), Some((Finger::Index, 3)));
        assert_eq!(parse_finger("findex01"), Some((Finger::Index, 1)));
        assert_eq!(parse_finger("littlefinger2"), Some((Finger::Little, 2)));
        assert_eq!(parse_finger("pinky03"), Some((Finger::Little, 3)));
        assert_eq!(parse_finger("ringproximal"), Some((Finger::Ring, 1)));
        assert_eq!(parse_finger("indexmetacarpal"), None);
        assert_eq!(parse_finger("thumb"), None);
        assert_eq!(parse_finger("hand"), None);
    }

    #[test]
    fn unity_names() {
        assert_eq!(
            HumanBone::Limb(Side::Left, Limb::UpperArm).unity_name(),
            "LeftUpperArm"
        );
        assert_eq!(
            HumanBone::Finger(Side::Right, Finger::Little, 2).unity_name(),
            "Right Little Distal"
        );
        assert_eq!(HumanBone::all().len(), 55);
        assert_eq!(HumanBone::all().iter().filter(|b| b.required()).count(), 15);
    }
}
