//! Humanoid bone mapping from bone names (doc/generation/build.md, avatar setup).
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
    /// The metacarpal of a finger other than the thumb (Resonite's fourth finger bone; Unity has none, and
    /// Unity's first thumb bone is Resonite's thumb metacarpal).
    metacarpals: BTreeMap<(Side, Finger), String>,
}

impl HumanoidMap {
    pub fn get(&self, bone: HumanBone) -> Option<&str> {
        self.bones.get(&bone).map(String::as_str)
    }

    /// The metacarpal of `finger` (never the thumb's: see [`HumanoidMap::metacarpals`]).
    pub fn metacarpal(&self, side: Side, finger: Finger) -> Option<&str> {
        self.metacarpals.get(&(side, finger)).map(String::as_str)
    }

    /// The mapping in a fixed order.
    pub fn iter(&self) -> impl Iterator<Item = (HumanBone, &str)> {
        self.bones.iter().map(|(h, b)| (*h, b.as_str()))
    }

    /// The metacarpals in a fixed order.
    pub fn metacarpals(&self) -> impl Iterator<Item = ((Side, Finger), &str)> {
        self.metacarpals.iter().map(|(k, b)| (*k, b.as_str()))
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
        HumanBone::Hips => &["hips", "hip", "pelvis", "root"],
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
        Limb::UpperArm => &["upperarm", "uparm", "arm", "bicep"],
        Limb::LowerArm => &["lowerarm", "lowarm", "forearm", "elbow"],
        Limb::Hand => &["hand", "wrist", "palm"],
        Limb::UpperLeg => &["upperleg", "upleg", "thigh", "hip", "leg"],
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

/// Resonite leaves a bone out of IK when its name holds `<NoIK>` (any case); its children still count.
fn no_ik(name: &str) -> bool {
    name.to_lowercase().contains("<noik>")
}

/// The words of a bone name, lower case: split at separators, between letters and digits and before an upper
/// case letter after a lower case one (`LeftHandIndex1` -> left, hand, index, 1; `Index-finger-base.L` ->
/// index, finger, base, l).
fn words(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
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
            let split = (p.is_ascii_digit() != c.is_ascii_digit())
                || (p.is_lowercase() && c.is_uppercase());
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

/// The finger a bone is named for, by its words, as Resonite's importer finds it (`NameToFingerType`, wiki
/// "Humanoid rig requirements for IK"), plus `pinkie`. Metacarpals count as their finger.
fn finger_of_words(words: &[String]) -> Option<Finger> {
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    if has(&["thumb", "th", "thm", "thmb"]) {
        Some(Finger::Thumb)
    } else if has(&["index", "point", "in", "ind"]) {
        Some(Finger::Index)
    } else if has(&["middle", "mid", "mi"]) {
        Some(Finger::Middle)
    } else if has(&["ring", "ri", "rin"]) {
        Some(Finger::Ring)
    } else if has(&["pinky", "little", "pi", "pin", "pnk", "pinkie"]) {
        Some(Finger::Little)
    } else {
        None
    }
}

/// The finger a bone name core is named for, glued words too (`handindex2`, `fmiddle`, `thumb0`), for rigs
/// whose names Resonite's word split doesn't take apart.
fn finger_of_core(core: &str) -> Option<Finger> {
    let s = core.strip_prefix("hand").unwrap_or(core);
    [
        ("thumb", Finger::Thumb),
        ("index", Finger::Index),
        ("middle", Finger::Middle),
        ("ring", Finger::Ring),
        ("little", Finger::Little),
        ("pinky", Finger::Little),
        ("pinkie", Finger::Little),
    ]
    .into_iter()
    .find(|(word, _)| {
        s.starts_with(word) || s.strip_prefix('f').is_some_and(|r| r.starts_with(word))
    })
    .map(|(_, f)| f)
}

/// The fingers below `hand`, as Resonite finds them: each chain of two or more free bones starting at a child of
/// the hand (a `<NoIK>` bone is skipped over to its children; a chain ends where it branches) is a finger. The
/// chains are told apart by their names (words, Resonite's list; then glued names like `handindex2`); when that
/// doesn't give every chain its own finger and there are exactly five, by the hand's shape: the thumb's knuckle
/// is the one nearest the wrist along the hand, and index, middle, ring, little follow by their distance from it.
/// `None` when the hand can't be told: no thumb or fewer than three fingers.
fn hand_fingers(
    armature: &Armature,
    parent: &[Option<usize>],
    no_ik: &[bool],
    taken: &[bool],
    hand: usize,
) -> Option<Vec<(Finger, Vec<usize>)>> {
    fn kids(parent: &[Option<usize>], no_ik: &[bool], of: usize, out: &mut Vec<usize>) {
        for (j, p) in parent.iter().enumerate() {
            if *p == Some(of) {
                if no_ik[j] {
                    kids(parent, no_ik, j, out);
                } else {
                    out.push(j);
                }
            }
        }
    }
    let free_kids = |of: usize| {
        let mut out = Vec::new();
        kids(parent, no_ik, of, &mut out);
        out.retain(|j| !taken[*j]);
        out
    };
    let chains: Vec<Vec<usize>> = free_kids(hand)
        .into_iter()
        .map(|start| {
            let mut chain = vec![start];
            loop {
                let next = free_kids(*chain.last().unwrap());
                if next.len() != 1 || chain.len() > parent.len() {
                    break;
                }
                chain.push(next[0]);
            }
            chain
        })
        .filter(|c| c.len() >= 2)
        .collect();

    let named = |chain: &[usize]| {
        chain
            .iter()
            .find_map(|i| finger_of_words(&words(&armature.bones[*i].name)))
            .or_else(|| {
                chain
                    .iter()
                    .find_map(|i| finger_of_core(&parse(&armature.bones[*i].name).core))
            })
    };
    let by_name: Vec<(Finger, Vec<usize>)> = chains
        .iter()
        .filter_map(|c| named(c).map(|f| (f, c.clone())))
        .collect();
    let distinct = by_name
        .iter()
        .map(|(f, _)| *f)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        == by_name.len();
    let enough = |fingers: &[(Finger, Vec<usize>)]| {
        fingers.len() >= 3 && fingers.iter().any(|(f, _)| *f == Finger::Thumb)
    };
    if distinct && by_name.len() == chains.len() && enough(&by_name) {
        return Some(by_name);
    }
    if chains.len() == 5 {
        let head = |i: usize| armature.bones[i].head;
        let wrist = head(hand);
        // the knuckle: the second bone's head (a metacarpal starts near the wrist on every finger)
        let knuckles: Vec<[f32; 3]> = chains.iter().map(|c| head(c[1])).collect();
        let mean = knuckles.iter().fold([0.0f32; 3], |a, k| {
            [a[0] + k[0] / 5.0, a[1] + k[1] / 5.0, a[2] + k[2] / 5.0]
        });
        let along = sub3(mean, wrist);
        if dot3(along, along) > 1e-12 {
            let reach = |k: [f32; 3]| dot3(sub3(k, wrist), along);
            let thumb = (0..5)
                .min_by(|a, b| reach(knuckles[*a]).total_cmp(&reach(knuckles[*b])))
                .unwrap();
            let mut rest: Vec<usize> = (0..5).filter(|i| *i != thumb).collect();
            let from_thumb = |i: usize| {
                let d = sub3(knuckles[i], knuckles[thumb]);
                dot3(d, d)
            };
            rest.sort_by(|a, b| from_thumb(*a).total_cmp(&from_thumb(*b)));
            let order = [Finger::Index, Finger::Middle, Finger::Ring, Finger::Little];
            let mut out = vec![(Finger::Thumb, chains[thumb].clone())];
            out.extend(
                order
                    .into_iter()
                    .zip(rest)
                    .map(|(f, i)| (f, chains[i].clone())),
            );
            return Some(out);
        }
    }
    // names that tell some fingers apart: the named ones, when they are enough
    if distinct && enough(&by_name) {
        return Some(by_name);
    }
    None
}

/// A finger chain starts with a metacarpal: named so, or (three bones or more) its first bone starts near the
/// wrist rather than at the knuckle: nearer the hand's head than half the way to the second bone.
fn is_metacarpal(armature: &Armature, hand: usize, chain: &[usize]) -> bool {
    if named_metacarpal(&words(&armature.bones[chain[0]].name)) {
        return true;
    }
    if chain.len() < 3 {
        return false;
    }
    let head = |i: usize| armature.bones[i].head;
    let d = |a: [f32; 3], b: [f32; 3]| {
        let v = sub3(a, b);
        dot3(v, v).sqrt()
    };
    let (first, second) = (d(head(chain[0]), head(hand)), d(head(chain[1]), head(hand)));
    second > 1e-6 && first < 0.5 * second
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A finger bone is named as a metacarpal.
fn named_metacarpal(words: &[String]) -> bool {
    words
        .iter()
        .any(|w| w.contains("metacarpal") || w == "meta" || w == "mc")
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
    let m = mapping(armature);
    if m.failed {
        return (None, m.warnings);
    }
    let mut warnings = m.warnings;
    // after the rest: a hand that can't be posed matters only once the rig maps
    warnings.extend(m.hand_warnings);
    (Some(m.map), warnings)
}

/// The bones that map even when the rig as a whole doesn't (a required bone missing, ambiguous or misplaced):
/// every bone that passes the same name and hierarchy checks as in [`map_humanoid`]. For matching the bones of
/// two rigs whose names differ (additional models, task 044), where a partial rig (a shirt's upper body) is
/// normal.
///
/// A leg the names don't give whole (upper leg, lower leg and foot all mapped) is then taken from the rig's shape
/// ([`legs_by_shape`], task 055): clothing rigs are often named carelessly (`Right_leg` > `Left_knee` >
/// `Left_Foot`), and a leaf `Hip_R` must not stand in for the upper leg.
pub fn humanoid_bones(armature: &Armature) -> HumanoidMap {
    let main = without_added(armature);
    let mut map = mapping(&main).map;
    legs_by_shape(&main, &mut map);
    map
}

/// The armature without the bones additional models added (the main model defines the humanoid, task 043).
fn without_added(armature: &Armature) -> Armature {
    Armature {
        name: armature.name.clone(),
        bones: armature
            .bones
            .iter()
            .filter(|b| !armature.added_bones.contains_key(&b.name))
            .cloned()
            .collect(),
        added_bones: Default::default(),
    }
}

/// Fills a side's leg from the rig's shape when the names left it incomplete: below the hips (through `<NoIK>`
/// bones), on that side, the child whose bones reach lowest (the foot is the lowest part of a leg), and down
/// from it the path to its lowest bone: upper leg, lower leg, foot and, if there is a fourth bone, toes. The side
/// is the one of the bones the names mapped (Blender's left is +X when none did). Needs the hips, a path of three
/// bones or more ending lower than it starts, and none of its bones mapped elsewhere; otherwise nothing changes.
fn legs_by_shape(armature: &Armature, map: &mut HumanoidMap) {
    use Limb::{Foot, LowerLeg, Toes, UpperLeg};
    let index: HashMap<&str, usize> = armature
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| (b.name.as_str(), i))
        .collect();
    let Some(&hips) = map.get(HumanBone::Hips).and_then(|h| index.get(h)) else {
        return;
    };
    let n = armature.bones.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, b) in armature.bones.iter().enumerate() {
        if let Some(p) = b.parent.as_deref().and_then(|p| index.get(p)) {
            children[*p].push(i);
        }
    }
    let head = |i: usize| armature.bones[i].head;
    // the lowest head in each bone's subtree, and the child leading to it
    fn lowest(
        i: usize,
        children: &[Vec<usize>],
        z: &dyn Fn(usize) -> f32,
        depth: usize,
    ) -> (f32, Option<usize>) {
        let mut best = (z(i), None);
        if depth > children.len() {
            return best;
        }
        for &c in &children[i] {
            let (cz, _) = lowest(c, children, z, depth + 1);
            if cz < best.0 || best.1.is_none() && cz <= best.0 {
                best = (cz, Some(c));
            }
        }
        best
    }
    let z = |i: usize| head(i)[2];
    // which way is left: the side-mapped bones vote (x against the hips)
    let hx = head(hips)[0];
    let mut vote = 0i32;
    for (h, b) in map.iter() {
        let side = match h {
            HumanBone::Limb(s, _) | HumanBone::Finger(s, _, _) => s,
            _ => continue,
        };
        let Some(&i) = index.get(b) else { continue };
        let dx = head(i)[0] - hx;
        if dx.abs() > 1e-4 {
            vote += i32::from((dx > 0.0) == (side == Side::Left)) * 2 - 1;
        }
    }
    let left_sign = if vote < 0 { -1.0 } else { 1.0 };
    // the hips' children, `<NoIK>` bones skipped over
    let mut starts = Vec::new();
    let mut stack = children[hips].clone();
    while let Some(c) = stack.pop() {
        if no_ik(&armature.bones[c].name) {
            stack.extend(children[c].iter().copied());
        } else {
            starts.push(c);
        }
    }
    let name = |i: usize| armature.bones[i].name.clone();
    for side in SIDES {
        let slots = [UpperLeg, LowerLeg, Foot, Toes].map(|l| HumanBone::Limb(side, l));
        if slots[..3].iter().all(|s| map.get(*s).is_some()) {
            continue;
        }
        let sign = if side == Side::Left {
            left_sign
        } else {
            -left_sign
        };
        let Some(start) = starts
            .iter()
            .copied()
            .filter(|&c| (head(c)[0] - hx) * sign > 1e-4)
            .min_by(|a, b| {
                lowest(*a, &children, &z, 0)
                    .0
                    .total_cmp(&lowest(*b, &children, &z, 0).0)
            })
        else {
            continue;
        };
        let mut path = vec![start];
        while let (_, Some(next)) = lowest(*path.last().unwrap(), &children, &z, 0) {
            if path.len() > n {
                break;
            }
            path.push(next);
        }
        if path.len() < 3 || z(path[2]) >= z(path[0]) {
            continue;
        }
        let leg: Vec<String> = path.iter().take(4).map(|i| name(*i)).collect();
        let elsewhere = map
            .iter()
            .any(|(h, b)| !slots.contains(&h) && leg.iter().any(|l| l == b));
        if elsewhere {
            continue;
        }
        for s in slots {
            map.bones.remove(&s);
        }
        for (s, b) in slots.into_iter().zip(leg) {
            map.bones.insert(s, b);
        }
    }
}

/// What [`mapping`] found.
struct Mapping {
    /// The bones that passed every check.
    map: HumanoidMap,
    warnings: Vec<Warning>,
    /// Hands that can't be posed (said only once the rig maps).
    hand_warnings: Vec<Warning>,
    /// A required bone is missing, ambiguous or misplaced: the rig does not map.
    failed: bool,
}

fn mapping(armature: &Armature) -> Mapping {
    // The main model defines the humanoid: bones an additional model added are left out (task 043).
    if !armature.added_bones.is_empty() {
        let main = Armature {
            name: armature.name.clone(),
            bones: armature
                .bones
                .iter()
                .filter(|b| !armature.added_bones.contains_key(&b.name))
                .cloned()
                .collect(),
            added_bones: Default::default(),
        };
        return mapping(&main);
    }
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
    // `<NoIK>` bones are never mapped (their children are)
    let no_ik_bone: Vec<bool> = armature.bones.iter().map(|b| no_ik(&b.name)).collect();
    let mut taken = no_ik_bone.clone();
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

    // Fingers, as Resonite finds them (wiki "Humanoid rig requirements for IK"): every chain of two or more bones
    // below the hand is a finger (`<NoIK>` bones skipped over), named by its words; with five chains whose names
    // don't tell them apart, by the hand's shape. See `hand_fingers`. Otherwise by number: the first three numbers
    // per finger (Cats starts at 0).
    let mut metacarpals: BTreeMap<(Side, Finger), usize> = BTreeMap::new();
    let mut hand_warnings: Vec<Warning> = Vec::new();
    for s in SIDES {
        let Some(hand) = found.get(&HumanBone::Limb(s, Limb::Hand)).copied() else {
            continue;
        };
        if let Some(fingers) = hand_fingers(armature, &parent, &no_ik_bone, &taken, hand) {
            for (f, chain) in fingers {
                let meta = f != Finger::Thumb && is_metacarpal(armature, hand, &chain);
                let phalanges = if meta { &chain[1..] } else { &chain[..] };
                if meta {
                    metacarpals.insert((s, f), chain[0]);
                    taken[chain[0]] = true;
                }
                // the first three: a fourth is the tip (Mixamo's `Index4`)
                for (p, i) in phalanges.iter().take(3).enumerate() {
                    found.insert(HumanBone::Finger(s, f, p as u8), *i);
                    taken[*i] = true;
                }
            }
            continue;
        }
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
    // Resonite poses a hand with a thumb and at least three fingers of two bones or more; a hand with some finger
    // bones but not those is said so (one without any has nothing to fix)
    for s in SIDES {
        let Some(&hand) = found.get(&HumanBone::Limb(s, Limb::Hand)) else {
            continue;
        };
        let first = |f: Finger| {
            metacarpals
                .get(&(s, f))
                .or_else(|| found.get(&HumanBone::Finger(s, f, 0)))
                .copied()
        };
        let bones = |f: Finger| {
            (0..3)
                .filter(|p| found.contains_key(&HumanBone::Finger(s, f, *p)))
                .count()
                + usize::from(metacarpals.contains_key(&(s, f)))
        };
        let any = FINGERS.iter().any(|f| bones(*f) > 0);
        let posable = FINGERS.iter().filter(|f| bones(**f) >= 2).count();
        if any && (posable < 3 || bones(Finger::Thumb) < 2) {
            let fingers: Vec<&str> = FINGERS.iter().filter_map(|f| first(*f)).map(name).collect();
            hand_warnings.push(warning(
                Severity::Info,
                "warn-humanoid-hand-not-posed",
                &[
                    ("hand", name(hand).to_owned()),
                    ("fingers", fingers.join(", ")),
                ],
                Some(name(hand)),
            ));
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
    }
    let bones = mapped
        .into_iter()
        .map(|(h, i)| (h, name(i).to_owned()))
        .collect();
    let metacarpals = metacarpals
        .into_iter()
        .map(|(k, i)| (k, name(i).to_owned()))
        .collect();
    Mapping {
        map: HumanoidMap { bones, metacarpals },
        warnings,
        hand_warnings,
        failed,
    }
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
