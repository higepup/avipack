//! Matching the read avatar's slots to the project's (task 135; doc/resonite_link.md, matching for the comparison):
//! exact path first, then per slot the evidence that survives a rename, each match with a score. The read is then
//! re-keyed into the project's paths ([`Aligned`]), so every module compares and plans on paths that line up,
//! while the ResoniteLink ids (and so the write guard) stay the read's.
//!
//! Passes, in this order, each only on slots no earlier pass matched:
//! 1. **by hand**: the user's links for this session ([`Link`]), 100 %
//! 2. **exact**: the same path, 100 %
//! 3. **name**: the same name (case and rich text tags aside), level by level from the root, the
//!    best candidates first; scored by the name, the place (the parent matched to the candidate's parent; else the
//!    nearest matched ancestor above it, so renamed, inserted or removed slots in between cost little), the
//!    component types, the modules' evidence (a chain's bone names, a mesh's material names) and the children's
//!    names
//! 4. **renamed parents**: a slot whose matched children (at least half) sit under one world slot is that slot,
//!    scored as in 3 (its name counts against it)
//! 5. **evidence**: slots with components (a renamed mesh) whose types match, scored as in 3 with the name's
//!    likeness instead of its equality
//!
//! Toggle logic has the names of the meshes and bones it is about (a toggle `Tail`), so passes 3 and 5 match a
//! project slot that holds nothing but logic only to a world slot with logic of its own (`Matching::may_pair`).
//!
//! A guess scores at most 99 %. Every guess is scored again at the end, once every parent is known.

use std::collections::{BTreeSet, HashMap, HashSet};

use avipack_core::resonite::expected::{ComponentKey, Key, KeyedTree, Val};

use super::Module;
use crate::live::{LiveAvatar, OUTSIDE};

/// Guessed matches below this are flagged before a Send writes them.
pub const GUESS_THRESHOLD: u8 = 90;

/// The lowest score a guess is taken at.
const ACCEPT: f64 = 0.6;

/// The components toggle logic is made of (without their type argument).
const LOGIC: &[&str] = &[
    "ValueField",
    "ValueCopy",
    "BooleanValueDriver",
    "ValueEqualityDriver",
    "ValueMultiplexer",
    "AssetMultiplexer",
];

/// What a slot is to the toggle logic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Logic {
    /// It has components, and all of them are [`LOGIC`].
    Slot,
    /// No components, and every branch below it ends in a [`Logic::Slot`] (a menu folder). Never a skinned bone.
    Folder,
    #[default]
    No,
}

/// How a match was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum How {
    Exact,
    Guessed,
    ByHand,
}

/// A match's score: 0-100 % and how it was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Score {
    pub percent: u8,
    pub how: How,
}

impl Score {
    pub const EXACT: Score = Score {
        percent: 100,
        how: How::Exact,
    };
    pub const BY_HAND: Score = Score {
        percent: 100,
        how: How::ByHand,
    };

    /// A guess below [`GUESS_THRESHOLD`].
    pub fn flagged(self) -> bool {
        self.how == How::Guessed && self.percent < GUESS_THRESHOLD
    }

    /// The score of a thing made of several slots (a chain: its host and bones): the lowest; a guess when any part
    /// is guessed, else by hand when any is.
    pub fn combine(scores: impl IntoIterator<Item = Score>) -> Option<Score> {
        scores.into_iter().reduce(|a, b| Score {
            percent: a.percent.min(b.percent),
            how: if a.how == How::Guessed || b.how == How::Guessed {
                How::Guessed
            } else {
                a.how.max(b.how)
            },
        })
    }
}

/// A link the user made by hand: a project slot and the world slot (its path as read). Kept for the session.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Link {
    pub project: String,
    pub world: String,
    /// The components on those slots a link of a component joins (a collider); the slots themselves are not linked
    /// by it.
    pub components: Option<(ComponentKey, ComponentKey)>,
}

impl Link {
    /// Whether the two links are about the same thing on either side (a new link replaces the old one).
    pub fn same_thing(&self, other: &Link) -> bool {
        match (&self.components, &other.components) {
            (None, None) => self.project == other.project || self.world == other.world,
            (Some((p, w)), Some((op, ow))) => {
                (self.project == other.project && p == op) || (self.world == other.world && w == ow)
            }
            _ => false,
        }
    }
}

/// A component of the world that is one of the project's ([`Module::counterparts`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Counterpart {
    pub project: Key,
    /// Its key in the aligned read.
    pub world: Key,
    pub score: Score,
}

/// What a slot offers as evidence.
#[derive(Debug, Clone, Default)]
struct Profile {
    name: String,
    norm: String,
    parent: Option<String>,
    /// The ancestors' normalized names, below the root, top first.
    ancestors: Vec<String>,
    /// Component short types, sorted.
    types: Vec<String>,
    evidence: BTreeSet<String>,
    children: BTreeSet<String>,
    logic: Logic,
    /// A [`Logic::Slot`] is somewhere below it.
    logic_below: bool,
    order: usize,
}

/// The slot correspondence of one comparison.
#[derive(Debug, Clone, Default)]
pub struct Matching {
    project: HashMap<String, Profile>,
    world: HashMap<String, Profile>,
    /// Project path -> world path as read, and the score.
    pairs: HashMap<String, (String, Score)>,
    /// World path as read -> project path.
    of_world: HashMap<String, String>,
    /// Path in the aligned read -> path as read.
    read: HashMap<String, String>,
    /// The components the modules matched ([`Module::counterparts`]); `None` without an alignment.
    components: Option<HashMap<Key, (Key, Score)>>,
}

/// The read re-keyed into the project's paths, and the matching that did it.
#[derive(Debug, Clone)]
pub struct Aligned {
    pub world: LiveAvatar,
    pub matching: Matching,
}

/// A name without case and rich text tags (a `.001` suffix stays: Blender numbers the bones of a chain so).
fn normalize(name: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in name.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if tag => {}
            c => out.extend(c.to_lowercase()),
        }
    }
    out.trim().to_owned()
}

/// How alike two names are: 1 the same, 0.85 the same normalized, else the Dice coefficient of their letter pairs.
fn name_likeness(a: &Profile, b: &Profile) -> f64 {
    if a.name == b.name {
        return 1.0;
    }
    if a.norm == b.norm {
        return 0.85;
    }
    let pairs = |s: &str| {
        let c: Vec<char> = s.chars().collect();
        c.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
    };
    let (x, y) = (pairs(&a.norm), pairs(&b.norm));
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    let mut rest = y.clone();
    let mut common = 0;
    for p in &x {
        if let Some(i) = rest.iter().position(|q| q == p) {
            rest.swap_remove(i);
            common += 1;
        }
    }
    0.85 * (2 * common) as f64 / (x.len() + y.len()) as f64
}

/// Jaccard similarity; 1 when both are empty.
fn jaccard<T: Ord>(a: &BTreeSet<T>, b: &BTreeSet<T>) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    a.intersection(b).count() as f64 / a.union(b).count() as f64
}

/// Multiset Jaccard of sorted lists; 1 when both are empty.
fn jaccard_sorted(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let (mut i, mut j, mut common) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                common += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    common as f64 / (a.len() + b.len() - common) as f64
}

/// The longest common subsequence of two name lists over the longer one; 1 when both are empty.
fn lcs_ratio(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..a.len() {
        for j in 0..b.len() {
            dp[i + 1][j + 1] = if a[i] == b[j] {
                dp[i][j] + 1
            } else {
                dp[i][j + 1].max(dp[i + 1][j])
            };
        }
    }
    dp[a.len()][b.len()] as f64 / a.len().max(b.len()) as f64
}

fn profiles(tree: &KeyedTree, modules: &[&dyn Module]) -> HashMap<String, Profile> {
    let mut out: HashMap<String, Profile> = HashMap::new();
    for (order, s) in tree.slots.iter().enumerate() {
        let ancestors = match s.parent.as_deref() {
            None | Some("") => Vec::new(),
            Some(p) => out
                .get(p)
                .map(|pp| {
                    let mut a = pp.ancestors.clone();
                    a.push(pp.norm.clone());
                    a
                })
                .unwrap_or_default(),
        };
        let mut types: Vec<String> = s
            .components
            .iter()
            .map(|c| c.key.short_type().to_owned())
            .collect();
        types.sort();
        out.insert(
            s.path.clone(),
            Profile {
                name: s.name.clone(),
                norm: normalize(&s.name),
                parent: s.parent.clone(),
                ancestors,
                types,
                evidence: modules.iter().flat_map(|m| m.evidence(s, tree)).collect(),
                children: BTreeSet::new(),
                logic: Logic::No,
                logic_below: false,
                order,
            },
        );
    }
    for s in &tree.slots {
        if let Some(p) = &s.parent {
            let norm = normalize(&s.name);
            if let Some(pp) = out.get_mut(p) {
                pp.children.insert(norm);
            }
        }
    }
    mark_logic(tree, &mut out);
    out
}

/// Fills [`Profile::logic`] and [`Profile::logic_below`].
fn mark_logic(tree: &KeyedTree, profiles: &mut HashMap<String, Profile>) {
    let bones: HashSet<&str> = tree
        .slots
        .iter()
        .flat_map(|s| s.components_of("SkinnedMeshRenderer"))
        .flat_map(|c| &c.members)
        .filter_map(|(m, t)| match &t.value {
            Val::Ref(k) if m.starts_with("Bones[") => Some(k.slot.as_str()),
            _ => None,
        })
        .collect();
    // slots with a child that is no logic
    let mut mixed: HashSet<&str> = HashSet::new();
    // children before their parent
    for s in tree.slots.iter().rev() {
        let Some(p) = profiles.get_mut(&s.path) else {
            continue;
        };
        let is_logic = |t: &String| LOGIC.contains(&t.split('<').next().unwrap_or(t));
        p.logic = if !p.types.is_empty() {
            if p.types.iter().all(is_logic) {
                Logic::Slot
            } else {
                Logic::No
            }
        } else if p.logic_below
            && !mixed.contains(s.path.as_str())
            && !bones.contains(s.path.as_str())
        {
            Logic::Folder
        } else {
            Logic::No
        };
        let (logic, below) = (p.logic, p.logic_below);
        if let Some(parent) = s.parent.as_deref() {
            if logic == Logic::No {
                mixed.insert(parent);
            }
            if (logic == Logic::Slot || below)
                && let Some(pp) = profiles.get_mut(parent)
            {
                pp.logic_below = true;
            }
        }
    }
}

/// Whether `ancestor` (a path as read) is above `path`.
fn is_above(ancestor: &str, path: &str) -> bool {
    ancestor.is_empty() || path.starts_with(&format!("{ancestor}/"))
}

impl Matching {
    fn free_project(&self, p: &str) -> bool {
        !self.pairs.contains_key(p)
    }

    fn free_world(&self, w: &str) -> bool {
        !self.of_world.contains_key(w)
    }

    fn assign(&mut self, p: &str, w: &str, score: Score) {
        self.pairs.insert(p.to_owned(), (w.to_owned(), score));
        self.of_world.insert(w.to_owned(), p.to_owned());
    }

    /// Whether a guess by name or evidence may pair `p` (project path) with `w` (world path as read). Toggle logic
    /// must not take the place of the bone or mesh it is named like: a logic slot needs a component type in
    /// common, a folder of logic a slot without components that has logic below it and a child of the same name.
    fn may_pair(&self, p: &str, w: &str) -> bool {
        let (Some(pp), Some(wp)) = (self.project.get(p), self.world.get(w)) else {
            return false;
        };
        match pp.logic {
            Logic::No => true,
            Logic::Slot => pp.types.iter().any(|t| wp.types.contains(t)),
            Logic::Folder => {
                wp.types.is_empty() && wp.logic_below && !pp.children.is_disjoint(&wp.children)
            }
        }
    }

    /// The score of `p` (project path) against `w` (world path as read) with the matches made so far, 0-1.
    fn pair_score(&self, p: &str, w: &str) -> f64 {
        let (Some(pp), Some(wp)) = (self.project.get(p), self.world.get(w)) else {
            return 0.0;
        };
        0.35 * name_likeness(pp, wp)
            + 0.30 * self.place_of(pp, w, wp)
            + 0.10 * jaccard_sorted(&pp.types, &wp.types)
            + 0.15 * jaccard(&pp.evidence, &wp.evidence)
            + 0.10 * jaccard(&pp.children, &wp.children)
    }

    /// How well `w` (at `w_path` as read) sits where `p` sits: 1 when `p`'s parent is matched to `w`'s parent;
    /// else, from the nearest matched ancestor of `p`: above `w` (slots between renamed, added or removed) 0.75 to
    /// 0.9 by how alike the ancestors' names are; not above it, half the ancestors' likeness.
    fn place_of(&self, p: &Profile, w_path: &str, w: &Profile) -> f64 {
        let lcs = lcs_ratio(&p.ancestors, &w.ancestors);
        let mut up = p.parent.as_deref();
        let mut direct = true;
        while let Some(a) = up {
            if let Some((aw, _)) = self.pairs.get(a) {
                if direct && w.parent.as_deref() == Some(aw.as_str()) {
                    return 1.0;
                }
                return if is_above(aw, w_path) {
                    0.75 + 0.15 * lcs
                } else {
                    0.5 * lcs
                };
            }
            direct = false;
            up = self.project.get(a).and_then(|x| x.parent.as_deref());
        }
        0.5 * lcs
    }

    fn guess(s: f64) -> Score {
        Score {
            percent: ((s * 100.0).round() as u8).min(99),
            how: How::Guessed,
        }
    }

    /// The score of the project slot at `path`; `None` when the world has no match for it. A matching made by
    /// [`Matching::default`] (no alignment) counts everything as exact.
    pub fn score(&self, path: &str) -> Option<Score> {
        if self.project.is_empty() {
            return Some(Score::EXACT);
        }
        self.pairs.get(path).map(|(_, s)| *s)
    }

    /// The score of a thing made of these project slots: the lowest ([`Score::combine`]); `None` when one is not
    /// matched.
    pub fn score_of<'a>(&self, paths: impl IntoIterator<Item = &'a str>) -> Option<Score> {
        let scores: Option<Vec<Score>> = paths.into_iter().map(|p| self.score(p)).collect();
        Score::combine(scores?)
    }

    /// Project component -> the world's (in the aligned read) and how well it matched; `None` for a matching made by
    /// [`Matching::default`].
    pub fn components(&self) -> Option<&HashMap<Key, (Key, Score)>> {
        self.components.as_ref()
    }

    /// The path as read of a path in the aligned read.
    pub fn read_path(&self, aligned: &str) -> String {
        self.read
            .get(aligned)
            .cloned()
            .unwrap_or_else(|| aligned.to_owned())
    }

    /// How well the project slot `project` would match the world slot at `aligned` (a path in the aligned read),
    /// in percent: its score when they are the pair, else what the guess would score now (at most 99).
    pub fn candidate(&self, project: &str, aligned: &str) -> u8 {
        let w = self.read_path(aligned);
        if let Some((mw, s)) = self.pairs.get(project)
            && *mw == w
        {
            return s.percent;
        }
        Self::guess(self.pair_score(project, &w)).percent
    }
}

/// Matches the read's slots to the project's and re-keys the read into the project's paths. `links`: the user's
/// links for this session; `modules`: whose evidence counts.
pub fn align(
    project: &KeyedTree,
    live: &LiveAvatar,
    links: &[Link],
    modules: &[&dyn Module],
) -> Aligned {
    let world = &live.tree;
    let mut m = Matching {
        project: profiles(project, modules),
        world: profiles(world, modules),
        ..Matching::default()
    };
    m.assign("", "", Score::EXACT);
    // 1. by hand
    for l in links.iter().filter(|l| l.components.is_none()) {
        if m.project.contains_key(&l.project)
            && m.world.contains_key(&l.world)
            && m.free_project(&l.project)
            && m.free_world(&l.world)
        {
            m.assign(&l.project, &l.world, Score::BY_HAND);
        }
    }
    // 2. exact
    for s in &project.slots {
        if m.free_project(&s.path) && m.world.contains_key(&s.path) && m.free_world(&s.path) {
            m.assign(&s.path, &s.path, Score::EXACT);
        }
    }
    // 3. by name, level by level
    let mut by_norm: HashMap<&str, Vec<&str>> = HashMap::new();
    for s in &world.slots {
        if !s.path.is_empty() {
            by_norm
                .entry(m.world[&s.path].norm.as_str())
                .or_default()
                .push(&s.path);
        }
    }
    let by_norm: HashMap<String, Vec<String>> = by_norm
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.into_iter().map(str::to_owned).collect()))
        .collect();
    let depth = |p: &Profile| p.ancestors.len();
    let max_depth = m.project.values().map(depth).max().unwrap_or(0);
    let mut guessed: Vec<String> = Vec::new();
    for d in 0..=max_depth {
        let mut cands: Vec<(f64, usize, usize, String, String)> = Vec::new();
        for s in &project.slots {
            let pp = &m.project[&s.path];
            if s.path.is_empty() || depth(pp) != d || !m.free_project(&s.path) {
                continue;
            }
            for w in by_norm.get(&pp.norm).into_iter().flatten() {
                if !m.free_world(w) || !m.may_pair(&s.path, w) {
                    continue;
                }
                let score = m.pair_score(&s.path, w);
                if score >= ACCEPT {
                    cands.push((score, pp.order, m.world[w].order, s.path.clone(), w.clone()));
                }
            }
        }
        take_best(&mut m, cands, &mut guessed);
    }
    // 4. renamed parents, from their children (deepest first)
    for s in project.slots.iter().rev() {
        if s.path.is_empty() || !m.free_project(&s.path) {
            continue;
        }
        let kids: Vec<&str> = project.children(&s.path).map(|c| c.path.as_str()).collect();
        if kids.is_empty() {
            continue;
        }
        let mut votes: HashMap<String, usize> = HashMap::new();
        for k in &kids {
            if let Some((kw, _)) = m.pairs.get(*k)
                && let Some(parent) = m.world.get(kw).and_then(|x| x.parent.clone())
            {
                *votes.entry(parent).or_default() += 1;
            }
        }
        let best = votes
            .into_iter()
            .filter(|(w, _)| !w.is_empty() && m.free_world(w))
            .max_by_key(|(w, n)| (*n, std::cmp::Reverse(m.world[w].order)));
        if let Some((w, n)) = best {
            let agree = n as f64 / kids.len() as f64;
            if agree >= 0.5 {
                let score = Matching::guess(m.pair_score(&s.path, &w));
                m.assign(&s.path, &w, score);
                guessed.push(s.path.clone());
            }
        }
    }
    // 5. by evidence: slots with components whose types match
    let mut cands = Vec::new();
    for s in &project.slots {
        let pp = &m.project[&s.path];
        if s.path.is_empty() || pp.types.is_empty() || !m.free_project(&s.path) {
            continue;
        }
        for w in &world.slots {
            let wp = &m.world[&w.path];
            if w.path.is_empty()
                || wp.types.is_empty()
                || !m.free_world(&w.path)
                || !m.may_pair(&s.path, &w.path)
                || jaccard_sorted(&pp.types, &wp.types) < 0.5
            {
                continue;
            }
            let score = m.pair_score(&s.path, &w.path);
            if score >= ACCEPT {
                cands.push((score, pp.order, wp.order, s.path.clone(), w.path.clone()));
            }
        }
    }
    take_best(&mut m, cands, &mut guessed);
    // the guesses again, now that every parent is known
    for p in guessed {
        let w = m.pairs[&p].0.clone();
        let s = Matching::guess(m.pair_score(&p, &w));
        m.pairs.insert(p, (w, s));
    }
    let world = aligned_read(live, &mut m, project);
    // the components some modules match by themselves, now that the slots line up
    let hand: Vec<(Key, Key)> = links
        .iter()
        .filter_map(|l| {
            let (p, w) = l.components.clone()?;
            let aligned = m.read.iter().find(|(_, read)| **read == l.world)?.0.clone();
            let key = |slot: String, component| Key {
                slot,
                component: Some(component),
                member: String::new(),
            };
            Some((key(l.project.clone(), p), key(aligned, w)))
        })
        .collect();
    let mut components = HashMap::new();
    for module in modules {
        for c in module.counterparts(project, &world, &m, &hand) {
            components.insert(c.project, (c.world, c.score));
        }
    }
    m.components = Some(components);
    Aligned { world, matching: m }
}

/// Takes the best candidates first, each slot once.
fn take_best(
    m: &mut Matching,
    mut cands: Vec<(f64, usize, usize, String, String)>,
    guessed: &mut Vec<String>,
) {
    cands.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
    });
    for (score, _, _, p, w) in cands {
        if m.free_project(&p) && m.free_world(&w) {
            m.assign(&p, &w, Matching::guess(score));
            guessed.push(p);
        }
    }
}

/// The read with every slot path the project's where matched; an unmatched slot keeps its name under its
/// parent's new path (marked `[~]` where that is a project path).
fn aligned_read(live: &LiveAvatar, m: &mut Matching, project: &KeyedTree) -> LiveAvatar {
    let taken: HashSet<&str> = project.slots.iter().map(|s| s.path.as_str()).collect();
    let mut map: HashMap<String, String> = HashMap::new();
    map.insert(String::new(), String::new());
    let mut used: HashSet<String> = HashSet::new();
    for s in &live.tree.slots {
        if s.path.is_empty() {
            continue;
        }
        let aligned = match m.of_world.get(&s.path) {
            Some(p) => p.clone(),
            None => {
                let parent = s.parent.as_deref().unwrap_or("");
                let own = if parent.is_empty() {
                    s.path.as_str()
                } else {
                    &s.path[parent.len() + 1..]
                };
                let base = map.get(parent).cloned().unwrap_or_default();
                let mut c = if base.is_empty() {
                    own.to_owned()
                } else {
                    format!("{base}/{own}")
                };
                while taken.contains(c.as_str()) || used.contains(&c) {
                    c.push_str("[~]");
                }
                c
            }
        };
        used.insert(aligned.clone());
        map.insert(s.path.clone(), aligned);
    }
    m.read = map.iter().map(|(r, a)| (a.clone(), r.clone())).collect();
    let key = |k: &Key| -> Key {
        if k.slot.starts_with(OUTSIDE) {
            return k.clone();
        }
        Key {
            slot: map.get(&k.slot).cloned().unwrap_or_else(|| k.slot.clone()),
            component: k.component.clone(),
            member: k.member.clone(),
        }
    };
    fn val(v: &mut Val, key: &dyn Fn(&Key) -> Key) {
        match v {
            Val::Ref(k) => *k = key(k),
            Val::Struct(parts) => parts.iter_mut().for_each(|(_, v)| val(v, key)),
            _ => {}
        }
    }
    let mut out = live.clone();
    for s in &mut out.tree.slots {
        if let Some(a) = map.get(&s.path) {
            s.path = a.clone();
        }
        s.parent = s
            .parent
            .as_ref()
            .map(|p| map.get(p).cloned().unwrap_or_else(|| p.clone()));
        for (_, t) in &mut s.fields {
            val(&mut t.value, &key);
        }
        for c in &mut s.components {
            for (_, t) in &mut c.members {
                val(&mut t.value, &key);
            }
        }
    }
    for o in &mut out.outside {
        for (_, t) in &mut o.component.members {
            val(&mut t.value, &key);
        }
    }
    out.driven = live.driven.iter().map(key).collect();
    out.ids = live
        .ids
        .iter()
        .map(|(id, k)| (id.clone(), key(k)))
        .collect();
    out.hints.unfollowed = live
        .hints
        .unfollowed
        .iter()
        .map(|(k, id)| (key(k), id.clone()))
        .collect();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_normalize_and_compare() {
        assert_eq!(normalize("<color=#ff0000>Tail.001</color>"), "tail.001");
        assert_eq!(normalize("<color=hero.cyan>Tail.001</color>"), "tail.001");
        let p = |n: &str| Profile {
            name: n.into(),
            norm: normalize(n),
            ..Profile::default()
        };
        assert_eq!(name_likeness(&p("Body"), &p("Body")), 1.0);
        assert_eq!(name_likeness(&p("Body"), &p("body")), 0.85);
        let l = name_likeness(&p("Body"), &p("Body_new"));
        assert!(l > 0.4 && l < 0.85, "{l}");
        assert_eq!(name_likeness(&p("Body"), &p("Hair")), 0.0);
        assert_eq!(
            lcs_ratio(&["a".into(), "b".into()], &["x".into(), "b".into()]),
            0.5
        );
        let g = Score {
            percent: 72,
            how: How::Guessed,
        };
        assert!(g.flagged());
        assert_eq!(Score::combine([Score::EXACT, g, Score::BY_HAND]), Some(g));
        assert_eq!(
            Score::combine([Score::EXACT, Score::BY_HAND]).map(|s| s.how),
            Some(How::ByHand)
        );
    }
}
