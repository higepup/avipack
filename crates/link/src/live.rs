//! The picked avatar read into a value keyed by place (task 123), read again on refresh.
//!
//! Read order, one request at a time ([`AvatarReader`], sans-I/O):
//! 1. `getSlot(<picked id>, depth -1, includeComponentData true)`. "Not found" ends the read as
//!    [`ReadError::Gone`]: the caller shows the picker.
//! 2. Every reference out of the avatar whose `targetType` is an `IAssetProvider<…>` (meshes, materials,
//!    textures; shaders are not followed, [`SKIPPED_ASSETS`]): when the world structure of the avatar list
//!    ([`Structure`]) places the target on a slot not read yet, that slot is read once (`getSlot(<slot>, 0, true)`:
//!    an `<avatar> - Assets` slot holds dozens of assets); otherwise `getComponent(<id>)`. What a followed
//!    component references is followed too (a material brings its textures). Each id and slot once; at most
//!    [`MAX_OUTSIDE_REQUESTS`] requests, then the rest is given up ([`Hints::limit_reached`]).
//! 3. The definitions of the avatar's component types that the connection's cache does not hold yet
//!    ([`Definitions`]), to tell driven fields apart.
//!
//! Then [`Collected::build`] (pure, run off the UI thread by the app) builds the [`LiveAvatar`]: a `KeyedTree`
//! with the same keys and types as the project's expected tree (`avipack_core::resonite::expected`), so the
//! comparison matches them directly; references as keys; the keys of driven values in a set beside it (the value
//! read stays in the tree); run-time members and slots Resonite adds while worn left out; the away indicator's
//! material swap undone.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use avipack_core::resonite::expected::{
    ComponentKey, Key, KeyedComponent, KeyedSlot, KeyedTree, Ty, Typed, Val, child_paths,
};
use serde_json::Value;

use crate::drives::{Definitions, matches_path};
use crate::protocol::{Component, Request, Response, Slot, is_type};
use crate::queue::LinkError;
use crate::step::{Reader, Step};

mod patch;
pub use patch::{Patch, PatchError, PatchReader, Target};

/// The most requests for assets outside the avatar in one read.
pub const MAX_OUTSIDE_REQUESTS: usize = 200;
const ASSET_PROVIDER: &str = "[FrooxEngine]FrooxEngine.IAssetProvider<";
/// Asset kinds not followed: every material points at shaders elsewhere in the world; the comparison needs the
/// material's own type, not its shader asset.
pub const SKIPPED_ASSETS: &[&str] = &["[FrooxEngine]FrooxEngine.Shader>"];

/// Members that move while an avatar is worn (seen in live diffs of a worn and a standing avatar); left out.
pub const RUN_TIME_MEMBERS: &[(&str, &str)] = &[
    ("FinalIK.VRIK", "Solver"),
    ("FinalIK.VRIKAvatar", "LeftFootFloatOffset"),
    ("FinalIK.VRIKAvatar", "RightFootFloatOffset"),
    ("FinalIK.VRIKAvatar", "_leftFootRelativeToRoot"),
    ("FinalIK.VRIKAvatar", "_rightFootRelativeToRoot"),
    ("FinalIK.VRIKAvatar", "LeftFootRootHeight"),
    ("FinalIK.VRIKAvatar", "RightFootRootHeight"),
    ("FinalIK.VRIKAvatar", "_horizontalTrackingLocked"),
    ("CommonAvatar.EyeManager", "LookTargetLocalPoint"),
    ("CommonAvatar.EyeManager", "LookTargetOffset"),
    ("CommonAvatar.EyeManager", "LookTargetRoot"),
    (
        "CommonAvatar.AvatarUserViewHeadOverride",
        "_overrideEnabled",
    ),
    ("DynamicBoneChain", "CurrentStretchRatio"),
    ("DynamicBoneChain", "_activeGrabber"),
    ("CommonAvatar.SimpleAvatarProtection", "User"),
];

/// Slots Resonite adds to a worn avatar (the user's grabber and laser under the hands' tool anchors), by a
/// component on them; left out with everything below them, and not counted in sibling numbering.
pub const ADDED_SLOTS: &[&str] = &["Grabber", "InteractionLaser"];

/// The away indicator: while the wearer is away, its renderer's `Materials` show the away material and the
/// real ones wait in `_oldMaterials`.
const AWAY_INDICATOR: &str = "SimpleAwayIndicator";

// ------------------------------------------------------------------ the value

/// The `slot` of a key for an asset outside the avatar: `[outside]` and the absolute path of the slot it sits on
/// (from `Root`, `Root` included: `[outside]Root/Assets/X - Assets`), or `[outside]` alone when it was read by id
/// (then its index counts the components of its type read by id, in first-reference order). An avatar path can
/// never start with `[` (a name's `[` is escaped), so the two never meet.
pub const OUTSIDE: &str = "[outside]";

/// An asset outside the avatar that the avatar references, keyed as [`OUTSIDE`] says.
#[derive(Clone, Debug, PartialEq)]
pub struct OutsideAsset {
    /// `[outside]<path>` or `[outside]`.
    pub slot: String,
    pub component: KeyedComponent,
}

/// What a read keeps beside the value; takes no part in comparing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hints {
    /// Referencing member and target id, for references out of the avatar that are not assets (the wearing
    /// user, `_originalParent`, eye and voice sources); their value is [`Val::Dangling`] with the id.
    pub unfollowed: Vec<(Key, String)>,
    /// Ids of assets that were to be followed and were not read (gone, or past the limit); references to them
    /// are [`Val::Dangling`] too.
    pub not_read: Vec<String>,
    pub limit_reached: bool,
    /// Component types of the avatar Resonite gave no definition of (what they drive is not marked).
    pub without_drive_info: BTreeSet<String>,
    /// The wearer was away: the renderers' real materials were taken from the away indicators.
    pub away: bool,
}

/// What a read cost.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadStats {
    /// Requests for the avatar and its outside assets.
    pub requests: usize,
    /// Definition requests (0 when the cache held every type).
    pub definition_requests: usize,
    /// Bytes of every answer.
    pub bytes: usize,
    pub outside_slot_reads: usize,
    pub component_reads: usize,
}

/// The read avatar, in the same keyed form as the project's expected tree (`avipack_core::resonite::expected`),
/// so the two compare key by key.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveAvatar {
    pub root_id: String,
    /// The avatar's slots (parent before child, the root first), fields and components.
    pub tree: KeyedTree,
    /// The followed assets outside the avatar.
    pub outside: Vec<OutsideAsset>,
    /// Keys of driven values (a slot field, a member, a list element): the value read is kept in the tree, the
    /// comparison skips them.
    pub driven: BTreeSet<Key>,
    /// ResoniteLink id -> key, for every slot, field, component and member read (this session only).
    pub ids: HashMap<String, Key>,
    pub hints: Hints,
    pub stats: ReadStats,
    /// The drive paths of every component type of the avatar (`None`: Resonite gave no definition), as the read
    /// had them: a targeted re-read ([`patch`]) marks the driven values again with them.
    pub drive_paths: HashMap<String, Option<Vec<String>>>,
}

impl LiveAvatar {
    /// The value at `key`, inside the avatar or on an outside asset.
    pub fn get(&self, key: &Key) -> Option<&Typed> {
        if key.slot.starts_with(OUTSIDE) {
            let ck = key.component.as_ref()?;
            return self
                .outside
                .iter()
                .find(|o| o.slot == key.slot && o.component.key == *ck)?
                .component
                .member(&key.member);
        }
        self.tree.get(key)
    }

    pub fn is_driven(&self, key: &Key) -> bool {
        self.driven.contains(key)
    }

    /// The avatar's components whose type is `short` (`SkinnedMeshRenderer`, `DynamicBoneChain`), with their
    /// slot's path.
    pub fn components_of<'a>(
        &'a self,
        short: &'a str,
    ) -> impl Iterator<Item = (&'a str, &'a KeyedComponent)> + 'a {
        self.tree.slots.iter().flat_map(move |s| {
            s.components
                .iter()
                .filter(move |c| is_type(&c.key.ty, short))
                .map(move |c| (s.path.as_str(), c))
        })
    }
}

// ------------------------------------------------------------------ summary

/// The counts the page shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub slots: usize,
    pub components: usize,
    /// `SkinnedMeshRenderer` + `MeshRenderer`.
    pub meshes: usize,
    /// Distinct materials the renderers use (inside or outside the avatar, driven or not).
    pub materials: usize,
    pub empty_material_slots: usize,
    /// Menu items that switch something: `ButtonToggle` (a toggle) or `ButtonValueSet<…>` (an item of an
    /// exclusive group), each with a `ContextMenuItemSource` on its slot (avipack's menu).
    pub toggles: usize,
    /// Menu items with `ButtonValueShift<…>` (sliders, cyclers).
    pub sliders: usize,
    /// `DynamicValueVariable<bool>` named `Avatar/…` (toggles of the avatar standard, also on avatars avipack did
    /// not build).
    pub standard_toggles: usize,
    pub dynamic_bone_chains: usize,
    pub dynamic_bones: usize,
    pub outside_assets: usize,
    pub not_read: usize,
    pub driven: usize,
    pub bytes: usize,
    pub requests: usize,
}

fn count(t: Option<&Typed>) -> usize {
    match t {
        Some(Typed {
            value: Val::Count(n),
            ..
        }) => *n,
        _ => 0,
    }
}

impl Summary {
    pub fn of(avatar: &LiveAvatar) -> Summary {
        let mut materials = BTreeSet::new();
        let mut empty = 0;
        let mut meshes = 0;
        for (_, r) in avatar
            .components_of("SkinnedMeshRenderer")
            .chain(avatar.components_of("MeshRenderer"))
        {
            meshes += 1;
            for i in 0..count(r.member("Materials")) {
                match r.member(&format!("Materials[{i}]")).map(|t| &t.value) {
                    Some(Val::Ref(k)) => {
                        materials.insert(k.to_string());
                    }
                    Some(Val::Dangling(id)) => {
                        materials.insert(id.clone());
                    }
                    Some(Val::Null) => empty += 1,
                    _ => {}
                }
            }
        }
        let on_menu_item = |short: &str| {
            avatar
                .tree
                .slots
                .iter()
                .filter(|s| {
                    s.components
                        .iter()
                        .any(|c| is_type(&c.key.ty, "ContextMenuItemSource"))
                        && s.components.iter().any(|c| is_type(&c.key.ty, short))
                })
                .count()
        };
        let standard_toggles = avatar
            .components_of("DynamicValueVariable")
            .filter(|(_, c)| c.key.ty.ends_with("<bool>"))
            .filter(|(_, c)| {
                matches!(c.member("VariableName").map(|t| &t.value),
                    Some(Val::Text(n)) if n.starts_with("Avatar/"))
            })
            .count();
        let chains: Vec<&KeyedComponent> = avatar
            .components_of("DynamicBoneChain")
            .map(|(_, c)| c)
            .collect();
        Summary {
            slots: avatar.tree.slots.len(),
            components: avatar.tree.slots.iter().map(|s| s.components.len()).sum(),
            meshes,
            materials: materials.len(),
            empty_material_slots: empty,
            toggles: on_menu_item("ButtonToggle") + on_menu_item("ButtonValueSet"),
            sliders: on_menu_item("ButtonValueShift"),
            standard_toggles,
            dynamic_bone_chains: chains.len(),
            dynamic_bones: chains.iter().map(|c| count(c.member("Bones"))).sum(),
            outside_assets: avatar.outside.len(),
            not_read: avatar.hints.not_read.len(),
            driven: avatar.driven.len(),
            bytes: avatar.stats.bytes,
            requests: avatar.stats.requests + avatar.stats.definition_requests,
        }
    }
}

// ------------------------------------------------------------------ the world structure (from the avatar list)

/// Where each component of the world sits, from the world tree the avatar list was read from (as old as the
/// list; a stale entry only means a `getComponent` instead of a slot read).
#[derive(Clone, Debug, Default)]
pub struct Structure {
    /// Component id -> (slot id, absolute slot path from `Root`, `Root` included, as the keys write paths).
    places: HashMap<String, (String, String)>,
}

impl Structure {
    pub fn of(root: &Slot) -> Structure {
        fn walk(slot: &Slot, path: String, out: &mut Structure) {
            for c in &slot.components {
                out.places
                    .insert(c.id.clone(), (slot.id.clone(), path.clone()));
            }
            let paths = child_paths(&path, slot.children.iter().map(Slot::name));
            for (child, p) in slot.children.iter().zip(paths) {
                walk(child, p, out);
            }
        }
        let mut s = Structure::default();
        let root_path = child_paths("", [root.name()]).remove(0);
        walk(root, root_path, &mut s);
        s
    }

    fn slot_path(&self, slot_id: &str) -> Option<String> {
        self.places
            .values()
            .find(|(id, _)| id == slot_id)
            .map(|(_, p)| p.clone())
    }
}

// ------------------------------------------------------------------ the read, sans-I/O

/// Why a read ended without an avatar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// The picked slot is gone (respawned, removed, another session): show the picker.
    Gone,
    /// A request failed (timed out, the connection dropped, an answer that could not be read).
    Request { request: Request, error: LinkError },
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Gone => f.write_str("the avatar is no longer in the world"),
            ReadError::Request { error, .. } => error.fmt(f),
        }
    }
}

enum Outside {
    /// The components of a slot read whole, by its absolute path.
    Slot(String, Vec<Component>),
    /// One component read by id.
    ById(Component),
}

/// Everything a read gathered; [`Collected::build`] turns it into the [`LiveAvatar`].
pub struct Collected {
    root_id: String,
    avatar: Slot,
    outside: Vec<Outside>,
    /// The drive paths of every component type of the avatar (`None`: no definition).
    drive_paths: HashMap<String, Option<Vec<String>>>,
    not_read: Vec<String>,
    limit_reached: bool,
    pub stats: ReadStats,
}

#[derive(PartialEq)]
enum Phase {
    Avatar,
    Outside,
    Definitions,
}

/// One read of the picked avatar; see the module docs.
pub struct AvatarReader {
    root_id: String,
    structure: Structure,
    definitions: Definitions,
    phase: Phase,
    avatar: Option<Slot>,
    outside: Vec<Outside>,
    /// Ids of components available (the avatar's and the outside ones read so far).
    known: HashSet<String>,
    asked: HashSet<String>,
    slots_read: HashSet<String>,
    pending: VecDeque<String>,
    /// Definition requests still to send.
    definitions_due: VecDeque<Request>,
    outstanding: Option<Request>,
    outside_requests: usize,
    not_read: Vec<String>,
    limit_reached: bool,
    stats: ReadStats,
    result: Option<Result<Collected, ReadError>>,
}

impl AvatarReader {
    /// Reads the slot `root_id`. `structure`: the world as the avatar list read it (empty: every outside asset
    /// is read by id). `definitions`: the connection's cache, handed back by [`Self::into_parts`].
    pub fn new(root_id: &str, structure: Structure, definitions: Definitions) -> Self {
        Self {
            root_id: root_id.to_owned(),
            structure,
            definitions,
            phase: Phase::Avatar,
            avatar: None,
            outside: Vec::new(),
            known: HashSet::new(),
            asked: HashSet::new(),
            slots_read: HashSet::new(),
            pending: VecDeque::new(),
            definitions_due: VecDeque::new(),
            outstanding: None,
            outside_requests: 0,
            not_read: Vec::new(),
            limit_reached: false,
            stats: ReadStats::default(),
            result: None,
        }
    }

    pub fn result(&self) -> Option<&Result<Collected, ReadError>> {
        self.result.as_ref()
    }

    /// The result (once done) and the definitions cache with what this read added.
    pub fn into_parts(self) -> (Option<Result<Collected, ReadError>>, Definitions) {
        (self.result, self.definitions)
    }

    fn fail(&mut self, request: Request, error: LinkError) {
        self.result = Some(Err(ReadError::Request { request, error }));
    }

    /// Queues the followable outside ids `components` reference that are not known or asked for yet.
    fn queue_from<'a>(&mut self, components: impl IntoIterator<Item = &'a Component>) {
        let mut refs = Vec::new();
        for c in components {
            for m in c.members.values() {
                collect_refs(m, &mut refs);
            }
        }
        for (target, target_type) in refs {
            if is_followed(&target_type)
                && !self.known.contains(&target)
                && !self.asked.contains(&target)
                && !self.pending.contains(&target)
            {
                self.pending.push_back(target);
            }
        }
    }

    fn next_outside_request(&mut self) -> Option<Request> {
        while let Some(id) = self.pending.pop_front() {
            if self.known.contains(&id) || self.asked.contains(&id) {
                continue;
            }
            if self.outside_requests >= MAX_OUTSIDE_REQUESTS {
                self.limit_reached = true;
                self.not_read.push(id);
                self.not_read.extend(self.pending.drain(..));
                return None;
            }
            self.outside_requests += 1;
            if let Some((slot_id, _)) = self.structure.places.get(&id)
                && self.slots_read.insert(slot_id.clone())
            {
                self.pending.push_front(id);
                return Some(Request::get_slot(slot_id, 0, true));
            }
            self.asked.insert(id.clone());
            return Some(Request::GetComponent { component_id: id });
        }
        None
    }

    /// Queues the definitions of the avatar's component types the cache does not hold.
    fn start_definitions(&mut self) {
        let types: BTreeSet<String> = self
            .avatar
            .as_ref()
            .map(|a| {
                all_components(a)
                    .into_iter()
                    .map(|c| c.component_type.clone())
                    .collect()
            })
            .unwrap_or_default();
        for t in types {
            if !self.definitions.has_component(&t) {
                self.definitions_due
                    .push_back(Request::GetComponentDefinition { component_type: t });
            }
        }
        self.phase = Phase::Definitions;
    }

    fn queue_sync_objects(&mut self, types: Vec<String>) {
        for t in types {
            let r = Request::GetSyncObjectDefinition {
                sync_object_type: t,
            };
            if !self.definitions_due.contains(&r) {
                self.definitions_due.push_back(r);
            }
        }
    }

    fn finish(&mut self) {
        let Some(avatar) = self.avatar.take() else {
            return;
        };
        let mut not_read = std::mem::take(&mut self.not_read);
        for id in &self.asked {
            if !self.known.contains(id) && !not_read.contains(id) {
                not_read.push(id.clone());
            }
        }
        not_read.sort();
        let drive_paths = all_components(&avatar)
            .into_iter()
            .map(|c| {
                (
                    c.component_type.clone(),
                    self.definitions.drive_paths(&c.component_type),
                )
            })
            .collect();
        self.result = Some(Ok(Collected {
            root_id: self.root_id.clone(),
            avatar,
            outside: std::mem::take(&mut self.outside),
            drive_paths,
            not_read,
            limit_reached: self.limit_reached,
            stats: self.stats.clone(),
        }));
    }
}

impl Reader for AvatarReader {
    fn next_step(&mut self) -> Step {
        loop {
            if self.result.is_some() {
                return Step::Done;
            }
            if self.outstanding.is_some() {
                return Step::Waiting;
            }
            let request = match self.phase {
                Phase::Avatar => Some(Request::get_slot(&self.root_id, -1, true)),
                Phase::Outside => {
                    let r = self.next_outside_request();
                    if r.is_none() {
                        self.start_definitions();
                        continue;
                    }
                    r
                }
                Phase::Definitions => self.definitions_due.pop_front(),
            };
            match request {
                Some(r) => {
                    self.outstanding = Some(r.clone());
                    return Step::Send(r);
                }
                None => {
                    self.finish();
                    return Step::Done;
                }
            }
        }
    }

    fn complete(&mut self, completion: Result<Response, LinkError>) {
        let Some(request) = self.outstanding.take() else {
            return;
        };
        if let Ok(a) = &completion {
            self.stats.bytes += a.bytes;
        }
        match &request {
            Request::GetComponentDefinition { .. } | Request::GetSyncObjectDefinition { .. } => {
                self.stats.definition_requests += 1;
            }
            _ => self.stats.requests += 1,
        }
        match &request {
            Request::GetSlot { .. } if self.phase == Phase::Avatar => {
                match completion.and_then(|mut a| a.take_slot().map_err(LinkError::Unreadable)) {
                    Ok(slot) => {
                        let comps = all_components(&slot);
                        self.known.extend(comps.iter().map(|c| c.id.clone()));
                        let comps: Vec<Component> = comps.into_iter().cloned().collect();
                        self.avatar = Some(slot);
                        self.queue_from(comps.iter());
                        self.phase = Phase::Outside;
                    }
                    Err(e) if e.is_not_found() => self.result = Some(Err(ReadError::Gone)),
                    Err(e) => self.fail(request, e),
                }
            }
            Request::GetSlot { slot_id, .. } => {
                self.stats.outside_slot_reads += 1;
                match completion.and_then(|mut a| a.take_slot().map_err(LinkError::Unreadable)) {
                    Ok(slot) => {
                        let path = self.structure.slot_path(slot_id).unwrap_or_default();
                        self.known
                            .extend(slot.components.iter().map(|c| c.id.clone()));
                        self.queue_from(slot.components.iter());
                        self.outside.push(Outside::Slot(path, slot.components));
                    }
                    // the slot went away: its ids are asked one by one (and answer "not found")
                    Err(e) if e.is_not_found() => {}
                    Err(e) => self.fail(request, e),
                }
            }
            Request::GetComponent { component_id } => {
                self.stats.component_reads += 1;
                match completion.and_then(|mut a| a.take_component().map_err(LinkError::Unreadable))
                {
                    Ok(c) => {
                        self.known.insert(component_id.clone());
                        self.queue_from(std::iter::once(&c));
                        self.outside.push(Outside::ById(c));
                    }
                    Err(e) if e.is_not_found() => self.not_read.push(component_id.clone()),
                    Err(e) => self.fail(request, e),
                }
            }
            Request::GetComponentDefinition { component_type } => {
                match completion
                    .and_then(|mut a| a.take_definition().map_err(LinkError::Unreadable))
                {
                    Ok(d) => {
                        let missing = self.definitions.add_component(component_type, Some(&d));
                        self.queue_sync_objects(missing);
                    }
                    // Resonite has no definition for it: it drives nothing known
                    Err(LinkError::Failed(_)) => {
                        self.definitions.add_component(component_type, None);
                    }
                    Err(e) => self.fail(request, e),
                }
            }
            Request::GetSyncObjectDefinition { sync_object_type } => {
                match completion
                    .and_then(|mut a| a.take_definition().map_err(LinkError::Unreadable))
                {
                    Ok(d) => {
                        let missing = self.definitions.add_sync_object(sync_object_type, Some(&d));
                        self.queue_sync_objects(missing);
                    }
                    Err(LinkError::Failed(_)) => {
                        self.definitions.add_sync_object(sync_object_type, None);
                    }
                    Err(e) => self.fail(request, e),
                }
            }
            Request::RequestSessionData | Request::DataModelOperationBatch { .. } => {}
        }
    }
}

fn is_followed(target_type: &str) -> bool {
    target_type.starts_with(ASSET_PROVIDER)
        && !SKIPPED_ASSETS.iter().any(|s| target_type.ends_with(s))
}

/// Every non-null reference in a member: (target id, target type).
fn collect_refs(m: &Value, out: &mut Vec<(String, String)>) {
    match m["$type"].as_str() {
        Some("reference") => {
            if let Some(t) = m["targetId"].as_str() {
                out.push((
                    t.to_owned(),
                    m["targetType"].as_str().unwrap_or("").to_owned(),
                ));
            }
        }
        Some("list") => m["elements"]
            .as_array()
            .into_iter()
            .flatten()
            .for_each(|e| collect_refs(e, out)),
        Some("syncObject") => m["members"]
            .as_object()
            .into_iter()
            .flat_map(|o| o.values())
            .for_each(|e| collect_refs(e, out)),
        Some(t) if t.starts_with("dictionary") => m["elements"]
            .as_object()
            .into_iter()
            .flat_map(|o| o.values())
            .for_each(|e| collect_refs(e, out)),
        _ => {}
    }
}

fn is_added(slot: &Slot) -> bool {
    slot.components
        .iter()
        .any(|c| ADDED_SLOTS.iter().any(|t| is_type(&c.component_type, t)))
}

/// The avatar's components, slots depth first, slots Resonite added left out.
fn all_components(slot: &Slot) -> Vec<&Component> {
    let mut out: Vec<&Component> = slot.components.iter().collect();
    for c in slot.children.iter().filter(|c| !is_added(c)) {
        out.extend(all_components(c));
    }
    out
}

fn all_components_mut(slot: &mut Slot) -> Vec<&mut Component> {
    let mut out: Vec<&mut Component> = slot.components.iter_mut().collect();
    for c in slot.children.iter_mut().filter(|c| !is_added(c)) {
        out.extend(all_components_mut(c));
    }
    out
}

/// Undoes the away indicator's swap: while the wearer is away, Resonite puts the away material in every slot of
/// the renderer's `Materials` and keeps the real list in the indicator's `_oldMaterials`. The renderer's elements
/// take the real targets back (keeping their own ids, so what drives them stays marked) and `_oldMaterials`
/// reads as empty. True when something was swapped back.
fn undo_away_swap(avatar: &mut Slot) -> bool {
    let swaps: Vec<(String, Vec<Value>)> = all_components(avatar)
        .into_iter()
        .filter(|c| is_type(&c.component_type, AWAY_INDICATOR))
        .filter_map(|c| {
            let renderer = c.members.get("Renderer")?["targetId"].as_str()?.to_owned();
            let old = c.members.get("_oldMaterials")?["elements"]
                .as_array()?
                .clone();
            (!old.is_empty()).then_some((renderer, old))
        })
        .collect();
    if swaps.is_empty() {
        return false;
    }
    for c in all_components_mut(avatar) {
        if is_type(&c.component_type, AWAY_INDICATOR) {
            if let Some(Value::Array(e)) = c
                .members
                .get_mut("_oldMaterials")
                .and_then(|m| m.get_mut("elements"))
            {
                e.clear();
            }
            continue;
        }
        let Some((_, old)) = swaps.iter().find(|(r, _)| *r == c.id) else {
            continue;
        };
        let Some(Value::Array(elements)) = c
            .members
            .get_mut("Materials")
            .and_then(|m| m.get_mut("elements"))
        else {
            continue;
        };
        if elements.len() == old.len() {
            for (e, o) in elements.iter_mut().zip(old) {
                e["targetId"] = o["targetId"].clone();
                e["targetType"] = o["targetType"].clone();
            }
        } else {
            *elements = old.clone();
        }
    }
    true
}

fn is_run_time(component_type: &str, member: &str) -> bool {
    RUN_TIME_MEMBERS
        .iter()
        .any(|(t, m)| *m == member && is_type(component_type, t))
}

// ------------------------------------------------------------------ building the value

/// The slot's own fields as ResoniteLink names them, and as the keyed tree does.
const SLOT_FIELDS: &[(&str, &str)] = &[
    ("name", "Name"),
    ("isActive", "Active"),
    ("position", "Position"),
    ("rotation", "Rotation"),
    ("scale", "Scale"),
    ("tag", "Tag"),
    ("orderOffset", "OrderOffset"),
];

/// A slot field's JSON (`{id, value}`), wherever the slot keeps it.
fn slot_field(slot: &Slot, live: &str) -> Option<Value> {
    match live {
        "name" => slot
            .name
            .as_ref()
            .map(|f| serde_json::json!({"id": f.id, "value": f.value})),
        "isActive" => slot
            .is_active
            .as_ref()
            .map(|f| serde_json::json!({"id": f.id, "value": f.value})),
        _ => slot.other.get(live).cloned(),
    }
}

/// A Resonite type from ResoniteLink's `$type` (and `enumType`).
fn ty_of(tag: &str, m: &Value) -> Option<Ty> {
    if let Some(b) = tag.strip_suffix('?') {
        return Some(Ty::Nullable(Box::new(ty_of(b, m)?)));
    }
    if let Some(b) = tag.strip_suffix("[]") {
        return Some(Ty::Array(Box::new(ty_of(b, m)?)));
    }
    Some(match tag {
        "bool" => Ty::Bool,
        "int" => Ty::Int,
        "long" => Ty::Long,
        "float" | "double" => Ty::Float,
        "float2" => Ty::Float2,
        "float3" => Ty::Float3,
        "float4" => Ty::Float4,
        "floatQ" => Ty::FloatQ,
        "colorX" | "color" => Ty::ColorX,
        "int2" => Ty::Int2,
        "int3" => Ty::Int3,
        "int4" => Ty::Int4,
        "string" => Ty::String,
        "Uri" => Ty::Uri,
        "enum" => Ty::Enum(m["enumType"].as_str().unwrap_or("").to_owned()),
        "reference" => Ty::Reference,
        "list" => Ty::List,
        "BoundingBox" => Ty::BoundingBox,
        "empty" => Ty::Empty,
        t if t.starts_with("dictionary") => Ty::Dictionary,
        _ => return None,
    })
}

/// A plain value as the keyed tree holds it: vectors and quaternions as their numbers in `x, y, z, w` order, a
/// colour as `r, g, b, a` and its profile, text as text.
fn val_of(v: &Value) -> Val {
    match v {
        Value::Null => Val::Null,
        Value::Bool(b) => Val::Bool(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) if !n.is_f64() => Val::Int(i),
            _ => Val::Float(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => Val::Text(s.clone()),
        Value::Array(items) => Val::Struct(
            items
                .iter()
                .enumerate()
                .map(|(i, x)| (i.to_string(), val_of(x)))
                .collect(),
        ),
        Value::Object(o) => {
            if let (Some(r), Some(g), Some(b), Some(a)) = (
                o.get("r").and_then(Value::as_f64),
                o.get("g").and_then(Value::as_f64),
                o.get("b").and_then(Value::as_f64),
                o.get("a").and_then(Value::as_f64),
            ) {
                let profile = o.get("profile").and_then(Value::as_str).unwrap_or("");
                return Val::Color([r, g, b, a], profile.to_owned());
            }
            let axes: Vec<&Value> = ["x", "y", "z", "w"]
                .iter()
                .map_while(|k| o.get(*k))
                .collect();
            if !axes.is_empty() && axes.len() == o.len() {
                if axes.iter().all(|x| x.is_i64() || x.is_u64()) {
                    return Val::Ints(axes.iter().filter_map(|x| x.as_i64()).collect());
                }
                return Val::Floats(axes.iter().filter_map(|x| x.as_f64()).collect());
            }
            // BoundingBox (`min`, `max`) and other named parts, capitalised as the package writes them
            Val::Struct(
                o.iter()
                    .map(|(k, x)| {
                        let mut name = k.clone();
                        if let Some(c) = name.get_mut(0..1) {
                            c.make_ascii_uppercase();
                        }
                        (name, val_of(x))
                    })
                    .collect(),
            )
        }
    }
}

/// A value read as its type wants it: JSON writes `0` for a float, so a float type turns whole numbers into
/// floats (and a bounding box's corners into float vectors).
fn coerce(ty: Option<&Ty>, v: Val) -> Val {
    let floats = |v: Val| match v {
        Val::Ints(i) => Val::Floats(i.into_iter().map(|x| x as f64).collect()),
        v => v,
    };
    match (ty, v) {
        (Some(Ty::Nullable(t)), v) => coerce(Some(t), v),
        (Some(Ty::Float), Val::Int(i)) => Val::Float(i as f64),
        (Some(Ty::Float2 | Ty::Float3 | Ty::Float4 | Ty::FloatQ), v) => floats(v),
        (Some(Ty::BoundingBox), Val::Struct(parts)) => {
            Val::Struct(parts.into_iter().map(|(k, x)| (k, floats(x))).collect())
        }
        (_, v) => v,
    }
}

/// Notes the id of every member, element and sync object member in `m` (at `path`) as `key(path)`.
fn member_ids(path: &str, m: &Value, at: &dyn Fn(&str) -> Key, ids: &mut HashMap<String, Key>) {
    if let Some(id) = m["id"].as_str() {
        ids.insert(id.to_owned(), at(path));
    }
    match m["$type"].as_str() {
        Some("list") => {
            for (i, e) in m["elements"].as_array().into_iter().flatten().enumerate() {
                member_ids(&format!("{path}[{i}]"), e, at, ids);
            }
        }
        Some("syncObject") => {
            for (k, e) in m["members"].as_object().into_iter().flatten() {
                member_ids(&format!("{path}.{k}"), e, at, ids);
            }
        }
        Some(t) if t.starts_with("dictionary") => {
            for (k, e) in m["elements"].as_object().into_iter().flatten() {
                member_ids(&format!("{path}[{k}]"), e, at, ids);
            }
        }
        _ => {}
    }
}

/// A reference that points nowhere known: its id, noted in the hints.
struct Unresolved {
    member: String,
    id: String,
}

/// Adds the member `path` to `out` in the keyed tree's form: a list or dictionary is its count, then its elements;
/// a sync object has no entry of its own, only its members.
fn convert(
    path: &str,
    m: &Value,
    ids: &HashMap<String, Key>,
    out: &mut Vec<(String, Typed)>,
    unresolved: &mut Vec<Unresolved>,
) {
    let tag = m["$type"].as_str().unwrap_or("");
    match tag {
        "syncObject" => {
            for (k, e) in m["members"].as_object().into_iter().flatten() {
                convert(&format!("{path}.{k}"), e, ids, out, unresolved);
            }
        }
        "list" => {
            let elements = m["elements"].as_array().map_or(&[][..], Vec::as_slice);
            out.push((
                path.to_owned(),
                Typed {
                    ty: Some(Ty::List),
                    value: Val::Count(elements.len()),
                },
            ));
            for (i, e) in elements.iter().enumerate() {
                convert(&format!("{path}[{i}]"), e, ids, out, unresolved);
            }
        }
        t if t.starts_with("dictionary") => {
            let entries = m["elements"].as_object();
            out.push((
                path.to_owned(),
                Typed {
                    ty: Some(Ty::Dictionary),
                    value: Val::Count(entries.map_or(0, |e| e.len())),
                },
            ));
            for (k, e) in entries.into_iter().flatten() {
                convert(&format!("{path}[{k}]"), e, ids, out, unresolved);
            }
        }
        "reference" => {
            let value = match m["targetId"].as_str() {
                None => Val::Null,
                Some(id) => match ids.get(id) {
                    Some(k) => Val::Ref(k.clone()),
                    None => {
                        unresolved.push(Unresolved {
                            member: path.to_owned(),
                            id: id.to_owned(),
                        });
                        Val::Dangling(id.to_owned())
                    }
                },
            };
            out.push((
                path.to_owned(),
                Typed {
                    ty: Some(Ty::Reference),
                    value,
                },
            ));
        }
        "empty" => out.push((
            path.to_owned(),
            Typed {
                ty: Some(Ty::Empty),
                value: Val::Null,
            },
        )),
        _ => {
            let ty = ty_of(tag, m);
            let value = coerce(ty.as_ref(), m.get("value").map_or(Val::Null, val_of));
            out.push((path.to_owned(), Typed { ty, value }));
        }
    }
}

/// A component and where it goes, while the ids are handed out.
struct Placed<'a> {
    slot: String,
    key: ComponentKey,
    component: &'a Component,
}

/// Gives every component on one slot its key (type and index among that type) and notes its ids.
fn place<'a>(
    slot: &str,
    components: &[&'a Component],
    ids: &mut HashMap<String, Key>,
) -> Vec<Placed<'a>> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    components
        .iter()
        .map(|c| {
            let n = counts.entry(c.component_type.as_str()).or_insert(0);
            let key = ComponentKey {
                ty: c.component_type.clone(),
                index: *n,
            };
            *n += 1;
            let at = |member: &str| Key {
                slot: slot.to_owned(),
                component: Some(key.clone()),
                member: member.to_owned(),
            };
            ids.insert(c.id.clone(), at(""));
            for (name, m) in &c.members {
                member_ids(name, m, &at, ids);
            }
            Placed {
                slot: slot.to_owned(),
                key,
                component: c,
            }
        })
        .collect()
}

fn keyed_component(
    p: &Placed<'_>,
    ids: &HashMap<String, Key>,
    unresolved: &mut Vec<(Key, String)>,
) -> KeyedComponent {
    let mut members = Vec::new();
    let mut open = Vec::new();
    for (name, m) in &p.component.members {
        if is_run_time(&p.component.component_type, name) {
            continue;
        }
        convert(name, m, ids, &mut members, &mut open);
    }
    for u in open {
        unresolved.push((
            Key {
                slot: p.slot.clone(),
                component: Some(p.key.clone()),
                member: u.member,
            },
            u.id,
        ));
    }
    KeyedComponent {
        key: p.key.clone(),
        members,
    }
}

impl Collected {
    /// Builds the read avatar (pure; the app runs it off the UI thread).
    pub fn build(mut self) -> LiveAvatar {
        let away = undo_away_swap(&mut self.avatar);
        let mut ids: HashMap<String, Key> = HashMap::new();

        // the avatar's slots, parent before child (as the expected tree orders them), with their paths
        let mut order: Vec<(&Slot, String, Option<String>)> =
            vec![(&self.avatar, String::new(), None)];
        let mut i = 0;
        while i < order.len() {
            let (slot, path) = (order[i].0, order[i].1.clone());
            let kept: Vec<&Slot> = slot.children.iter().filter(|c| !is_added(c)).collect();
            let paths = child_paths(&path, kept.iter().map(|c| c.name()));
            for (c, p) in kept.into_iter().zip(paths) {
                order.push((c, p, Some(path.clone())));
            }
            i += 1;
        }
        let mut placed_slots = Vec::with_capacity(order.len());
        for (slot, path, _) in &order {
            ids.insert(
                slot.id.clone(),
                Key {
                    slot: path.clone(),
                    component: None,
                    member: String::new(),
                },
            );
            slot_field_ids(slot, path, &mut ids);
            let comps: Vec<&Component> = slot.components.iter().collect();
            placed_slots.push(place(path, &comps, &mut ids));
        }

        // outside components: only those reached from the avatar (through other outside ones too) are kept
        let mut pool: HashMap<String, (Option<String>, &Component)> = HashMap::new();
        for o in &self.outside {
            match o {
                Outside::Slot(path, comps) => {
                    for c in comps {
                        pool.insert(c.id.clone(), (Some(path.clone()), c));
                    }
                }
                Outside::ById(c) => {
                    pool.insert(c.id.clone(), (None, c));
                }
            }
        }
        let followed = |c: &Component, queue: &mut VecDeque<String>| {
            let mut refs = Vec::new();
            for m in c.members.values() {
                collect_refs(m, &mut refs);
            }
            queue.extend(
                refs.into_iter()
                    .filter(|(_, t)| is_followed(t))
                    .map(|(id, _)| id),
            );
        };
        let mut queue: VecDeque<String> = VecDeque::new();
        for c in all_components(&self.avatar) {
            followed(c, &mut queue);
        }
        let mut reached: HashSet<String> = HashSet::new();
        let mut by_id_order: Vec<String> = Vec::new();
        while let Some(id) = queue.pop_front() {
            if ids.contains_key(&id) || !reached.insert(id.clone()) {
                continue;
            }
            if let Some((_, c)) = pool.get(&id) {
                by_id_order.push(id.clone());
                followed(c, &mut queue);
            }
        }
        // on a slot read whole: keyed among that slot's components as they are there (the unused ones count
        // for the index, so a key does not depend on what the avatar uses)
        let mut outside_placed: Vec<Placed<'_>> = Vec::new();
        for o in &self.outside {
            if let Outside::Slot(path, comps) = o {
                let slot = format!("{OUTSIDE}{path}");
                let all: Vec<&Component> = comps.iter().collect();
                let mut scratch = HashMap::new();
                for p in place(&slot, &all, &mut scratch) {
                    if reached.contains(&p.component.id) {
                        for (id, k) in scratch
                            .iter()
                            .filter(|(_, k)| k.component.as_ref() == Some(&p.key))
                        {
                            ids.insert(id.clone(), k.clone());
                        }
                        outside_placed.push(p);
                    }
                }
            }
        }
        let by_id: Vec<&Component> = by_id_order
            .iter()
            .filter_map(|id| match pool.get(id) {
                Some((None, c)) => Some(*c),
                _ => None,
            })
            .collect();
        outside_placed.extend(place(OUTSIDE, &by_id, &mut ids));

        // the values, references as keys
        let mut unresolved: Vec<(Key, String)> = Vec::new();
        let mut slots = Vec::with_capacity(order.len());
        for ((slot, path, parent), placed) in order.iter().zip(&placed_slots) {
            slots.push(KeyedSlot {
                path: path.clone(),
                name: slot.name().to_owned(),
                parent: parent.clone(),
                fields: slot_fields(slot),
                components: placed
                    .iter()
                    .map(|p| keyed_component(p, &ids, &mut unresolved))
                    .collect(),
            });
        }
        let outside: Vec<OutsideAsset> = outside_placed
            .iter()
            .map(|p| OutsideAsset {
                slot: p.slot.clone(),
                component: keyed_component(p, &ids, &mut unresolved),
            })
            .collect();
        let tree = KeyedTree {
            root_name: self.avatar.name().to_owned(),
            slots,
            colliders: Vec::new(),
        };

        let not_read: HashSet<&String> = self.not_read.iter().collect();
        let mut hints = Hints {
            not_read: self.not_read.clone(),
            limit_reached: self.limit_reached,
            away,
            ..Hints::default()
        };
        hints.unfollowed = unresolved
            .into_iter()
            .filter(|(_, id)| !not_read.contains(id))
            .collect();

        // driven values: what the avatar's drive members point at
        let driven = driven_of(&tree, &self.drive_paths, &mut hints.without_drive_info);

        LiveAvatar {
            root_id: self.root_id,
            tree,
            outside,
            driven,
            ids,
            hints,
            stats: self.stats,
            drive_paths: self.drive_paths,
        }
    }
}

/// The keys the avatar's drive members point at, by the drive paths of each component type; a type without them
/// goes into `without`.
fn driven_of(
    tree: &KeyedTree,
    drive_paths: &HashMap<String, Option<Vec<String>>>,
    without: &mut BTreeSet<String>,
) -> BTreeSet<Key> {
    let mut driven = BTreeSet::new();
    for s in &tree.slots {
        for c in &s.components {
            match drive_paths.get(&c.key.ty).cloned().flatten() {
                None => {
                    without.insert(c.key.ty.clone());
                }
                Some(patterns) => {
                    for (path, t) in &c.members {
                        if let Val::Ref(k) = &t.value
                            && patterns.iter().any(|p| matches_path(path, p))
                        {
                            driven.insert(k.clone());
                        }
                    }
                }
            }
        }
    }
    driven
}

/// A slot's own fields in the keyed tree's form (`Name`, `Active`, `Position`, …).
fn slot_fields(slot: &Slot) -> Vec<(String, Typed)> {
    let mut fields = Vec::new();
    for (live, name) in SLOT_FIELDS {
        let Some(f) = slot_field(slot, live) else {
            continue;
        };
        let ty = match *name {
            "Name" | "Tag" => Ty::String,
            "Active" => Ty::Bool,
            "Position" | "Scale" => Ty::Float3,
            "Rotation" => Ty::FloatQ,
            _ => Ty::Long,
        };
        let value = coerce(Some(&ty), f.get("value").map_or(Val::Null, val_of));
        fields.push((
            (*name).to_owned(),
            Typed {
                ty: Some(ty),
                value,
            },
        ));
    }
    fields
}

/// Notes the ids of a slot's own fields, keyed under the slot `path`.
fn slot_field_ids(slot: &Slot, path: &str, ids: &mut HashMap<String, Key>) {
    for (live, name) in SLOT_FIELDS {
        if let Some(id) = slot_field(slot, live).and_then(|f| f["id"].as_str().map(str::to_owned)) {
            ids.insert(
                id,
                Key {
                    slot: path.to_owned(),
                    component: None,
                    member: (*name).to_owned(),
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avatars::tests::{connected, find};
    use crate::connection::Connection;
    use crate::fake::FakeResonite;
    use crate::step::run;

    const FE: &str = "[FrooxEngine]FrooxEngine.";

    fn key(slot: &str, ty: &str, index: usize, member: &str) -> Key {
        Key {
            slot: slot.into(),
            component: Some(ComponentKey {
                ty: format!("{FE}{ty}"),
                index,
            }),
            member: member.into(),
        }
    }

    fn field(slot: &str, name: &str) -> Key {
        Key {
            slot: slot.into(),
            component: None,
            member: name.into(),
        }
    }

    /// Reads the slot `id`; the definitions cache is handed in and back.
    fn read_with(
        c: &mut Connection,
        id: &str,
        structure: Structure,
        defs: Definitions,
    ) -> (Result<LiveAvatar, ReadError>, Definitions, usize) {
        let mut reader = AvatarReader::new(id, structure, defs);
        let sent = run(&mut reader, c);
        let (result, defs) = reader.into_parts();
        (result.unwrap().map(Collected::build), defs, sent)
    }

    /// Lists the avatars, then reads the one at `index` with the list's world structure and a warm cache;
    /// returns the requests of the second read.
    fn read(fake: &FakeResonite, c: &mut Connection, index: usize) -> (LiveAvatar, usize) {
        let (list, _, root) = find(c);
        let id = list.avatars[index].slot_id.clone();
        let structure = Structure::of(&root.unwrap());
        let (_, defs, _) = read_with(c, &id, structure.clone(), Definitions::new());
        let before = fake.request_log().len();
        let (live, _, _) = read_with(c, &id, structure, defs);
        (live.unwrap(), fake.request_log().len() - before)
    }

    fn read_id(c: &mut Connection, id: &str) -> LiveAvatar {
        read_with(c, id, Structure::default(), Definitions::new())
            .0
            .unwrap()
    }

    #[test]
    fn a_package_avipack_built_reads_in_one_request() {
        let (fake, mut c) = connected();
        let (live, sent) = read(&fake, &mut c, 1);
        assert_eq!(sent, 1, "everything is inside the package's own slot tree");
        assert_eq!(live.tree.slots[0].path, "");
        assert_eq!(live.tree.root_name, "Avipack Humanoid");
        assert!(live.tree.slot("Model/Armature/Hips").is_some());
        assert!(live.tree.slot("Head Proxy/Target").is_some());
        // two AvatarRoots on the root, told apart by their index
        assert!(
            live.get(&key("", "CommonAvatar.AvatarRoot", 1, "Enabled"))
                .is_some()
        );
        assert!(live.outside.is_empty());
        let hips = live.get(&key("", "BipedRig", 0, "Bones[Hips]")).unwrap();
        assert_eq!(hips.ty, Some(Ty::Reference));
        assert!(
            matches!(&hips.value, Val::Ref(k) if k.slot.ends_with("/Hips") && k.member.is_empty())
        );
        // the slot's own fields, typed as the expected tree types them
        let root = live.tree.slot("").unwrap();
        assert_eq!(
            root.field("Name").unwrap().value,
            Val::Text("Avipack Humanoid".into())
        );
        assert_eq!(root.field("Rotation").unwrap().ty, Some(Ty::FloatQ));
        assert!(matches!(&root.field("Position").unwrap().value, Val::Floats(f) if f.len() == 3));
    }

    #[test]
    fn paths_follow_the_expected_trees_rules() {
        let (fake, mut c) = connected();
        let (live, _) = read(&fake, &mut c, 1);
        let paths: Vec<&str> = live.tree.slots.iter().map(|s| s.path.as_str()).collect();
        // every proxy has one `Target`; numbering is per parent
        assert!(paths.contains(&"Head Proxy/Target"));
        assert!(!paths.iter().any(|p| p.contains("Target[1]")));
        let unique: HashSet<&&str> = paths.iter().collect();
        assert_eq!(unique.len(), paths.len(), "paths are unique");
        // a parent before its children
        for s in &live.tree.slots {
            if let Some(p) = &s.parent {
                let pi = paths.iter().position(|x| x == p).unwrap();
                let si = paths.iter().position(|x| *x == s.path).unwrap();
                assert!(pi < si);
            }
        }
        assert_eq!(
            child_paths("a", ["x", "y", "x", "z/w"]),
            ["a/x", "a/y", "a/x[1]", "a/z\\/w"]
        );
    }

    #[test]
    fn the_worn_avatars_outside_assets_are_followed_by_slot() {
        let (fake, mut c) = connected();
        let (live, sent) = read(&fake, &mut c, 0);
        // the avatar, the `<name> - Assets` slot once, Root (the shared ramp sits on Root itself)
        assert_eq!(sent, 3);
        assert_eq!(live.stats.component_reads, 0);
        let slots: Vec<String> = live
            .outside
            .iter()
            .map(|o| format!("{}#{}", o.slot, o.component.key.short_type()))
            .collect();
        assert!(
            slots.contains(
                &"[outside]Root/Assets/Avipack Humanoid.glb - Assets#StaticMesh".to_owned()
            )
        );
        assert!(slots.contains(&"[outside]Root#StaticTexture2D".to_owned()));
        assert!(slots.iter().any(|k| k.contains("SphereMesh")));
        // a renderer's mesh points at the outside asset by key
        let (_, renderer) = live.components_of("SkinnedMeshRenderer").next().unwrap();
        assert!(matches!(&renderer.member("Mesh").unwrap().value,
            Val::Ref(k) if k.slot.starts_with(OUTSIDE)));
        // where the worn avatar came from (`Root`) is not an asset: not followed, kept in the hints
        assert!(live.hints.unfollowed.iter().any(|(_, id)| id == "Root"));
        // the wearing user (SimpleAvatarProtection.User) is run-time state: left out
        let (_, protection) = live.components_of("SimpleAvatarProtection").next().unwrap();
        assert!(
            protection
                .members
                .iter()
                .all(|(k, _)| !k.starts_with("User"))
        );
        assert!(live.hints.not_read.is_empty());
        assert!(!live.hints.away);
    }

    #[test]
    fn without_the_structure_assets_are_read_by_id() {
        let (_fake, mut c) = connected();
        let (list, _, _) = find(&mut c);
        let live = read_id(&mut c, &list.avatars[0].slot_id);
        assert!(live.stats.component_reads > 0);
        assert!(live.outside.iter().all(|o| o.slot == OUTSIDE));
        assert!(
            live.outside
                .iter()
                .any(|o| o.component.key.short_type() == "StaticMesh" && o.component.key.index == 0)
        );
    }

    #[test]
    fn outside_reads_stop_at_the_limit() {
        let (_fake, mut c) = connected();
        let (list, _, _) = find(&mut c);
        let mut reader = AvatarReader::new(
            &list.avatars[0].slot_id,
            Structure::default(),
            Definitions::new(),
        );
        reader.outside_requests = MAX_OUTSIDE_REQUESTS - 2;
        run(&mut reader, &mut c);
        let live = reader.into_parts().0.unwrap().unwrap().build();
        assert_eq!(live.stats.component_reads, 2);
        assert!(live.hints.limit_reached);
        assert!(!live.hints.not_read.is_empty());
        let dangling: Vec<&String> = live
            .tree
            .entries()
            .into_iter()
            .filter_map(|(_, t)| match &t.value {
                Val::Dangling(id) => Some(id),
                _ => None,
            })
            .collect();
        assert!(live.hints.not_read.iter().any(|id| dangling.contains(&id)));
    }

    #[test]
    fn driven_fields_are_marked_with_resonites_definitions() {
        let (fake, mut c) = connected();
        let id = fake.slot_id("Test Avatar").unwrap();
        let (live, defs, _) = read_with(&mut c, &id, Structure::default(), Definitions::new());
        let live = live.unwrap();
        assert!(live.stats.definition_requests > 0);
        // the hat's Active is driven by a BooleanValueDriver (the test world's old
        // package has it on its one logic slot); its value is still read
        assert!(live.is_driven(&field("Model/Hat", "Active")));
        assert!(
            live.tree
                .slot("Model/Hat")
                .unwrap()
                .field("Active")
                .is_some()
        );
        assert!(!live.is_driven(&field("Model", "Active")));
        // a chain drives its bones' positions and rotations
        assert!(
            live.driven
                .iter()
                .any(|k| k.component.is_none() && k.member == "Rotation")
        );
        // the second read asks no definitions: the cache has them all
        let before = fake.request_log().len();
        let (again, _, _) = read_with(&mut c, &id, Structure::default(), defs);
        let again = again.unwrap();
        assert_eq!(again.stats.definition_requests, 0);
        assert_eq!(fake.request_log().len() - before, 1);
        assert_eq!(again.tree, live.tree);
        assert_eq!(again.driven, live.driven);
    }

    #[test]
    fn the_summary_counts_what_the_package_has() {
        let (fake, mut c) = connected();
        let id = fake.slot_id("Test Avatar").unwrap();
        let live = read_id(&mut c, &id);
        let s = Summary::of(&live);
        assert_eq!(s.meshes, 3, "{s:?}"); // Body, Hat, Body Light
        assert_eq!(s.materials, 2, "{s:?}"); // Skin, Cloth
        assert_eq!(s.toggles, 2, "{s:?}"); // Hat (exclusive group item), Smile
        assert_eq!(s.sliders, 1, "{s:?}"); // Sparse
        assert_eq!(s.dynamic_bone_chains, 2, "{s:?}");
        assert!(s.dynamic_bones > 0, "{s:?}");
        assert_eq!(s.outside_assets, 0);
        assert!(s.bytes > 0);
        assert_eq!(live.stats.requests, 1);
    }

    #[test]
    fn refresh_picks_up_a_change_and_notices_a_gone_avatar() {
        let (fake, mut c) = connected();
        let id = fake.slot_id("Test Avatar").unwrap();
        let first = read_id(&mut c, &id);
        let damping = key("Model/Armature/Hips", "DynamicBoneChain", 0, "Damping");
        let chain = first
            .ids
            .iter()
            .find(|(_, k)| {
                k.component == damping.component && k.slot == damping.slot && k.member.is_empty()
            })
            .unwrap()
            .0
            .clone();
        fake.edit_world(|w| {
            fn set(s: &mut Value, comp: &str) -> bool {
                for c in s["components"].as_array_mut().into_iter().flatten() {
                    if c["id"] == comp {
                        c["members"]["Damping"]["value"] = serde_json::json!(42.0);
                        return true;
                    }
                }
                s["children"]
                    .as_array_mut()
                    .is_some_and(|ch| ch.iter_mut().any(|c| set(c, comp)))
            }
            assert!(set(w, &chain));
        });
        let second = read_id(&mut c, &id);
        assert_ne!(first.get(&damping), second.get(&damping));
        assert_eq!(second.get(&damping).unwrap().value, Val::Float(42.0));
        assert_eq!(second.get(&damping).unwrap().ty, Some(Ty::Float));

        fake.remove_slot(&id);
        let (result, _, _) = read_with(&mut c, &id, Structure::default(), Definitions::new());
        assert_eq!(result, Err(ReadError::Gone));
    }

    #[test]
    fn the_away_swap_is_undone() {
        let (fake, mut c) = connected();
        let (list, _, _) = find(&mut c);
        let id = list.avatars[1].slot_id.clone();
        let present = read_id(&mut c, &id);
        // the wearer goes away: the renderer shows the away material, the real ones wait in _oldMaterials
        let indicator = present
            .ids
            .iter()
            .find(|(_, k)| {
                k.member.is_empty()
                    && k.component
                        .as_ref()
                        .is_some_and(|c| c.short_type() == AWAY_INDICATOR)
            })
            .unwrap()
            .0
            .clone();
        fake.edit_world(|w| {
            fn find<'a>(s: &'a mut Value, id: &str) -> Option<&'a mut Value> {
                if let Some(i) = s["components"]
                    .as_array()
                    .and_then(|cs| cs.iter().position(|c| c["id"] == id))
                {
                    return Some(&mut s["components"][i]);
                }
                s["children"]
                    .as_array_mut()?
                    .iter_mut()
                    .find_map(|c| find(c, id))
            }
            let renderer = find(w, &indicator).unwrap()["members"]["Renderer"]["targetId"]
                .as_str()
                .unwrap()
                .to_owned();
            let away = find(w, &indicator).unwrap()["members"]["AwayMaterial"].clone();
            let r = find(w, &renderer).unwrap();
            let real: Vec<Value> = r["members"]["Materials"]["elements"]
                .as_array()
                .unwrap()
                .clone();
            for e in r["members"]["Materials"]["elements"]
                .as_array_mut()
                .unwrap()
            {
                e["targetId"] = away["targetId"].clone();
            }
            let old: Vec<Value> = real
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    serde_json::json!({"$type": "reference", "id": format!("Reso_OLD{i}"),
                    "targetId": e["targetId"], "targetType": e["targetType"]})
                })
                .collect();
            find(w, &indicator).unwrap()["members"]["_oldMaterials"]["elements"] =
                Value::Array(old);
        });
        let away = read_id(&mut c, &id);
        assert!(away.hints.away);
        assert_eq!(away.tree, present.tree);
    }

    #[test]
    fn values_take_the_expected_trees_shape() {
        use serde_json::json;
        assert_eq!(
            val_of(&json!({"x": 1.0, "y": 2.5, "z": 0})),
            Val::Floats(vec![1.0, 2.5, 0.0])
        );
        assert_eq!(val_of(&json!({"x": 1, "y": 2})), Val::Ints(vec![1, 2]));
        assert_eq!(
            val_of(&json!({"r": 1, "g": 0.5, "b": 0, "a": 1, "profile": "sRGB"})),
            Val::Color([1.0, 0.5, 0.0, 1.0], "sRGB".into())
        );
        assert_eq!(val_of(&json!(3)), Val::Int(3));
        assert_eq!(val_of(&json!(3.5)), Val::Float(3.5));
        assert_eq!(
            ty_of("enum?", &json!({"enumType": "BlendMode"})),
            Some(Ty::Nullable(Box::new(Ty::Enum("BlendMode".into()))))
        );
        assert_eq!(
            ty_of("float3[]", &json!({})),
            Some(Ty::Array(Box::new(Ty::Float3)))
        );
        assert_eq!(ty_of("dictionary<enum>", &json!({})), Some(Ty::Dictionary));
        assert_eq!(
            coerce(Some(&Ty::Float3), val_of(&json!({"x": 0, "y": 1, "z": 0}))),
            Val::Floats(vec![0.0, 1.0, 0.0])
        );
        assert_eq!(coerce(Some(&Ty::Float), Val::Int(2)), Val::Float(2.0));
    }
}
