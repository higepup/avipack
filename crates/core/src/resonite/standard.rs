//! The Resonite avatar standard (tasks 087, 088; doc/resonite_avatar.md, avatar standard and the standard page):
//! the avatar's parts as dynamic variables `Avatar/<name>` in an `Avatar` space on the root, so other systems find
//! them by name.
//!
//! ```text
//! <avatar>                      DynamicVariableSpace "Avatar"; Avatar/Root, Avatar/Name, Base, Base.Variant; User,
//!                               HasUser, Voice, EyeData, MouthData (switched on) with their assigners; the
//!                               collider flags; the menu colour
//!   Assets/Materials/<material> Avatar/Material.<material>, Material.<material>.Away
//!   Model/<mesh>                Avatar/Renderer.<mesh>, Renderer.<mesh>.Enabled, Blendshape.<key>; per material
//!                               slot a DynamicReferenceVariableDriver on the renderer's Materials element
//!   Model/Renderers             (switched on) every mesh moved under it; Avatar/Renderers, Avatar/Visible
//!   Model/<armature>/<bone>     Avatar/Bone.<bone>, Avatar/BodyNode.<node> (humanoid bones)
//!   <proxy>, <hand>/<anchor>    Avatar/Proxy.<node>, Avatar/Anchor.<point>.<side>
//!   Head Proxy                  VisemeAnalyzer, VisemeAnalyzer.Silence, VisemeAnalyzer.Strength (+ a driver per
//!                               DirectVisemeDriver), Volume (a VolumeMeter on the voice)
//!   Context menu                Avatar/Menu
//!   Systems                     Avatar/Systems: where the standard's systems are installed
//! ```
//!
//! [`entries`] is the one list of the standard's variables with what happens to each, for the writer ([`add`])
//! and the Avatar Standards page alike; [`Found::of`] makes its input from the config and the derived data (the
//! UI), [`add`] from the built package.

use std::collections::{BTreeMap, BTreeSet};

use super::Built;
use super::avatar::members;
use super::bson::Value;
use super::record::{ComponentIds, M, SlotId, Tree};
use crate::config::{
    AvatarConfig, AvatarStandard, CyclerAction, Placement, ShapeKeyPurpose, ToggleAction, parse_rgb,
};
use crate::derived::DerivedData;
use crate::unity::meta::map_humanoid;

/// The standard's space.
pub const SPACE: &str = "Avatar";

/// The slot the standard's systems are installed under.
pub const SYSTEMS_SLOT: &str = "Systems";

/// The slot every mesh moves under while `Renderers` or `Visible` is on.
pub const RENDERERS_SLOT: &str = "Renderers";

/// The avatar setup's proxies by `BodyNode` name, in the order the avatar setup writes them.
pub const PROXY_NODES: [&str; 11] = [
    "Head",
    "Hips",
    "Chest",
    "LeftHand",
    "RightHand",
    "LeftLowerArm",
    "RightLowerArm",
    "LeftFoot",
    "RightFoot",
    "LeftLowerLeg",
    "RightLowerLeg",
];

/// The avatar setup's tool anchors per hand, in the order written (`AvatarToolAnchor.AnchorPoint`).
pub const ANCHOR_POINTS: [&str; 3] = ["Tool", "GrabArea", "Toolshelf"];

/// The standard page's sections (the wiki's): what Resonite fills on equip, the armature, the rest of the avatar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    Equip,
    Armature,
    Avatar,
    /// The proposals (task 094: the ones that can be set are written); drawn as one part at the end, so
    /// not in [`Section::ALL`].
    Proposals,
}

impl Section {
    /// The sections with a part per context.
    pub const ALL: [Section; 3] = [Section::Equip, Section::Armature, Section::Avatar];
}

/// What an entry belongs to; each context has its own switch ([`AvatarStandard`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Context {
    User,
    Bones,
    BodyNodes,
    Proxies,
    Anchors,
    Colliders,
    Avatar,
    Materials,
    Renderers,
    Blendshapes,
    Voice,
    Menu,
    /// The proposals that can be written once set (task 094).
    Proposals,
}

impl Context {
    /// In page order: by section, then as the page lists them.
    pub const ALL: [Context; 13] = [
        Context::User,
        Context::Bones,
        Context::BodyNodes,
        Context::Proxies,
        Context::Anchors,
        Context::Colliders,
        Context::Avatar,
        Context::Materials,
        Context::Renderers,
        Context::Blendshapes,
        Context::Voice,
        Context::Menu,
        Context::Proposals,
    ];

    pub fn section(self) -> Section {
        match self {
            Context::User => Section::Equip,
            Context::Bones
            | Context::BodyNodes
            | Context::Proxies
            | Context::Anchors
            | Context::Colliders => Section::Armature,
            Context::Proposals => Section::Proposals,
            _ => Section::Avatar,
        }
    }

    /// Whether the context's switch is on (the master switch aside).
    pub fn on(self, s: &AvatarStandard) -> bool {
        match self {
            Context::User => s.user,
            Context::Bones => s.bones,
            Context::BodyNodes => s.body_nodes,
            Context::Proxies => s.proxies,
            Context::Anchors => s.anchors,
            Context::Colliders => s.colliders,
            Context::Avatar => s.avatar,
            Context::Materials => s.materials,
            Context::Renderers => s.renderers,
            Context::Blendshapes => s.blendshapes,
            Context::Voice => s.voice,
            Context::Menu => s.menu,
            Context::Proposals => s.proposals,
        }
    }

    /// The context's switch.
    pub fn switch(self, s: &mut AvatarStandard) -> &mut bool {
        match self {
            Context::User => &mut s.user,
            Context::Bones => &mut s.bones,
            Context::BodyNodes => &mut s.body_nodes,
            Context::Proxies => &mut s.proxies,
            Context::Anchors => &mut s.anchors,
            Context::Colliders => &mut s.colliders,
            Context::Avatar => &mut s.avatar,
            Context::Materials => &mut s.materials,
            Context::Renderers => &mut s.renderers,
            Context::Blendshapes => &mut s.blendshapes,
            Context::Voice => &mut s.voice,
            Context::Menu => &mut s.menu,
            Context::Proposals => &mut s.proposals,
        }
    }

    /// The context's key in [`AvatarStandard::placement`]: its switch's name in the project file.
    pub fn id(self) -> &'static str {
        match self {
            Context::User => "user",
            Context::Bones => "bones",
            Context::BodyNodes => "bodyNodes",
            Context::Proxies => "proxies",
            Context::Anchors => "anchors",
            Context::Colliders => "colliders",
            Context::Avatar => "avatar",
            Context::Materials => "materials",
            Context::Renderers => "renderers",
            Context::Blendshapes => "blendshapes",
            Context::Voice => "voice",
            Context::Menu => "menu",
            Context::Proposals => "proposals",
        }
    }

    /// Where the context's variables are added: the project's choice, else a new slot
    /// [`DEFAULT_PLACEMENT_SLOT`](crate::config::DEFAULT_PLACEMENT_SLOT) under the root.
    pub fn placement(self, s: &AvatarStandard) -> Placement {
        s.placement
            .get(self.id())
            .cloned()
            .unwrap_or_else(Placement::default_new_slot)
    }

    /// Whether its variables go on a new slot without a name (an empty path in its picker, task 127): they are
    /// not written.
    fn unnamed_slot(self, s: &AvatarStandard) -> bool {
        matches!(self.placement(s), Placement::NewSlot(p) if crate::config::suffix_parts(&p.suffix).is_empty())
    }

    /// Whether its variables point at the avatar setup's parts (none without it).
    fn needs_setup(self) -> bool {
        matches!(
            self,
            Context::User
                | Context::Proxies
                | Context::Anchors
                | Context::Colliders
                | Context::Voice
        )
    }
}

/// The variable's type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Slot,
    Text,
    Bool,
    Float,
    User,
    Voice,
    EyeData,
    MouthData,
    Material,
    Renderer,
    VisemeAnalyzer,
    FloatField,
    Color,
    Sprite,
}

impl Kind {
    /// The Resonite type as the standard names it (shown on the page).
    pub fn type_name(self) -> &'static str {
        match self {
            Kind::Slot => "Slot",
            Kind::Text => "string",
            Kind::Bool => "bool",
            Kind::Float => "float",
            Kind::User => "User",
            Kind::Voice => "IWorldAudioDataSource",
            Kind::EyeData => "IEyeDataSourceComponent",
            Kind::MouthData => "IMouthTrackingSourceComponent",
            Kind::Material => "IAssetProvider<Material>",
            Kind::Renderer => "SkinnedMeshRenderer",
            Kind::VisemeAnalyzer => "VisemeAnalyzer",
            Kind::FloatField => "IField<float>",
            Kind::Color => "colorX",
            Kind::Sprite => "IAssetProvider<Sprite>",
        }
    }

    /// The engine type a reference variable of this kind holds (none for values).
    fn engine_type(self) -> Option<&'static str> {
        Some(match self {
            Kind::Slot => "[FrooxEngine]FrooxEngine.Slot",
            Kind::User => "[FrooxEngine]FrooxEngine.User",
            Kind::Voice => "[FrooxEngine]FrooxEngine.IWorldAudioDataSource",
            Kind::EyeData => "[FrooxEngine]FrooxEngine.IEyeDataSourceComponent",
            Kind::MouthData => "[FrooxEngine]FrooxEngine.IMouthTrackingSourceComponent",
            Kind::Material => MATERIAL,
            Kind::Renderer => "[FrooxEngine]FrooxEngine.SkinnedMeshRenderer",
            Kind::VisemeAnalyzer => "[FrooxEngine]FrooxEngine.VisemeAnalyzer",
            Kind::FloatField => "[FrooxEngine]FrooxEngine.IField<float>",
            Kind::Sprite => {
                "[FrooxEngine]FrooxEngine.IAssetProvider<[FrooxEngine]FrooxEngine.Sprite>"
            }
            Kind::Text | Kind::Bool | Kind::Float | Kind::Color => return None,
        })
    }

    /// The type argument of a value variable or field of this kind.
    fn value_type(self) -> &'static str {
        match self {
            Kind::Text => "string",
            Kind::Bool => "bool",
            Kind::Float => "float",
            Kind::Color => "colorX",
            _ => unreachable!("not a value kind"),
        }
    }
}

const MATERIAL: &str = "[FrooxEngine]FrooxEngine.IAssetProvider<[FrooxEngine]FrooxEngine.Material>";

/// What an entry stands for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Root,
    Name,
    Systems,
    Base,
    BaseVariant,
    IsAway,
    User,
    HasUser,
    Voice,
    EyeData,
    MouthData,
    /// A material by name; none for a submesh without one (the placeholder material).
    Material(Option<String>),
    /// The material shown instead of this one while the wearer is away.
    MaterialAway(String),
    Renderers,
    Visible,
    Renderer(String),
    RendererEnabled(String),
    /// A shape key by name (on every mesh that has it).
    Blendshape(String),
    Bone(String),
    /// A humanoid bone: its `BodyNode` name and the bone.
    BodyNode {
        node: String,
        bone: String,
    },
    BodyNodeBone,
    BodyNodeHidden,
    /// A proxy by its `BodyNode` name.
    Proxy(String),
    /// A tool anchor: point and side.
    Anchor {
        point: String,
        side: String,
    },
    SimplifiedCollider,
    RigColliders,
    VisemeAnalyzer,
    Silence,
    Strength,
    Volume,
    VoiceOverride,
    Menu,
    MenuColor,
    MenuIcon,
    /// The proposal's booper: the slot a boop is felt at (task 094).
    Booper,
    /// The proposal's slot where systems add their menu toggles (task 094).
    MenuToggles,
    /// A colour of the proposal's `Color.<name>` (`Primary`, `Secondary`, `Tertiary`; task 094).
    Color(String),
}

/// How an entry is switched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// Written unless switched off ([`AvatarStandard::off`]).
    On,
    /// Written only when switched on ([`AvatarStandard::on`]): components Resonite fills on equip, or a change to
    /// the avatar's behaviour.
    Off,
    /// Written when the user gives it a value.
    Value,
    /// Never written ([`Status::NotWritten`] says why).
    Never,
}

/// Why a variable is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The bones don't map to a humanoid: no avatar setup, nothing to point at.
    NoAvatarSetup,
    /// Resonite has no component that gives the away state to a field.
    NoAwayState,
    /// The app makes no stand-in bones.
    NoFakeBones,
    /// For a system that hides body parts.
    NoHiding,
    /// For a system that changes the voice.
    VoiceOverride,
    /// Menu icons are not built for Resonite yet.
    MenuIcons,
    /// A toggle, slider, cycler or the face moves the key already (one driver per value).
    KeyMoved,
    /// No mesh in the package has the key.
    KeyMissing,
    /// The away material is not in the package.
    MaterialMissing,
    /// The slot it points at (or a new slot's parent) is not in the package (task 094).
    SlotMissing,
    /// The colour is not `#rrggbb` (task 094).
    BadColor,
    /// It goes on a new slot without a name: the slot picker's path is empty (task 127).
    NoSlotName,
    /// `IsBooped` needs the booper's button, a component the app doesn't make.
    NoBoopButton,
    /// Fonts are assets the app doesn't ingest.
    NoFonts,
    /// The user's id and name need components that fill them on equip, which the app doesn't write.
    NoUserExpansion,
    /// The material name list needs a list component the app doesn't make.
    NoNameList,
    /// Renderer spatial variables need per-area overrides the app doesn't make.
    NoSpatial,
}

/// What happens to an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Written,
    /// Switched off (itself, its context or the whole standard).
    Off,
    /// Needs a value from the user; not written until it has one.
    NeedsValue,
    NotWritten(Reason),
}

/// One variable of the standard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub context: Context,
    pub key: Key,
    pub kind: Kind,
    /// The name the standard gives it, without `Avatar/`.
    pub default_name: String,
    /// What [`AvatarStandard::off`], [`AvatarStandard::on`] and [`AvatarStandard::names`] are keyed by: the
    /// default name, with `#<type>` for the menu's colour and icon (the standard gives them the menu's name).
    pub id: String,
    /// The name written: the user's, else the default.
    pub name: String,
    pub switch: Switch,
    pub status: Status,
    /// Whether it is written ([`Status::Written`]).
    pub on: bool,
}

impl Entry {
    /// The full variable name, `Avatar/<name>`.
    pub fn variable(&self) -> String {
        format!("{SPACE}/{}", self.name)
    }

    /// What the user has to fix before it can be written: something they set that is not a colour, is gone from the
    /// package or has no name. None for an optional value that was never set ([`Status::NeedsValue`]).
    pub fn to_fix(&self) -> Option<Reason> {
        match self.status {
            Status::NotWritten(
                r @ (Reason::NoSlotName
                | Reason::BadColor
                | Reason::SlotMissing
                | Reason::MaterialMissing),
            ) => Some(r),
            _ => None,
        }
    }
}

/// A proposal to the standard: shown; written once set when it needs only a slot or a colour (task 094), else never (doc/resonite_avatar.md, the standard page).
pub struct Proposal {
    pub name: &'static str,
    pub type_name: &'static str,
    /// The proposal it belongs to.
    pub group: &'static str,
    /// Why it is never written; none: written once set (an [`Entry`] of [`Context::Proposals`] with the same id).
    pub never: Option<Reason>,
}

/// The standard's proposals (the wiki's of 2026-12-18), in its order.
pub const PROPOSALS: &[Proposal] = &[
    Proposal {
        name: "Booper",
        type_name: "Slot",
        group: "Booper",
        never: None,
    },
    Proposal {
        name: "IsBooped",
        type_name: "bool",
        group: "Booper",
        never: Some(Reason::NoBoopButton),
    },
    Proposal {
        name: "MenuToggles",
        type_name: "Slot",
        group: "MenuToggles",
        never: None,
    },
    Proposal {
        name: "Override.Renderer.VariableName",
        type_name: "string",
        group: "Renderer spatial variables",
        never: Some(Reason::NoSpatial),
    },
    Proposal {
        name: "User.UserId",
        type_name: "string",
        group: "User variable expansion",
        never: Some(Reason::NoUserExpansion),
    },
    Proposal {
        name: "User.Username",
        type_name: "string",
        group: "User variable expansion",
        never: Some(Reason::NoUserExpansion),
    },
    Proposal {
        name: "Material.Name.List",
        type_name: "IValue<string>",
        group: "Material name list",
        never: Some(Reason::NoNameList),
    },
    Proposal {
        name: "Color.Primary",
        type_name: "colorX",
        group: "Colors",
        never: None,
    },
    Proposal {
        name: "Color.Secondary",
        type_name: "colorX",
        group: "Colors",
        never: None,
    },
    Proposal {
        name: "Color.Tertiary",
        type_name: "colorX",
        group: "Colors",
        never: None,
    },
    Proposal {
        name: "Font",
        type_name: "IAssetProvider<Font>",
        group: "Fonts",
        never: Some(Reason::NoFonts),
    },
    Proposal {
        name: "Font.Fallbacks",
        type_name: "SyncAssetList<Font>",
        group: "Fonts",
        never: Some(Reason::NoFonts),
    },
    Proposal {
        name: "Font.Display",
        type_name: "IAssetProvider<Font>",
        group: "Fonts",
        never: Some(Reason::NoFonts),
    },
    Proposal {
        name: "Font.Display.Fallbacks",
        type_name: "SyncAssetList<Font>",
        group: "Fonts",
        never: Some(Reason::NoFonts),
    },
];

/// The proposal's colours, `Color.<name>`.
pub const COLORS: [&str; 3] = ["Primary", "Secondary", "Tertiary"];

/// What the avatar has for the standard.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    /// Materials, each once (none: a submesh without material).
    pub materials: Vec<Option<String>>,
    pub meshes: Vec<String>,
    pub bones: Vec<String>,
    /// `(BodyNode name, bone)` per mapped humanoid bone.
    pub body_nodes: Vec<(String, String)>,
    /// Whether the package has a context menu.
    pub menu: bool,
    /// Whether the top menu has a colour of its own (`menu.top.color`).
    pub menu_color: bool,
    /// Whether the package gets the avatar setup (the bones map to a humanoid).
    pub avatar_setup: bool,
    /// Shape key name -> whether a mesh has it free (no toggle, slider, cycler or face driver moves it there).
    pub shape_keys: BTreeMap<String, bool>,
}

impl Found {
    /// What the base package of `config` gets, from the derived data (the Avatar Standards page): the meshes that
    /// are not Off and their copies, their materials and the ones toggles swap in, the bones, the humanoid map,
    /// a menu when there are menu items.
    pub fn of(config: &AvatarConfig, derived: &DerivedData) -> Found {
        let Some(model) = derived.model.as_ref() else {
            return Found::default();
        };
        let mut found = Found::default();
        let mut materials = Vec::new();
        let mut add_material = |m: Option<String>| {
            if !materials.contains(&m) {
                materials.push(m);
            }
        };
        let moved = moved_keys(config);
        let keys = |found: &mut Found, mesh: &str, names: &mut dyn Iterator<Item = &String>| {
            for k in names {
                let free = !is_moved(config, &moved, mesh, k);
                *found.shape_keys.entry(k.clone()).or_default() |= free;
            }
        };
        for mesh in &model.meshes {
            if config.mesh_excluded(&mesh.name) {
                continue;
            }
            found.meshes.push(mesh.name.clone());
            mesh.material_slots
                .iter()
                .cloned()
                .for_each(&mut add_material);
            let mut names = mesh
                .shape_keys
                .iter()
                .filter(|k| !k.separator)
                .map(|k| &k.name);
            keys(&mut found, &mesh.name, &mut names);
        }
        for c in &config.clones {
            if !config.mesh_excluded(&c.name) && found.meshes.contains(&c.source) {
                found.meshes.push(c.name.clone());
            }
        }
        for t in &config.toggles {
            for a in &t.actions {
                if let ToggleAction::Material { material, .. } = a {
                    add_material(Some(material.clone()));
                }
            }
        }
        found.materials = materials;
        if let Some(a) = &model.armature {
            found.bones = a.bones.iter().map(|b| b.name.clone()).collect();
            if let Some(map) = map_humanoid(a).0 {
                found.body_nodes = map
                    .iter()
                    .map(|(h, bone)| (super::avatar::body_node(h), bone.to_owned()))
                    .collect();
            }
        }
        found.menu = super::toggles::menu_items(config, derived, None) > 0;
        found.menu_color = config.menu.top.rgb().is_some();
        found.avatar_setup = !super::avatar::missing(config, None, derived)
            .contains(&super::avatar::Missing::Humanoid);
        found
    }

    /// What a built package has (before [`add`]).
    pub(super) fn of_built(built: &Built, config: &AvatarConfig, derived: &DerivedData) -> Found {
        let tree = &built.builder.tree;
        let menu = tree
            .children(tree.root())
            .iter()
            .any(|s| tree.name(*s) == super::toggles::MENU_SLOT);
        let body_nodes = derived
            .model
            .as_ref()
            .and_then(|m| m.armature.as_ref())
            .and_then(|a| map_humanoid(a).0)
            .map(|map| {
                map.iter()
                    .filter(|(_, bone)| built.bones.contains_key(*bone))
                    .map(|(h, bone)| (super::avatar::body_node(h), bone.to_owned()))
                    .collect()
            })
            .unwrap_or_default();
        let moved = moved_keys(config);
        let mut shape_keys: BTreeMap<String, bool> = BTreeMap::new();
        for m in &built.meshes {
            for k in &m.blendshapes {
                *shape_keys.entry(k.clone()).or_default() |= !is_moved(config, &moved, &m.name, k);
            }
        }
        Found {
            materials: built.materials.keys().cloned().collect(),
            meshes: built.meshes.iter().map(|m| m.name.clone()).collect(),
            bones: built.bones.keys().cloned().collect(),
            body_nodes,
            menu,
            menu_color: menu && built.menu_color.is_some() && config.menu.top.rgb().is_some(),
            avatar_setup: built.avatar.is_some(),
            shape_keys,
        }
    }
}

/// The `(mesh, key)` pairs something else moves: a toggle's or cycler's key, and a key with a purpose (viseme,
/// eyelid, toggle, slider, face tracking). A `Blendshape.<key>` field leaves them alone (one driver per value).
pub fn moved_keys(config: &AvatarConfig) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for k in &config.shape_keys {
        if !matches!(
            k.purpose,
            ShapeKeyPurpose::Unassigned | ShapeKeyPurpose::Ignored
        ) {
            out.insert((k.mesh.clone(), k.key.clone()));
        }
    }
    for t in &config.toggles {
        for a in &t.actions {
            if let ToggleAction::ShapeKey { mesh, key, .. } = a {
                out.insert((mesh.clone(), key.clone()));
            }
        }
        for o in &t.options {
            for a in &o.actions {
                if let CyclerAction::ShapeKey { mesh, key, .. } = a {
                    out.insert((mesh.clone(), key.clone()));
                }
            }
        }
    }
    out
}

/// Whether `key` on `mesh` (or on the mesh a copy was made from) is moved by something else.
fn is_moved(
    config: &AvatarConfig,
    moved: &BTreeSet<(String, String)>,
    mesh: &str,
    key: &str,
) -> bool {
    let source = config
        .clones
        .iter()
        .find(|c| c.name == mesh)
        .map(|c| c.source.as_str());
    [Some(mesh), source]
        .into_iter()
        .flatten()
        .any(|m| moved.contains(&(m.to_owned(), key.to_owned())))
}

/// A name as a dynamic variable takes it: letters, digits, spaces, `-`, `.` and `_` stay, anything else becomes
/// `_` (the standard's rule for bone names); trimmed, never empty.
pub fn clean(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '.' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "_".to_owned() } else { s }
}

/// One row before names are made unique and statuses decided.
struct Raw {
    context: Context,
    key: Key,
    kind: Kind,
    name: String,
    switch: Switch,
    /// For [`Switch::Value`]: whether it has a value; for any switch: a reason it can't be written.
    has_value: bool,
    problem: Option<Reason>,
}

fn raw(context: Context, key: Key, kind: Kind, name: impl Into<String>, switch: Switch) -> Raw {
    Raw {
        context,
        key,
        kind,
        name: name.into(),
        switch,
        has_value: true,
        problem: None,
    }
}

/// Every variable of the standard for `found`, in page order ([`Context::ALL`]), with the user's switches, values
/// and names applied. Default names are made unique (`_2`, `_3`, ...) where two parts clean to the same name.
pub fn entries(s: &AvatarStandard, found: &Found) -> Vec<Entry> {
    use Context as C;
    use Kind as K;
    let mut rows: Vec<Raw> = Vec::new();
    // filled on equip
    for (key, kind, name) in [
        (Key::User, K::User, "User"),
        (Key::HasUser, K::Bool, "HasUser"),
        (Key::Voice, K::Voice, "Voice"),
        (Key::EyeData, K::EyeData, "EyeData"),
        (Key::MouthData, K::MouthData, "MouthData"),
    ] {
        rows.push(raw(C::User, key, kind, name, Switch::Off));
    }
    // armature
    for b in &found.bones {
        rows.push(raw(
            C::Bones,
            Key::Bone(b.clone()),
            K::Slot,
            format!("Bone.{}", clean(b)),
            Switch::On,
        ));
    }
    for (node, bone) in &found.body_nodes {
        rows.push(raw(
            C::BodyNodes,
            Key::BodyNode {
                node: node.clone(),
                bone: bone.clone(),
            },
            K::Slot,
            format!("BodyNode.{node}"),
            Switch::On,
        ));
    }
    let never = |rows: &mut Vec<Raw>, c, key, kind, name: &str, why| {
        let mut r = raw(c, key, kind, name, Switch::Never);
        r.problem = Some(why);
        rows.push(r);
    };
    never(
        &mut rows,
        C::BodyNodes,
        Key::BodyNodeBone,
        K::Slot,
        "BodyNode.<node>.Bone",
        Reason::NoFakeBones,
    );
    never(
        &mut rows,
        C::BodyNodes,
        Key::BodyNodeHidden,
        K::Bool,
        "BodyNode.<node>.Hidden",
        Reason::NoHiding,
    );
    for node in PROXY_NODES {
        rows.push(raw(
            C::Proxies,
            Key::Proxy(node.into()),
            K::Slot,
            format!("Proxy.{node}"),
            Switch::On,
        ));
    }
    for side in ["Left", "Right"] {
        for point in ANCHOR_POINTS {
            rows.push(raw(
                C::Anchors,
                Key::Anchor {
                    point: point.into(),
                    side: side.into(),
                },
                K::Slot,
                format!("Anchor.{point}.{side}"),
                Switch::On,
            ));
        }
    }
    rows.push(raw(
        C::Colliders,
        Key::SimplifiedCollider,
        K::Bool,
        "SimplifiedColliderEnabled",
        Switch::On,
    ));
    rows.push(raw(
        C::Colliders,
        Key::RigColliders,
        K::Bool,
        "RigCollidersEnabled",
        Switch::On,
    ));
    // the avatar
    rows.push(raw(C::Avatar, Key::Root, K::Slot, "Root", Switch::On));
    rows.push(raw(C::Avatar, Key::Name, K::Text, "Name", Switch::On));
    let value = |c, key, kind, name: String, has: bool, problem: Option<Reason>| {
        let mut r = raw(c, key, kind, name, Switch::Value);
        r.has_value = has;
        r.problem = problem;
        r
    };
    rows.push(value(
        C::Avatar,
        Key::Base,
        K::Text,
        "Base".into(),
        !s.base.trim().is_empty(),
        None,
    ));
    rows.push(value(
        C::Avatar,
        Key::BaseVariant,
        K::Text,
        "Base.Variant".into(),
        !s.base_variant.trim().is_empty(),
        None,
    ));
    rows.push(raw(C::Avatar, Key::Systems, K::Slot, "Systems", Switch::On));
    never(
        &mut rows,
        C::Avatar,
        Key::IsAway,
        K::Bool,
        "IsAway",
        Reason::NoAwayState,
    );
    for m in &found.materials {
        let base = clean(m.as_deref().unwrap_or("Default"));
        rows.push(raw(
            C::Materials,
            Key::Material(m.clone()),
            K::Material,
            format!("Material.{base}"),
            Switch::On,
        ));
    }
    for m in found.materials.iter().flatten() {
        let away = s.away_materials.get(m).filter(|a| !a.is_empty());
        let missing = away.is_some_and(|a| !found.materials.contains(&Some(a.clone())));
        rows.push(value(
            C::Materials,
            Key::MaterialAway(m.clone()),
            K::Material,
            format!("Material.{}.Away", clean(m)),
            away.is_some(),
            missing.then_some(Reason::MaterialMissing),
        ));
    }
    rows.push(raw(
        C::Renderers,
        Key::Renderers,
        K::Slot,
        "Renderers",
        Switch::Off,
    ));
    rows.push(raw(
        C::Renderers,
        Key::Visible,
        K::Bool,
        "Visible",
        Switch::Off,
    ));
    for m in &found.meshes {
        rows.push(raw(
            C::Renderers,
            Key::Renderer(m.clone()),
            K::Renderer,
            format!("Renderer.{}", clean(m)),
            Switch::On,
        ));
    }
    for m in &found.meshes {
        rows.push(raw(
            C::Renderers,
            Key::RendererEnabled(m.clone()),
            K::Bool,
            format!("Renderer.{}.Enabled", clean(m)),
            Switch::Off,
        ));
    }
    for k in &s.blendshape_keys {
        let problem = match found.shape_keys.get(k) {
            None => Some(Reason::KeyMissing),
            Some(false) => Some(Reason::KeyMoved),
            Some(true) => None,
        };
        rows.push(value(
            C::Blendshapes,
            Key::Blendshape(k.clone()),
            K::Float,
            format!("Blendshape.{}", clean(k)),
            true,
            problem,
        ));
    }
    for (key, kind, name) in [
        (Key::VisemeAnalyzer, K::VisemeAnalyzer, "VisemeAnalyzer"),
        (Key::Silence, K::FloatField, "VisemeAnalyzer.Silence"),
        (Key::Strength, K::Float, "VisemeAnalyzer.Strength"),
        (Key::Volume, K::FloatField, "Volume"),
    ] {
        rows.push(raw(C::Voice, key, kind, name, Switch::On));
    }
    never(
        &mut rows,
        C::Voice,
        Key::VoiceOverride,
        K::Voice,
        "VisemeAnalyzer.VoiceOverride",
        Reason::VoiceOverride,
    );
    if found.menu {
        rows.push(raw(C::Menu, Key::Menu, K::Slot, "Menu", Switch::On));
        rows.push(value(
            C::Menu,
            Key::MenuColor,
            K::Color,
            "Menu".into(),
            found.menu_color,
            None,
        ));
        never(
            &mut rows,
            C::Menu,
            Key::MenuIcon,
            K::Sprite,
            "Menu",
            Reason::MenuIcons,
        );
    }
    // the proposals that need only a slot or a colour (task 094)
    for (key, name) in [(Key::Booper, "Booper"), (Key::MenuToggles, "MenuToggles")] {
        let target = s.slots.get(name);
        let missing = target.is_some_and(|t| !super::custom::has_target(found, t));
        let unnamed = matches!(target, Some(crate::config::SlotTarget::NewSlot { suffix, .. })
            if crate::config::suffix_parts(suffix).is_empty());
        rows.push(value(
            C::Proposals,
            key,
            K::Slot,
            name.into(),
            target.is_some(),
            if unnamed {
                Some(Reason::NoSlotName)
            } else {
                missing.then_some(Reason::SlotMissing)
            },
        ));
    }
    for c in COLORS {
        let name = format!("Color.{c}");
        let v = s.colors.get(&name).map(|v| v.trim()).unwrap_or("");
        rows.push(value(
            C::Proposals,
            Key::Color(c.to_owned()),
            K::Color,
            name,
            !v.is_empty(),
            (!v.is_empty() && parse_rgb(v).is_none()).then_some(Reason::BadColor),
        ));
    }

    let mut taken = BTreeSet::new();
    rows.into_iter()
        .map(|r| {
            // the menu's colour and icon share the menu's name (a variable is its name and type)
            let suffix = match r.key {
                Key::MenuColor => "#colorX",
                Key::MenuIcon => "#Sprite",
                _ => "",
            };
            let mut default_name = r.name.clone();
            let mut n = 2;
            while !taken.insert(format!("{default_name}{suffix}")) {
                default_name = format!("{}_{n}", r.name);
                n += 1;
            }
            let id = format!("{default_name}{suffix}");
            // the standard's names are fixed (task 093): that is its point
            let name = default_name.clone();
            let context_on = s.enabled && r.context.on(s);
            let status = match r.switch {
                Switch::Never => Status::NotWritten(r.problem.unwrap_or(Reason::NoAvatarSetup)),
                _ if r.context.needs_setup() && !found.avatar_setup => {
                    Status::NotWritten(Reason::NoAvatarSetup)
                }
                Switch::Value if !r.has_value => Status::NeedsValue,
                _ if r.problem.is_some() => Status::NotWritten(r.problem.unwrap()),
                Switch::On | Switch::Value if !context_on || s.off.contains(&id) => Status::Off,
                Switch::Off if !context_on || !s.on.contains(&id) => Status::Off,
                _ if r.context.unnamed_slot(s) => Status::NotWritten(Reason::NoSlotName),
                _ => Status::Written,
            };
            Entry {
                context: r.context,
                key: r.key,
                kind: r.kind,
                default_name,
                id,
                name,
                switch: r.switch,
                on: status == Status::Written,
                status,
            }
        })
        .collect()
}

/// A `DynamicReferenceVariable<T>` named `e`'s variable holding `target`.
fn reference_variable(
    tree: &mut Tree,
    slot: SlotId,
    e: &Entry,
    target: Option<&str>,
) -> ComponentIds {
    let ty = e.kind.engine_type().expect("a reference kind");
    let mut c = tree.component(slot, &format!("DynamicReferenceVariable<{ty}>"));
    c.value("VariableName", e.variable())
        .reference("Reference", target)
        .value("OverrideOnLink", false);
    c.finish()
}

/// A `DynamicValueVariable<T>` named `e`'s variable with `value`.
fn value_variable(tree: &mut Tree, slot: SlotId, e: &Entry, value: Value) -> ComponentIds {
    let mut c = tree.component(
        slot,
        &format!("DynamicValueVariable<{}>", e.kind.value_type()),
    );
    c.value("VariableName", e.variable())
        .value("Value", value)
        .value("OverrideOnLink", false);
    c.finish()
}

/// A `DynamicField<T>` that ties `e`'s variable to the field `target`.
fn field(tree: &mut Tree, slot: SlotId, e: &Entry, target: &str) {
    let mut c = tree.component(slot, &format!("DynamicField<{}>", e.kind.value_type()));
    c.value("VariableName", e.variable())
        .reference("TargetField", Some(target))
        .value("OverrideOnLink", false);
    c.finish();
}

/// An avatar assigner (`AvatarUserReferenceAssigner` and the data source assigners) that fills `target` when the
/// avatar is worn.
fn assigner(tree: &mut Tree, slot: SlotId, ty: &str, target: &str) {
    let m = if ty == "CommonAvatar.AvatarUserReferenceAssigner" {
        let mut m = members::avatar_user_reference_assigner();
        m.set("References", M::List(vec![M::V(Value::str(target))]));
        m
    } else {
        // `TargetReference` alone, like the voice and eye data assigners the creator writes
        let mut m = members::avatar_voice_source_assigner();
        m.set("TargetReference", M::V(Value::str(target)));
        m
    };
    tree.component(slot, ty).members(m).finish();
}

/// Adds the standard's space, variables and their components to a built package (after the toggles and the avatar
/// setup). `swapped` are the `(mesh, material slot)` a toggle or cycler drives already: they get no material
/// driver (one driver per value). Nothing when no entry is on.
pub fn add(
    built: &mut Built,
    config: &AvatarConfig,
    derived: &DerivedData,
    swapped: &BTreeSet<(String, usize)>,
) {
    let s = &config.resonite.standard;
    let found = Found::of_built(built, config, derived);
    let list: Vec<Entry> = entries(s, &found).into_iter().filter(|e| e.on).collect();
    if list.is_empty() {
        return;
    }
    let parts = built.avatar.clone();
    // the slot each context's variables go on (task 093); a context not listed: the new slot `Variables`
    let mut place: BTreeMap<Context, SlotId> = BTreeMap::new();
    // only for contexts with something written: no empty new slot
    for ctx in Context::ALL
        .into_iter()
        .filter(|c| list.iter().any(|e| e.context == *c))
    {
        let slot = super::custom::placement_slot(built, &ctx.placement(s));
        if let Some(slot) = slot {
            place.insert(ctx, slot);
        }
    }
    // the proposals' slots (task 094): a slot of the avatar or a new one
    let mut proposal_slots: BTreeMap<String, SlotId> = BTreeMap::new();
    for e in &list {
        if let (Key::Booper | Key::MenuToggles, Some(t)) = (&e.key, s.slots.get(&e.id))
            && let Some(id) = super::custom::target_slot(built, t)
        {
            proposal_slots.insert(e.id.clone(), id);
        }
    }
    let at = |e: &Entry, own: SlotId| place.get(&e.context).copied().unwrap_or(own);
    let tree = &mut built.builder.tree;
    let root = tree.root();
    {
        let mut c = tree.component(root, "DynamicVariableSpace");
        c.value("SpaceName", SPACE)
            .value("OnlyDirectBinding", false);
        c.finish();
    }
    let written = |k: &Key| list.iter().find(|e| &e.key == k);
    // the renderers' slot: every mesh under it, so `Visible` switches them all
    let renderers =
        (written(&Key::Renderers).is_some() || written(&Key::Visible).is_some()).then(|| {
            let slot = tree.add_slot(built.model, RENDERERS_SLOT);
            for m in &built.meshes {
                tree.move_slot(m.slot, slot);
            }
            slot
        });
    let material_vars: BTreeMap<Option<String>, String> = list
        .iter()
        .filter_map(|e| match &e.key {
            Key::Material(m) => Some((m.clone(), e.variable())),
            _ => None,
        })
        .collect();
    let moved = moved_keys(config);
    // the user reference `HasUser` compares with null: `User`'s own, else a field of its own
    let mut user_ref: Option<String> = None;
    for e in &list {
        let slot_ref = |tree: &mut Tree, slot: SlotId| {
            let id = tree.fields(slot).id.clone();
            reference_variable(tree, at(e, slot), e, Some(&id));
        };
        match &e.key {
            Key::Root => slot_ref(tree, root),
            Key::Name => {
                let name = tree.fields(root).name.clone();
                field(tree, at(e, root), e, &name);
            }
            Key::Systems => {
                let s = tree
                    .children(root)
                    .into_iter()
                    .find(|c| tree.name(*c) == SYSTEMS_SLOT)
                    .unwrap_or_else(|| tree.add_slot(root, SYSTEMS_SLOT));
                slot_ref(tree, s);
            }
            Key::Base => {
                value_variable(tree, at(e, root), e, Value::str(s.base.trim()));
            }
            Key::BaseVariant => {
                value_variable(tree, at(e, root), e, Value::str(s.base_variant.trim()));
            }
            Key::User => {
                let v = reference_variable(tree, at(e, root), e, None);
                let r = v.member("Reference").expect("Reference").to_owned();
                assigner(tree, root, "CommonAvatar.AvatarUserReferenceAssigner", &r);
                user_ref = Some(r);
            }
            Key::HasUser => {
                let user = match &user_ref {
                    Some(r) => r.clone(),
                    None => {
                        let mut c =
                            tree.component(root, "ReferenceField<[FrooxEngine]FrooxEngine.User>");
                        c.reference("Reference", None);
                        let r = c
                            .finish()
                            .member("Reference")
                            .expect("Reference")
                            .to_owned();
                        assigner(tree, root, "CommonAvatar.AvatarUserReferenceAssigner", &r);
                        r
                    }
                };
                let v = value_variable(tree, at(e, root), e, Value::from(false));
                let mut c = tree.component(
                    root,
                    "ReferenceEqualityDriver<[FrooxEngine]FrooxEngine.User>",
                );
                c.reference("TargetReference", Some(&user))
                    .reference("Reference", None)
                    .reference("Target", v.member("Value"))
                    .value("Invert", true);
                c.finish();
            }
            Key::Voice | Key::EyeData | Key::MouthData => {
                let ty = match e.key {
                    Key::Voice => "CommonAvatar.AvatarVoiceSourceAssigner",
                    Key::EyeData => "CommonAvatar.AvatarEyeDataSourceAssigner",
                    _ => "CommonAvatar.AvatarMouthDataSourceAssigner",
                };
                let v = reference_variable(tree, at(e, root), e, None);
                let r = v.member("Reference").expect("Reference").to_owned();
                assigner(tree, root, ty, &r);
            }
            Key::Material(m) => {
                let (Some(slot), Some(id)) = (built.material_slots.get(m), built.materials.get(m))
                else {
                    continue;
                };
                reference_variable(tree, at(e, *slot), e, Some(id));
            }
            Key::MaterialAway(m) => {
                let away = s.away_materials.get(m).cloned();
                let (Some(slot), Some(id)) = (
                    built.material_slots.get(&Some(m.clone())),
                    away.and_then(|a| built.materials.get(&Some(a))),
                ) else {
                    continue;
                };
                reference_variable(tree, at(e, *slot), e, Some(id));
            }
            Key::Renderers => {
                if let Some(r) = renderers {
                    slot_ref(tree, r);
                }
            }
            Key::Visible => {
                if let Some(r) = renderers {
                    let active = tree.fields(r).active.clone();
                    field(tree, at(e, r), e, &active);
                }
            }
            Key::Renderer(mesh) => {
                let Some(m) = built.meshes.iter().find(|x| &x.name == mesh) else {
                    continue;
                };
                reference_variable(tree, at(e, m.slot), e, Some(&m.renderer.id));
            }
            Key::RendererEnabled(mesh) => {
                let Some(m) = built.meshes.iter().find(|x| &x.name == mesh) else {
                    continue;
                };
                if let Some(enabled) = m.renderer.member("Enabled") {
                    field(tree, at(e, m.slot), e, enabled);
                }
            }
            Key::Blendshape(key) => {
                for m in &built.meshes {
                    if is_moved(config, &moved, &m.name, key) {
                        continue;
                    }
                    let Some(i) = m.blendshapes.iter().position(|k| k == key) else {
                        continue;
                    };
                    if let Some(w) = m.renderer.elements("BlendShapeWeights").get(i) {
                        field(tree, at(e, m.slot), e, w);
                    }
                }
            }
            Key::Bone(bone) | Key::BodyNode { bone, .. } => {
                if let Some(s) = built.bones.get(bone) {
                    slot_ref(tree, *s);
                }
            }
            Key::Proxy(node) => {
                let slot = parts
                    .as_ref()
                    .and_then(|p| p.proxies.iter().find(|(n, _)| n == node))
                    .map(|(_, s)| *s);
                if let Some(s) = slot {
                    slot_ref(tree, s);
                }
            }
            Key::Anchor { point, side } => {
                let slot = parts
                    .as_ref()
                    .and_then(|p| {
                        p.anchors
                            .iter()
                            .find(|(pt, sd, _)| pt == point && sd == side)
                    })
                    .map(|(_, _, s)| *s);
                if let Some(s) = slot {
                    slot_ref(tree, s);
                }
            }
            Key::SimplifiedCollider => {
                if let Some(p) = &parts {
                    field(tree, at(e, root), e, &p.simplified_collider);
                }
            }
            Key::RigColliders => {
                if let Some(id) = parts.as_ref().and_then(|p| p.rig_collider.as_ref()) {
                    field(tree, at(e, root), e, id);
                }
            }
            Key::VisemeAnalyzer => {
                if let Some(p) = &parts {
                    reference_variable(tree, at(e, p.head_proxy), e, Some(&p.analyzer.id));
                }
            }
            Key::Silence => {
                if let Some(p) = &parts {
                    reference_variable(tree, at(e, p.head_proxy), e, p.analyzer.member("Silence"));
                }
            }
            Key::Strength => {
                let Some(p) = &parts else { continue };
                value_variable(tree, at(e, p.head_proxy), e, Value::float(1.0));
                for target in &p.viseme_strengths {
                    let mut c = tree.component(p.head_proxy, "DynamicValueVariableDriver<float>");
                    c.value("VariableName", e.variable())
                        .reference("Target", Some(target))
                        .value("DefaultValue", Value::float(1.0));
                    c.finish();
                }
            }
            Key::Volume => {
                let Some(p) = &parts else { continue };
                // the voice's loudness, from the head proxy's audio output (members from the wiki: to check)
                let mut c = tree.component(p.head_proxy, "VolumeMeter");
                c.value("Smoothing", Value::float(0.0))
                    .value("Power", Value::float(1.0))
                    .value("Method", "Volume")
                    .reference("Source", Some(&p.audio_output))
                    .value("Volume", Value::float(0.0));
                let meter = c.finish();
                reference_variable(tree, at(e, p.head_proxy), e, meter.member("Volume"));
            }
            Key::Menu => {
                if let Some(s) = tree
                    .children(root)
                    .into_iter()
                    .find(|s| tree.name(*s) == super::toggles::MENU_SLOT)
                {
                    slot_ref(tree, s);
                }
            }
            Key::MenuColor => {
                if let Some(id) = &built.menu_color {
                    field(tree, at(e, root), e, id);
                }
            }
            Key::Booper | Key::MenuToggles => {
                if let Some(slot) = proposal_slots.get(&e.id) {
                    slot_ref(tree, *slot);
                }
            }
            Key::Color(_) => {
                if let Some(rgb) = s.colors.get(&e.id).and_then(|v| parse_rgb(v)) {
                    let [r, g, b] = rgb.map(|c| f32::from(c) / 255.0);
                    value_variable(tree, at(e, root), e, super::color([r, g, b, 1.0]));
                }
            }
            Key::IsAway
            | Key::BodyNodeBone
            | Key::BodyNodeHidden
            | Key::VoiceOverride
            | Key::MenuIcon => {}
        }
    }
    // the renderers' material slots follow the material variables
    let driver = format!("DynamicReferenceVariableDriver<{MATERIAL}>");
    for m in &built.meshes {
        let elements = m.renderer.elements("Materials").to_vec();
        for (i, (material, element)) in m.materials.iter().zip(&elements).enumerate() {
            if swapped.contains(&(m.name.clone(), i)) {
                continue;
            }
            let (Some(var), Some(id)) =
                (material_vars.get(material), built.materials.get(material))
            else {
                continue;
            };
            let mut c = tree.component(m.slot, &driver);
            c.value("VariableName", var.as_str())
                .reference("Target", Some(element))
                .reference("DefaultTarget", Some(id));
            c.finish();
        }
    }
}

/// Resonite's colour for a type, the one its ProtoFlux wires show (RGB 0-1; doc/resonite_avatar.md, type
/// colours). Generic arguments and namespaces are dropped: `IAssetProvider<Material>` is `IAssetProvider`.
pub fn type_color(type_name: &str) -> [f32; 3] {
    let base = type_name.split('<').next().unwrap_or(type_name).trim();
    let base = base.rsplit('.').next().unwrap_or(base);
    let lower = base.to_ascii_lowercase();
    let lerp = |c: [f32; 3], rank: f32, max: f32| {
        let t = 0.75 + 0.25 * rank / max;
        c.map(|x| x * t)
    };
    let number = |n: &str| -> Option<[f32; 3]> {
        let signed = ["sbyte", "short", "int", "long"];
        let unsigned = ["byte", "ushort", "uint", "ulong"];
        if let Some(r) = signed.iter().position(|x| *x == n) {
            return Some(lerp([0.0, 1.0, 0.0], r as f32, 3.0));
        }
        if let Some(r) = unsigned.iter().position(|x| *x == n) {
            return Some(lerp([0.0, 1.0, 0.5], r as f32, 3.0));
        }
        match n {
            "float" => Some(lerp([0.0, 1.0, 1.0], 0.0, 1.0)),
            "double" => Some(lerp([0.0, 1.0, 1.0], 1.0, 1.0)),
            _ => None,
        }
    };
    match lower.as_str() {
        "bool" => return [0.3; 3],
        "string" => return [0.639, 0.082, 0.082],
        "char" => return [0.639, 0.435, 0.082],
        "color" => return [1.0, 1.0, 0.0],
        "colorx" => return [1.0, 0.5, 0.0],
        "slot" => return [0.75, 1.0, 0.5],
        "user" => return [1.0, 0.5, 1.0],
        "decimal" => return [0.0, 0.0, 1.0],
        "floatq" => return lerp([0.0, 0.5, 1.0], 0.0, 1.0),
        "doubleq" => return lerp([0.0, 0.5, 1.0], 1.0, 1.0),
        _ => {}
    }
    if let Some(c) = number(&lower) {
        return c;
    }
    // vectors and matrices take their element's colour: float3, int2, double4x4, bool2 ...
    let element = lower.trim_end_matches(|c: char| c.is_ascii_digit() || c == 'x');
    if element != lower {
        if element == "bool" {
            return [0.3; 3];
        }
        if let Some(c) = number(element) {
            return c;
        }
    }
    let crc = crc32(base.as_bytes());
    let [b0, _, b2, b3] = crc.to_le_bytes();
    let h = f32::from(b0) / 255.0;
    let sat = 0.25 + (0.75 - 0.25) * f32::from(b2) / 255.0;
    let v = 0.25 + (1.0 - 0.25) * f32::from(b3) / 255.0;
    hsv(h, sat, v)
}

/// CRC-32 (ISO-HDLC, the zip one).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for b in bytes {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// HSV (all 0-1) to RGB.
fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h6 = (h.fract() * 6.0).rem_euclid(6.0);
    let i = h6.floor();
    let f = h6 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as u32 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Found {
        Found {
            materials: vec![None, Some("Skin".into()), Some("Skin!".into())],
            meshes: vec!["Body".into()],
            bones: vec!["Hips".into(), "Hand&L".into()],
            body_nodes: vec![("Hips".into(), "Hips".into())],
            menu: false,
            menu_color: false,
            avatar_setup: true,
            shape_keys: BTreeMap::from([("Smile".into(), true), ("Blink".into(), false)]),
        }
    }

    fn written(e: &[Entry]) -> Vec<&str> {
        e.iter().filter(|e| e.on).map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn names_follow_the_standard_and_stay_unique() {
        let e = entries(&AvatarStandard::default(), &found());
        let names = written(&e);
        assert_eq!(
            names,
            [
                "Bone.Hips",
                "Bone.Hand_L",
                "BodyNode.Hips",
                "Proxy.Head",
                "Proxy.Hips",
                "Proxy.Chest",
                "Proxy.LeftHand",
                "Proxy.RightHand",
                "Proxy.LeftLowerArm",
                "Proxy.RightLowerArm",
                "Proxy.LeftFoot",
                "Proxy.RightFoot",
                "Proxy.LeftLowerLeg",
                "Proxy.RightLowerLeg",
                "Anchor.Tool.Left",
                "Anchor.GrabArea.Left",
                "Anchor.Toolshelf.Left",
                "Anchor.Tool.Right",
                "Anchor.GrabArea.Right",
                "Anchor.Toolshelf.Right",
                "SimplifiedColliderEnabled",
                "RigCollidersEnabled",
                "Root",
                "Name",
                "Systems",
                "Material.Default",
                "Material.Skin",
                "Material.Skin_",
                "Renderer.Body",
                "VisemeAnalyzer",
                "VisemeAnalyzer.Silence",
                "VisemeAnalyzer.Strength",
                "Volume",
            ]
        );
        let get = |n: &str| e.iter().find(|e| e.id == n).unwrap();
        assert_eq!(get("Material.Skin").variable(), "Avatar/Material.Skin");
        // switched ones start off, value ones need a value, the rest say why not
        assert_eq!(get("User").status, Status::Off);
        assert_eq!(get("Visible").status, Status::Off);
        assert_eq!(get("Renderer.Body.Enabled").status, Status::Off);
        assert_eq!(get("Base").status, Status::NeedsValue);
        assert_eq!(get("Material.Skin.Away").status, Status::NeedsValue);
        assert_eq!(
            get("IsAway").status,
            Status::NotWritten(Reason::NoAwayState)
        );
    }

    #[test]
    fn clashing_names_get_a_number() {
        let f = Found {
            materials: vec![Some("A/B".into()), Some("A?B".into())],
            ..Found::default()
        };
        let e = entries(&AvatarStandard::default(), &f);
        let m: Vec<&str> = e
            .iter()
            .filter(|e| matches!(e.key, Key::Material(_)))
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(m, ["Material.A_B", "Material.A_B_2"]);
    }

    #[test]
    fn switches_apply_and_names_stay_the_standards() {
        let mut s = AvatarStandard {
            bones: false,
            ..AvatarStandard::default()
        };
        s.off.insert("Root".into());
        s.on.insert("User".into());
        s.on.insert("Visible".into());
        s.names
            .insert("Material.Skin".into(), "Material.Fur/1".into());
        let e = entries(&s, &found());
        let get = |n: &str| e.iter().find(|e| e.id == n).unwrap();
        assert!(!get("Root").on);
        assert!(get("Name").on);
        assert!(!get("Bone.Hips").on);
        assert!(get("BodyNode.Hips").on);
        assert!(get("User").on);
        assert!(get("Visible").on);
        assert!(!get("Renderers").on);
        // an old project's rename is ignored: the standard's names are fixed (task 093)
        assert_eq!(get("Material.Skin").name, "Material.Skin");
        s.enabled = false;
        assert!(entries(&s, &found()).iter().all(|e| !e.on));
    }

    #[test]
    fn values_are_written_once_set() {
        let mut s = AvatarStandard {
            base: "Base A".into(),
            ..AvatarStandard::default()
        };
        s.away_materials.insert("Skin".into(), "Skin!".into());
        s.away_materials.insert("Skin!".into(), "Gone".into());
        s.blendshape_keys
            .extend(["Smile", "Blink", "Nope"].map(String::from));
        let e = entries(&s, &found());
        let get = |n: &str| e.iter().find(|e| e.id == n).unwrap();
        assert!(get("Base").on);
        assert_eq!(get("Base.Variant").status, Status::NeedsValue);
        assert!(get("Material.Skin.Away").on);
        assert_eq!(
            get("Material.Skin_.Away").status,
            Status::NotWritten(Reason::MaterialMissing)
        );
        assert!(get("Blendshape.Smile").on);
        assert_eq!(
            get("Blendshape.Blink").status,
            Status::NotWritten(Reason::KeyMoved)
        );
        assert_eq!(
            get("Blendshape.Nope").status,
            Status::NotWritten(Reason::KeyMissing)
        );
    }

    #[test]
    fn the_avatar_setup_parts_need_the_avatar_setup() {
        let f = Found {
            avatar_setup: false,
            ..found()
        };
        let mut s = AvatarStandard::default();
        s.on.insert("User".into());
        let e = entries(&s, &f);
        for e in &e {
            if e.context.needs_setup() && e.switch != Switch::Never {
                assert_eq!(
                    e.status,
                    Status::NotWritten(Reason::NoAvatarSetup),
                    "{}",
                    e.id
                );
            }
        }
        assert!(e.iter().any(|e| e.id == "Root" && e.on));
    }

    #[test]
    fn the_menu_has_a_colour_and_an_icon_under_its_name() {
        let f = Found {
            menu: true,
            menu_color: true,
            ..found()
        };
        let e = entries(&AvatarStandard::default(), &f);
        let menu: Vec<(&str, &str, Status)> = e
            .iter()
            .filter(|e| e.context == Context::Menu)
            .map(|e| (e.name.as_str(), e.id.as_str(), e.status))
            .collect();
        assert_eq!(
            menu,
            [
                ("Menu", "Menu", Status::Written),
                ("Menu", "Menu#colorX", Status::Written),
                ("Menu", "Menu#Sprite", Status::NotWritten(Reason::MenuIcons)),
            ]
        );
    }

    #[test]
    fn proposals_with_a_slot_or_a_colour_are_written_once_set() {
        use crate::config::{SlotRef, SlotTarget};
        let mut s = AvatarStandard::default();
        let e = entries(&s, &found());
        let get = |e: &[Entry], n: &str| e.iter().find(|e| e.id == n).unwrap().status;
        // unset: they need a value, nothing is written
        for n in [
            "Booper",
            "MenuToggles",
            "Color.Primary",
            "Color.Secondary",
            "Color.Tertiary",
        ] {
            assert_eq!(get(&e, n), Status::NeedsValue, "{n}");
        }
        s.slots.insert(
            "Booper".into(),
            SlotTarget::NewSlot {
                slot: SlotRef::Bone {
                    bone: "Hips".into(),
                },
                suffix: String::new(),
                color: None,
                position: [0.0, 0.1, 0.0],
                rotation: [0.0; 3],
            },
        );
        // a new slot needs a name (task 127): an empty path is reported, nothing written
        assert_eq!(
            get(&entries(&s, &found()), "Booper"),
            Status::NotWritten(Reason::NoSlotName)
        );
        if let Some(SlotTarget::NewSlot { suffix, .. }) = s.slots.get_mut("Booper") {
            *suffix = "Booper".into();
        }
        s.slots.insert(
            "MenuToggles".into(),
            SlotTarget::Slot {
                slot: SlotRef::Bone {
                    bone: "Gone".into(),
                },
            },
        );
        s.colors.insert("Color.Primary".into(), "#ff8800".into());
        s.colors.insert("Color.Secondary".into(), "orange".into());
        s.colors.insert("Color.Tertiary".into(), " ".into());
        let e = entries(&s, &found());
        assert_eq!(get(&e, "Booper"), Status::Written);
        assert_eq!(
            get(&e, "MenuToggles"),
            Status::NotWritten(Reason::SlotMissing)
        );
        assert_eq!(get(&e, "Color.Primary"), Status::Written);
        assert_eq!(
            get(&e, "Color.Secondary"),
            Status::NotWritten(Reason::BadColor)
        );
        assert_eq!(get(&e, "Color.Tertiary"), Status::NeedsValue);
        // their context's switch
        s.proposals = false;
        assert_eq!(get(&entries(&s, &found()), "Booper"), Status::Off);
        // every proposal either has an entry or a reason it is never written
        for p in PROPOSALS {
            assert_eq!(
                e.iter()
                    .any(|x| x.id == p.name && x.context == Context::Proposals),
                p.never.is_none(),
                "{}",
                p.name
            );
        }
    }

    #[test]
    fn type_colours_follow_resonite() {
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.002);
        assert!(close(type_color("float"), [0.0, 0.75, 0.75]));
        assert!(close(type_color("int"), [0.0, 0.917, 0.0]));
        assert!(close(type_color("float3"), [0.0, 0.75, 0.75]));
        assert!(close(type_color("float4x4"), [0.0, 0.75, 0.75]));
        assert!(close(type_color("ulong"), [0.0, 1.0, 0.5]));
        assert!(close(type_color("bool"), [0.3; 3]));
        assert!(close(type_color("string"), [0.639, 0.082, 0.082]));
        assert!(close(type_color("Slot"), [0.75, 1.0, 0.5]));
        assert!(close(type_color("colorX"), [1.0, 0.5, 0.0]));
        // others by the CRC-32 of the base name, generics dropped
        assert_eq!(
            type_color("IAssetProvider<Material>"),
            type_color("IAssetProvider<Sprite>")
        );
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let c = type_color("SkinnedMeshRenderer");
        assert!(c.iter().all(|x| (0.0..=1.0).contains(x)));
    }
}
