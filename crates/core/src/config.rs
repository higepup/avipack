//! The user's generation config (`avatar.json` in the project's data folder, see doc/storage.md).
//!
//! Everything here is what the user decided, or what the default rules guessed and the user can still change
//! (doc/config.md). What was read from the inputs lives in [`crate::derived`]. Meshes, materials, shape keys
//! and bones are referenced by their names as derived from the model.
//!
//! Every field has a default so a hand-edited file may leave fields out. The JSON schema is generated from
//! these types into `schema/avatar.schema.json`.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::versioned::{self, FormatError};

mod excluded;
pub mod key_toggles;
mod names;
pub use names::NameKind;

/// Current `formatVersion` of `avatar.json`.
pub const FORMAT_VERSION: u32 = 1;

/// The whole `avatar.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct AvatarConfig {
    /// File format version, for migrations.
    pub format_version: u32,
    /// Avatar name: Unity folder `Assets/<app>/<name>`, package file names.
    pub name: String,
    /// The platforms the project is built for (at least one).
    pub targets: Targets,
    /// Meshes picked automatically for export that the user turned off.
    pub excluded_meshes: Vec<String>,
    /// What each shape key is used for. Keys not listed are unassigned.
    pub shape_keys: Vec<ShapeKeyConfig>,
    /// Every toggle and cycler: mesh on/off, shape keys, material swaps. A toggle on a single shape key is one of
    /// these too (the key's purpose is then [`ShapeKeyPurpose::Toggle`]).
    pub toggles: Vec<Toggle>,
    /// Decimation of exported meshes: mesh name -> settings. Meshes not listed are not decimated.
    pub decimation: BTreeMap<String, Decimation>,
    /// Extra copies of meshes, usually decimated, for variants to switch to.
    pub clones: Vec<MeshClone>,
    /// Variants of the base avatar. The base itself is not listed and has every override at its default.
    pub variants: Vec<Variant>,
    /// PhysBone chains (VRChat) / dynamic bone chains (Resonite).
    pub physbones: PhysBoneConfig,
    /// Texture assignment overrides and output settings.
    pub textures: TextureConfig,
    /// Resonite-only settings.
    pub resonite: ResoniteConfig,
    /// The order of the toggles' menu, and the one the editors list variants, chains and colliders in ([`ListOrder`]).
    #[serde(skip_serializing_if = "ListOrder::is_empty")]
    pub list_order: ListOrder,
    /// The toggles' menu: the top menu's name, icon and colour, and the submenus made in the editor (task 056).
    #[serde(skip_serializing_if = "MenuConfig::is_empty")]
    pub menu: MenuConfig,
}

impl Default for AvatarConfig {
    fn default() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            name: String::new(),
            targets: Targets::BOTH,
            excluded_meshes: Vec::new(),
            shape_keys: Vec::new(),
            toggles: Vec::new(),
            decimation: BTreeMap::new(),
            clones: Vec::new(),
            variants: Vec::new(),
            physbones: PhysBoneConfig::default(),
            textures: TextureConfig::default(),
            resonite: ResoniteConfig::default(),
            list_order: ListOrder::default(),
            menu: MenuConfig::default(),
        }
    }
}

impl AvatarConfig {
    /// Read `avatar.json`, refusing files from a newer app. Toggles an older file set right on a shape key go in
    /// the top menu when they had no menu of their own; [`Self::from_json_with_sections`] puts them in the key's
    /// Blender section as before.
    pub fn from_json(json: &str) -> Result<Self, FormatError> {
        Self::from_json_with_sections(json, &|_, _| None)
    }

    /// Read `avatar.json` like [`Self::from_json`]; `section` gives a shape key's Blender section (mesh, key), for
    /// the toggles an older file set right on a key ([`key_toggles`]).
    pub fn from_json_with_sections(
        json: &str,
        section: &dyn Fn(&str, &str) -> Option<String>,
    ) -> Result<Self, FormatError> {
        let mut value: serde_json::Value = serde_json::from_str(json)?;
        key_toggles::migrate(&mut value, section);
        // "I set up the toggles myself", removed by task 137: read over, the toggles are built
        if let Some(fields) = value.as_object_mut() {
            fields.remove("ownToggles");
        }
        // "Eyes look around", removed by task 141: read over, the eyes are always set up
        if let Some(fields) = value.get_mut("resonite").and_then(|r| r.as_object_mut()) {
            fields.remove("eyeLook");
        }
        let mut config: Self = versioned::from_value(value, FORMAT_VERSION)?;
        // height maps are not used for now (doc/generation/textures.md, height maps)
        for a in config.textures.assignments.values_mut() {
            a.maps.remove(&crate::derived::TextureRole::Height);
        }
        Ok(config)
    }

    /// Write `avatar.json` (pretty-printed).
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("config always serializes")
    }

    /// Whether a mesh or copy stays whole on the wearer's head in first person (Resonite): its own setting, else its
    /// source mesh's for a copy. Otherwise its head parts are hidden.
    pub fn shown_in_first_person(&self, mesh: &str) -> bool {
        match self.resonite.first_person.get(mesh) {
            Some(f) => *f == FirstPerson::Show,
            None => self.follows_in_first_person(mesh),
        }
    }

    /// What [`Self::shown_in_first_person`] is without a setting of the mesh's own.
    fn follows_in_first_person(&self, mesh: &str) -> bool {
        self.clones.iter().any(|c| {
            c.name == mesh && self.resonite.first_person.get(&c.source) == Some(&FirstPerson::Show)
        })
    }

    /// Sets [`Self::shown_in_first_person`]. Only a value the mesh would not have anyway is stored; a copy whose own
    /// value is now its source's follows it again.
    pub fn show_in_first_person(&mut self, mesh: &str, show: bool) {
        let value = if show {
            FirstPerson::Show
        } else {
            FirstPerson::Hide
        };
        self.resonite.first_person.insert(mesh.to_owned(), value);
        let copies = self.clones.iter().filter(|c| c.source == mesh);
        let names: Vec<String> = std::iter::once(mesh.to_owned())
            .chain(copies.map(|c| c.name.clone()))
            .collect();
        for n in names {
            if self.shown_in_first_person(&n) == self.follows_in_first_person(&n) {
                self.resonite.first_person.remove(&n);
            }
        }
    }
}

// ---------------------------------------------------------------- menu

/// The toggles' menu (doc/config/toggles.md, menu). Toggles and sliders say where they go with their `menu` path (`a/b`
/// nests); this holds what a path alone can't: the top menu's look and submenus with a look of their own or no
/// toggles yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct MenuConfig {
    /// The top menu every toggle is under.
    pub top: MenuLook,
    /// Submenus by path, in the order the editor lists them. A submenu used by a toggle needs no entry; one
    /// listed without toggles under it is kept in the editor but builds nothing.
    pub submenus: Vec<Submenu>,
}

impl MenuConfig {
    pub fn is_empty(&self) -> bool {
        self.top.is_empty() && self.submenus.is_empty()
    }
}

/// How a menu button looks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct MenuLook {
    /// The button's name; empty = the default (the top menu: the avatar's name; a submenu: its path's last part).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// An image file for the button's icon (the user's file, read only); empty = none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The button's colour as `#rrggbb`; empty = the platform's default.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub color: String,
}

impl MenuLook {
    pub fn is_empty(&self) -> bool {
        self.label.is_empty() && self.icon.is_empty() && self.color.is_empty()
    }

    /// The colour as RGB, if set and valid (`#rrggbb` or `rrggbb`).
    pub fn rgb(&self) -> Option<[u8; 3]> {
        parse_rgb(&self.color)
    }
}

/// A submenu made or styled in the editor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Submenu {
    /// Its path from the top menu, parts separated by `/` (the same path a toggle's `menu` names).
    pub path: String,
    /// An image file for the button's icon (the label is the path's last part: renaming changes the path).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The button's colour as `#rrggbb`; empty = the platform's default.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub color: String,
}

impl Submenu {
    /// The colour as RGB, if set and valid.
    pub fn rgb(&self) -> Option<[u8; 3]> {
        parse_rgb(&self.color)
    }
}

/// `#rrggbb` (or `rrggbb`) as RGB.
pub fn parse_rgb(color: &str) -> Option<[u8; 3]> {
    let hex = color.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

// ---------------------------------------------------------------- list order

/// The order the config editors list things in, as positions in the config's own lists (`toggles`, `variants`,
/// `physbones.chains`, `physbones.colliders`). The toggles' is also the order of the menu in both packages
/// ([`crate::menu::order`]); the others are display only, generation reads those lists in their stored order
/// (doc/config/basics.md, list order). An empty list is the stored order; positions out of range or repeated
/// are skipped and entries not named follow in stored order, so a hand-edited list never fails to load.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ListOrder {
    /// Order of [`AvatarConfig::toggles`]; not used while `menu` is there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub toggles: Vec<usize>,
    /// Everything in the toggles' menu in one order, which gives each level its own. Only there when a level's order
    /// is not toggles, sliders, submenus ([`crate::menu::order`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub menu: Vec<MenuPlace>,
    /// Order of [`AvatarConfig::variants`] (the base avatar always comes first).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<usize>,
    /// Order of [`PhysBoneConfig::chains`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chains: Vec<usize>,
    /// Order of [`PhysBoneConfig::colliders`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colliders: Vec<usize>,
}

/// Something in the toggles' menu, as [`ListOrder::menu`] names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum MenuPlace {
    /// A toggle, cycler or takeover: its position in [`AvatarConfig::toggles`].
    Toggle(usize),
    /// A submenu: its path (`a/b`).
    Submenu(String),
    /// A shape key's slider.
    Slider { mesh: String, key: String },
}

impl ListOrder {
    /// Whether every list is in stored order.
    pub fn is_empty(&self) -> bool {
        self.toggles.is_empty()
            && self.menu.is_empty()
            && self.variants.is_empty()
            && self.chains.is_empty()
            && self.colliders.is_empty()
    }

    /// The positions of a list of `len` entries in display order: the stored ones that are valid (in range, each
    /// once), then the others in stored order.
    pub fn resolve(order: &[usize], len: usize) -> Vec<usize> {
        let mut seen = vec![false; len];
        let mut out = Vec::with_capacity(len);
        for &i in order {
            if i < len && !seen[i] {
                seen[i] = true;
                out.push(i);
            }
        }
        out.extend((0..len).filter(|i| !seen[*i]));
        out
    }

    /// Moves the entry at list position `index` one place up (`down` false) or down in display order. Returns
    /// whether it moved (not at the edge). The order is stored empty again when it is back to the stored order.
    pub fn shift(order: &mut Vec<usize>, len: usize, index: usize, down: bool) -> bool {
        let mut shown = Self::resolve(order, len);
        let Some(at) = shown.iter().position(|i| *i == index) else {
            return false;
        };
        let to = if down { at + 1 } else { at.wrapping_sub(1) };
        if to >= len {
            return false;
        }
        shown.swap(at, to);
        if shown.iter().enumerate().all(|(n, i)| n == *i) {
            shown.clear();
        }
        *order = shown;
        true
    }

    /// Shows the entry at list position `index` right after the one at `after` in display order (`None`: last).
    /// Used for a new entry (a copy) pushed onto its list. The order is stored empty when it is the stored order.
    pub fn place_after(order: &mut Vec<usize>, len: usize, index: usize, after: Option<usize>) {
        let mut shown = Self::resolve(order, len);
        shown.retain(|i| *i != index);
        let at = after
            .and_then(|a| shown.iter().position(|i| *i == a))
            .map_or(shown.len(), |p| p + 1);
        shown.insert(at.min(shown.len()), index);
        if shown.iter().enumerate().all(|(n, i)| n == *i) {
            shown.clear();
        }
        *order = shown;
    }

    /// The entry at list position `index` was removed from its list: forget it and close the gap.
    pub fn removed(order: &mut Vec<usize>, index: usize) {
        order.retain(|i| *i != index);
        for i in order.iter_mut() {
            if *i > index {
                *i -= 1;
            }
        }
        if order.iter().enumerate().all(|(n, i)| n == *i) {
            order.clear();
        }
    }
}

// ---------------------------------------------------------------- targets

/// A platform the avatar is built for.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    /// Unity (VRChat): the `.unitypackage`.
    Unity,
    /// Resonite: one `.resonitepackage` per variant.
    Resonite,
}

impl Platform {
    /// Both platforms, Unity first.
    pub const ALL: [Platform; 2] = [Platform::Unity, Platform::Resonite];
}

/// The platforms the project is built for (doc/config/targets_variants.md, targets): Unity, Resonite or both (the default), never
/// neither; a file with both off is refused when read. A target that is off generates nothing and skips what only
/// it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", try_from = "TargetsFile")]
#[schemars(extend("not" = {
    "required": ["unity", "resonite"],
    "properties": {"unity": {"const": false}, "resonite": {"const": false}}
}))]
pub struct Targets {
    unity: bool,
    resonite: bool,
}

/// `targets` as written in the file (at least one on), checked into [`Targets`].
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct TargetsFile {
    /// Build for Unity (VRChat).
    unity: bool,
    /// Build for Resonite.
    resonite: bool,
}

impl Default for TargetsFile {
    fn default() -> Self {
        Self {
            unity: true,
            resonite: true,
        }
    }
}

/// Why a `targets` value with both platforms off is refused.
pub const NO_TARGET: &str = "targets: at least one of unity and resonite must be on";

impl TryFrom<TargetsFile> for Targets {
    type Error = &'static str;

    fn try_from(f: TargetsFile) -> Result<Self, Self::Error> {
        Targets::new(f.unity, f.resonite).ok_or(NO_TARGET)
    }
}

impl Default for Targets {
    fn default() -> Self {
        Self::BOTH
    }
}

impl Targets {
    /// Unity and Resonite.
    pub const BOTH: Self = Self {
        unity: true,
        resonite: true,
    };

    /// `None` when both are off.
    pub fn new(unity: bool, resonite: bool) -> Option<Self> {
        (unity || resonite).then_some(Self { unity, resonite })
    }

    /// Only `platform`.
    pub fn only(platform: Platform) -> Self {
        Self {
            unity: platform == Platform::Unity,
            resonite: platform == Platform::Resonite,
        }
    }

    /// Whether the project is built for `platform`.
    pub fn has(self, platform: Platform) -> bool {
        match platform {
            Platform::Unity => self.unity,
            Platform::Resonite => self.resonite,
        }
    }

    /// The platforms that are on, Unity first.
    pub fn platforms(self) -> impl Iterator<Item = Platform> {
        Platform::ALL.into_iter().filter(move |p| self.has(*p))
    }

    /// Turns `platform` on or off. Turning off the last one that is on is refused: returns false and nothing
    /// changes.
    pub fn set(&mut self, platform: Platform, on: bool) -> bool {
        let (unity, resonite) = match platform {
            Platform::Unity => (on, self.resonite),
            Platform::Resonite => (self.unity, on),
        };
        match Self::new(unity, resonite) {
            Some(t) => {
                *self = t;
                true
            }
            None => false,
        }
    }
}

// ---------------------------------------------------------------- shape keys

/// The purpose of one shape key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShapeKeyConfig {
    /// Mesh the key is on.
    pub mesh: String,
    /// Shape key name.
    pub key: String,
    /// What the key is used for.
    pub purpose: ShapeKeyPurpose,
    /// The weight the key has when the avatar loads (0 to 1), set on the mesh in both outputs (Resonite's
    /// SkinnedMeshRenderer, Unity's prefab). A toggle or slider that drives the key overrides it. Left out of
    /// the file when 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub default_value: f32,
    /// Bake the key into the mesh at `defaultValue` and leave it out of both outputs. Ignored while the key is
    /// used (a purpose other than unassigned / ignored, or moved by a toggle or cycler: [`AvatarConfig::bakes_key`]).
    /// Left out of the file when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bake: bool,
}

/// For `skip_serializing_if`: a value that is 0.
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// A shape key baked into its mesh: the key's value is added to the mesh and the key left out (task 086).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BakedKey {
    pub mesh: String,
    pub key: String,
    pub value: f32,
}

impl AvatarConfig {
    /// Whether the key is used: a purpose other than unassigned / ignored, or moved by a toggle or cycler. A used
    /// key can't be baked.
    pub fn key_used(&self, mesh: &str, key: &str) -> bool {
        let purpose = self
            .shape_keys
            .iter()
            .find(|s| s.mesh == mesh && s.key == key)
            .map(|s| &s.purpose);
        !matches!(
            purpose,
            None | Some(ShapeKeyPurpose::Unassigned | ShapeKeyPurpose::Ignored)
        ) || self.toggles.iter().any(|t| t.moves_key(mesh, key))
    }

    /// Whether the key `key` of `mesh` is baked: its Bake is on and it is not used.
    pub fn bakes_key(&self, mesh: &str, key: &str) -> bool {
        self.shape_keys
            .iter()
            .any(|s| s.mesh == mesh && s.key == key && s.bake)
            && !self.key_used(mesh, key)
    }

    /// The keys baked into their meshes, in config order, each at its default value.
    pub fn baked_keys(&self) -> Vec<BakedKey> {
        self.shape_keys
            .iter()
            .filter(|s| s.bake && !self.key_used(&s.mesh, &s.key))
            .map(|s| BakedKey {
                mesh: s.mesh.clone(),
                key: s.key.clone(),
                value: s.default_value.clamp(0.0, 1.0),
            })
            .collect()
    }
}

/// What a shape key is used for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ShapeKeyPurpose {
    /// Listed in the UI, not used.
    Unassigned,
    /// Deliberately not used (the UI stops listing it as unassigned).
    Ignored,
    /// One of the VRChat visemes (Avatar Descriptor lip sync).
    Viseme {
        /// Which viseme.
        viseme: Viseme,
    },
    /// An eyelid shape of the Avatar Descriptor.
    Eyelid {
        /// Which eyelid shape.
        eyelid: Eyelid,
    },
    /// Moved by a toggle: an ordinary toggle in `toggles` with a shape key action on this key (picking "Toggle"
    /// makes one, [`AvatarConfig::make_key_toggle`]). The toggle has the settings; this only says what the key is
    /// for.
    Toggle,
    /// A slider (VRChat radial, Resonite cycling value) that moves only this key.
    Slider(Slider),
    /// Driven by Resonite's face tracking (`AvatarExpressionDriver`); Resonite only, Unity leaves the key alone.
    Expression {
        /// Which Resonite face expression drives the key.
        expression: FaceExpression,
    },
}

/// Declares [`FaceExpression`] with its variants in Resonite's order.
macro_rules! face_expressions {
    ($($name:ident),* $(,)?) => {
        /// A Resonite face tracking expression (`AvatarExpression`, the `Expression` of an
        /// `AvatarExpressionDriver` entry), written as Resonite names it (doc/resonite_avatar.md, face tracking).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
        #[allow(missing_docs)]
        pub enum FaceExpression {
            $($name,)*
        }

        impl FaceExpression {
            /// Every expression, in Resonite's order.
            pub const ALL: &'static [FaceExpression] = &[$(FaceExpression::$name,)*];

            /// The name Resonite gives it (the enum value in the package).
            pub fn name(self) -> &'static str {
                match self {
                    $(FaceExpression::$name => stringify!($name),)*
                }
            }
        }
    };
}

face_expressions!(
    Smile,
    SmileLeft,
    SmileRight,
    SmirkLeft,
    SmirkRight,
    Frown,
    FrownLeft,
    FrownRight,
    MouthDimple,
    MouthDimpleLeft,
    MouthDimpleRight,
    TongueOut,
    TongueRaise,
    TongueExtend,
    TongueLeft,
    TongueRight,
    TongueDown,
    TongueUp,
    TongueRoll,
    TongueHorizontal,
    TongueVertical,
    TongueUpLeft,
    TongueUpRight,
    TongueDownLeft,
    TongueDownRight,
    SmileClosed,
    SmileClosedLeft,
    SmileClosedRight,
    Grin,
    GrinLeft,
    GrinRight,
    Angry,
    CheekPuffLeft,
    CheekPuffRight,
    CheekPuff,
    CheekSuckLeft,
    CheekSuckRight,
    CheekSuck,
    CheekRaiseLeft,
    CheekRaiseRight,
    CheekRaise,
    LipRaiseUpperLeft,
    LipRaiseUpperRight,
    LipRaiseLowerLeft,
    LipRaiseLowerRight,
    LipRaiseUpper,
    LipRaiseLower,
    LipMoveLeftUpper,
    LipMoveRightUpper,
    LipMoveLeftLower,
    LipMoveRightLower,
    LipMoveHorizontalUpper,
    LipMoveHorizontalLower,
    LipTopLeftOverturn,
    LipTopRightOverturn,
    LipTopOverturn,
    LipBottomLeftOverturn,
    LipBottomRightOverturn,
    LipBottomOverturn,
    LipOverlayUpper,
    LipOverlayUpperLeft,
    LipOverlayUpperRight,
    LipUnderlayUpper,
    LipUnderlayUpperLeft,
    LipUnderlayUpperRight,
    LipOverlayLower,
    LipOverlayLowerLeft,
    LipOverlayLowerRight,
    LipUnderlayLower,
    LipUnderlayLowerLeft,
    LipUnderlayLowerRight,
    LipStretch,
    LipStretchLeft,
    LipStretchRight,
    LipTighten,
    LipTightenLeft,
    LipTightenRight,
    LipsPress,
    LipsPressLeft,
    LipsPressRight,
    JawLeft,
    JawRight,
    JawHorizontal,
    JawForward,
    JawDown,
    JawOpen,
    Pout,
    PoutLeft,
    PoutRight,
    NoseWrinkle,
    NoseWrinkleLeft,
    NoseWrinkleRight,
    ChinRaise,
    ChinRaiseBottom,
    ChinRaiseTop,
);

/// The 15 VRChat visemes, in the Avatar Descriptor's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[allow(missing_docs)]
pub enum Viseme {
    #[serde(rename = "sil")]
    Sil,
    #[serde(rename = "PP")]
    Pp,
    #[serde(rename = "FF")]
    Ff,
    #[serde(rename = "TH")]
    Th,
    #[serde(rename = "DD")]
    Dd,
    #[serde(rename = "kk")]
    Kk,
    #[serde(rename = "CH")]
    Ch,
    #[serde(rename = "SS")]
    Ss,
    #[serde(rename = "nn")]
    Nn,
    #[serde(rename = "RR")]
    Rr,
    #[serde(rename = "aa")]
    Aa,
    #[serde(rename = "E")]
    E,
    #[serde(rename = "I")]
    I,
    #[serde(rename = "O")]
    O,
    #[serde(rename = "U")]
    U,
}

impl Viseme {
    /// All visemes in the Avatar Descriptor's order.
    pub const ALL: [Self; 15] = [
        Self::Sil,
        Self::Pp,
        Self::Ff,
        Self::Th,
        Self::Dd,
        Self::Kk,
        Self::Ch,
        Self::Ss,
        Self::Nn,
        Self::Rr,
        Self::Aa,
        Self::E,
        Self::I,
        Self::O,
        Self::U,
    ];
}

/// Eyelid shapes of the Avatar Descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Eyelid {
    /// Both eyes closed (one key for both).
    Blink,
    /// Left eye closed.
    BlinkLeft,
    /// Right eye closed.
    BlinkRight,
    /// Left lower lid up (looking down).
    LowerLidLeft,
    /// Right lower lid up (looking down).
    LowerLidRight,
}

/// A slider over a 0-1 value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Slider {
    /// Menu label; empty = the key name.
    pub label: String,
    /// Menu group (submenu); empty = the key's Blender section, if any.
    pub menu: String,
    /// Value the avatar starts with (0-1).
    pub default_value: f32,
    /// Resonite only: step of the cycling value per press (doc/mapping.md, sliders).
    pub resonite_step: f32,
    /// Keep the value across worlds and avatar changes (VRChat saved parameter).
    pub saved: bool,
    /// Built for Unity; left out there, the key stays at its start value (doc/config/targets_variants.md, excluding toggles).
    pub unity: bool,
    /// Built for Resonite; left out there, the key stays at its start value.
    pub resonite: bool,
}

impl Default for Slider {
    fn default() -> Self {
        Self {
            label: String::new(),
            menu: String::new(),
            default_value: 0.0,
            resonite_step: 0.1,
            saved: true,
            unity: true,
            resonite: true,
        }
    }
}

// ---------------------------------------------------------------- toggles

/// A toggle with any number of targets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Toggle {
    /// Menu label, also the toggle's id (unique among toggles).
    pub label: String,
    /// Menu group (submenu); empty = top level.
    #[serde(default)]
    pub menu: String,
    /// Toggle state the avatar starts in.
    #[serde(default)]
    pub default_on: bool,
    /// The exclusive groups it is in: turning it on turns off every toggle that shares one with it. A name holds no
    /// comma. Left out of the file when empty; files from before task 148 have one name as `exclusiveGroup`.
    #[serde(
        default,
        alias = "exclusiveGroup",
        deserialize_with = "group_names",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub exclusive_groups: Vec<String>,
    /// Keep the state across worlds and avatar changes (VRChat saved parameter).
    #[serde(default = "yes")]
    pub saved: bool,
    /// Built for Unity; left out there, its start state is kept (doc/config/targets_variants.md, excluding toggles).
    #[serde(default = "yes")]
    pub unity: bool,
    /// Built for Resonite; left out there, its start state is kept.
    #[serde(default = "yes")]
    pub resonite: bool,
    /// What changes when the toggle is on. Not used by a cycler (it has `options`).
    pub actions: Vec<ToggleAction>,
    /// A toggle with options is a cycler (task 078; doc/mapping.md, cyclers): one menu entry that steps through
    /// the options, each a set of actions. Its `actions`, `defaultOn` and `exclusiveGroups` are not used. Left out
    /// of the file when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<CyclerOption>,
    /// A cycler's option the avatar starts with (index into `options`; one past the end is the first). Left out
    /// of the file when 0.
    #[serde(default, skip_serializing_if = "is_zero_index")]
    pub start_option: usize,
    /// A toggle with this is a takeover (task 128; doc/mapping.md, takeovers): while it is on, what it takes wins
    /// over the targets' own state; off, every target shows its own state again. Its `actions`, `options` and
    /// `exclusiveGroups` are not used. Left out of the file when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takeover: Option<Takeover>,
}

impl Toggle {
    /// Whether this toggle is a cycler (it has options and is not a takeover).
    pub fn is_cycler(&self) -> bool {
        !self.options.is_empty() && self.takeover.is_none()
    }

    /// Whether this toggle is a takeover.
    pub fn is_takeover(&self) -> bool {
        self.takeover.is_some()
    }

    /// Whether this is a toggle with actions: neither a cycler nor a takeover.
    pub fn is_plain(&self) -> bool {
        !self.is_cycler() && !self.is_takeover()
    }

    /// A cycler's start option, clamped to its options (0 when there are none).
    pub fn start(&self) -> usize {
        if self.start_option < self.options.len() {
            self.start_option
        } else {
            0
        }
    }
}

/// The exclusive groups in a text: the names between its commas, trimmed, empty and repeated ones left out.
pub fn split_groups(names: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in names.split(',').map(str::trim) {
        if !name.is_empty() && !out.iter().any(|x| x == name) {
            out.push(name.to_owned());
        }
    }
    out
}

/// Reads [`Toggle::exclusive_groups`]: a list, or the one text of older files (VRCFury took a comma in it as several
/// groups already).
fn group_names<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Names {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Names::deserialize(d)? {
        Names::One(name) => split_groups(&name),
        Names::Many(names) => split_groups(&names.join(",")),
    })
}

fn is_zero_index(v: &usize) -> bool {
    *v == 0
}

fn yes() -> bool {
    true
}

/// One option of a cycler: its name (shown in the menu) and what it sets. What it doesn't set that another option
/// of the same cycler sets takes its default: a shape key its default value, a mesh its start state, a material
/// slot its own material.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CyclerOption {
    /// Option name, shown on the menu item while it is the current one.
    pub name: String,
    /// What the option sets.
    #[serde(default)]
    pub actions: Vec<CyclerAction>,
}

/// One thing a [`CyclerOption`] sets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum CyclerAction {
    /// Show or hide a mesh object.
    Mesh {
        /// Mesh (or clone) name.
        mesh: String,
        /// Whether the mesh is shown in this option.
        shown: bool,
    },
    /// Set a shape key.
    ShapeKey {
        /// Mesh the key is on.
        mesh: String,
        /// Shape key name.
        key: String,
        /// Key value in this option (0 to 1).
        #[schemars(range(min = 0.0, max = 1.0))]
        value: f32,
    },
    /// Show a material in one slot.
    Material {
        /// Mesh name.
        mesh: String,
        /// Material slot index.
        slot: u32,
        /// Material shown in this option.
        material: String,
    },
}

impl CyclerAction {
    /// The mesh the action is on.
    pub fn mesh(&self) -> &str {
        match self {
            CyclerAction::Mesh { mesh, .. }
            | CyclerAction::ShapeKey { mesh, .. }
            | CyclerAction::Material { mesh, .. } => mesh,
        }
    }
}

/// What a takeover takes over while it is on (task 128; doc/config/toggles.md, takeovers).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Takeover {
    /// Its targets, each with what it gets while the takeover is on.
    #[serde(default)]
    pub takes: Vec<TakeTarget>,
    /// Its place in the takeovers' order: 0 is the top. Where several takeovers that are on take the same
    /// target, the one higher in the order (the lower number; on a tie, the one first in `toggles`) wins.
    #[serde(default)]
    pub order: u32,
}

/// One target of a [`Takeover`] and what it gets while the takeover is on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum TakeTarget {
    /// Every toggle of an exclusive group, forced off or on.
    Group {
        /// A name in the toggles' `exclusiveGroups`.
        group: String,
        /// Whether they are forced on (else off).
        on: bool,
    },
    /// One toggle as a whole, forced off or on.
    Toggle {
        /// The toggle's label.
        toggle: String,
        /// Whether it is forced on (else off).
        on: bool,
    },
    /// A mesh object shown or hidden.
    Mesh {
        /// Mesh (or clone) name.
        mesh: String,
        /// Whether the mesh is shown.
        shown: bool,
    },
    /// A shape key at a value.
    ShapeKey {
        /// Mesh the key is on.
        mesh: String,
        /// Shape key name.
        key: String,
        /// Key value (0 to 1).
        #[schemars(range(min = 0.0, max = 1.0))]
        value: f32,
    },
    /// A material in one slot.
    Material {
        /// Mesh name.
        mesh: String,
        /// Material slot index.
        slot: u32,
        /// Material shown.
        material: String,
    },
}

impl TakeTarget {
    /// The action this target is, for a mesh, shape key or material target; `None` for a group or toggle.
    pub fn action(&self) -> Option<CyclerAction> {
        Some(match self {
            TakeTarget::Mesh { mesh, shown } => CyclerAction::Mesh {
                mesh: mesh.clone(),
                shown: *shown,
            },
            TakeTarget::ShapeKey { mesh, key, value } => CyclerAction::ShapeKey {
                mesh: mesh.clone(),
                key: key.clone(),
                value: *value,
            },
            TakeTarget::Material {
                mesh,
                slot,
                material,
            } => CyclerAction::Material {
                mesh: mesh.clone(),
                slot: *slot,
                material: material.clone(),
            },
            TakeTarget::Group { .. } | TakeTarget::Toggle { .. } => return None,
        })
    }

    /// The mesh a mesh, shape key or material target is on.
    pub fn mesh(&self) -> Option<&str> {
        match self {
            TakeTarget::Mesh { mesh, .. }
            | TakeTarget::ShapeKey { mesh, .. }
            | TakeTarget::Material { mesh, .. } => Some(mesh),
            TakeTarget::Group { .. } | TakeTarget::Toggle { .. } => None,
        }
    }
}

/// One target of a [`Toggle`], described by its "on" state; "off" is the opposite / the base state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ToggleAction {
    /// Turn a mesh object on or off.
    Mesh {
        /// Mesh (or clone) name.
        mesh: String,
        /// Whether the mesh is shown while the toggle is on (it is the opposite while off).
        on: bool,
    },
    /// Set a shape key.
    ShapeKey {
        /// Mesh the key is on.
        mesh: String,
        /// Shape key name.
        key: String,
        /// Key value while off.
        #[serde(default)]
        off_value: f32,
        /// Key value while on.
        #[serde(default = "one")]
        on_value: f32,
        /// Also hide the faces the key moves with Poiyomi UV tile discard while applied (Unity only).
        #[serde(default)]
        uv_discard: bool,
    },
    /// Swap the material in one slot.
    Material {
        /// Mesh name.
        mesh: String,
        /// Material slot index.
        slot: u32,
        /// Material shown while on (the slot's own material while off).
        material: String,
    },
}

fn one() -> f32 {
    1.0
}

// ---------------------------------------------------------------- decimation, clones, variants

/// How much a mesh is decimated (in Blender, shape keys kept).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Decimation {
    /// Share of triangles kept, 0-1 (1 = unchanged).
    pub ratio: f32,
}

/// A copy of a mesh exported next to the source, usually decimated, for variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MeshClone {
    /// Clone name (unique among meshes and clones).
    pub name: String,
    /// Source mesh.
    pub source: String,
    /// Decimation of the clone; none = an exact copy.
    #[serde(default)]
    pub decimation: Option<Decimation>,
    /// Whether the clone is shown in the base avatar (normally off; a variant that removes the source shows the
    /// clone in its place).
    #[serde(default)]
    pub enabled: bool,
}

/// A variant: the base avatar minus what it removes, with its own toggle start states (a Unity prefab variant,
/// one Resonite package).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Variant {
    /// Variant name (prefab / package name), unique.
    pub name: String,
    /// Meshes and clones removed from this variant: they are gone from it completely (not in its Resonite
    /// package, removed from the Unity prefab variant). A clone whose source is removed is shown in its place.
    #[serde(default)]
    pub removed: BTreeSet<String>,
    /// Toggle label (or shape key toggle `<mesh>/<key>`) -> starts on. Not listed = base default. Only used on
    /// the platforms the toggle is built for.
    #[serde(default)]
    pub toggle_defaults: BTreeMap<String, bool>,
    /// Produce this variant for Unity (only when the project's targets have Unity).
    #[serde(default = "yes")]
    pub unity: bool,
    /// Produce this variant for Resonite (only when the project's targets have Resonite).
    #[serde(default = "yes")]
    pub resonite: bool,
    /// A Quest (Android) variant: Unity only, VRChat's mobile materials instead of Poiyomi, ranked against
    /// VRChat's mobile limits (doc/config/targets_variants.md, Quest variants).
    #[serde(default)]
    pub quest: bool,
}

impl Variant {
    /// Whether a mesh or clone is in this variant (not removed).
    pub fn keeps(&self, name: &str) -> bool {
        !self.removed.contains(name)
    }

    /// The variant's own choice for `platform`; the project's targets decide too
    /// ([`AvatarConfig::builds_variant`]).
    pub fn wants(&self, platform: Platform) -> bool {
        match platform {
            Platform::Unity => self.unity,
            // a Quest variant is a Unity prefab variant only
            Platform::Resonite => self.resonite && !self.quest,
        }
    }
}

impl AvatarConfig {
    /// Whether a clone is shown when the avatar starts: in the base (`variant` none) when it is `enabled`; in a
    /// variant also when the variant removes its source and keeps the clone (it stands in for the source). A
    /// removed clone is never shown.
    pub fn clone_shown(&self, clone: &MeshClone, variant: Option<&Variant>) -> bool {
        match variant {
            None => clone.enabled,
            Some(v) => v.keeps(&clone.name) && (clone.enabled || !v.keeps(&clone.source)),
        }
    }
}

// ---------------------------------------------------------------- physbones

/// PhysBone setup.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct PhysBoneConfig {
    /// The chains. Filled by the default rules (Unity project, or guessed from bone names), then edited.
    pub chains: Vec<PhysBoneChain>,
    /// Colliders the chains refer to by name.
    pub colliders: Vec<PhysBoneCollider>,
}

/// Where a chain came from (shown in the UI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ChainOrigin {
    /// Added or edited by the user.
    #[default]
    User,
    /// Taken over from the Unity project.
    UnityProject,
    /// Guessed from bone names.
    Guessed,
}

/// Kind of chain: a preset of settings, or `Custom` once a value differs from its preset (task 110).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum ChainKind {
    Hair,
    Tail,
    Ear,
    Skirt,
    Breast,
    /// The user's own values (before task 110 `other`, read as this).
    #[default]
    #[serde(alias = "other")]
    Custom,
}

/// One PhysBone (one chain root).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhysBoneChain {
    /// Root bone; the chain is the root and its children.
    pub root_bone: String,
    /// Bones under the root left out of the chain.
    #[serde(default)]
    pub ignored_bones: Vec<String>,
    /// Kind of chain.
    #[serde(default)]
    pub kind: ChainKind,
    /// Where the chain came from.
    #[serde(default)]
    pub origin: ChainOrigin,
    /// Physics settings (PhysBone "Simplified" integration values).
    #[serde(default)]
    pub settings: PhysBoneSettings,
    /// Names of the colliders in [`PhysBoneConfig::colliders`] this chain collides with.
    #[serde(default)]
    pub colliders: Vec<String>,
    /// Resonite only: one dynamic bone chain on each child of the root (ignored ones left out) instead of one on
    /// the root; VRChat keeps one PhysBone on the root (doc/mapping.md, physbones).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resonite_per_child: bool,
    /// Resonite's own values for the chain (task 110), used instead of the ones mapped from `settings`: the
    /// override while VRChat is a target, the setup itself while only Resonite is. None: mapped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic_bone: Option<DynamicBoneSettings>,
    /// The override is switched off: `dynamicBone` keeps its values but is not used (mapped instead) until it is
    /// switched on again (decided 2026-12-19: switching it off loses nothing). Left out of the file while off is false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dynamic_bone_off: bool,
}

impl PhysBoneChain {
    /// Resonite's own values while they are used (set and not switched off).
    pub fn dynamic_bone_used(&self) -> Option<&DynamicBoneSettings> {
        self.dynamic_bone
            .as_ref()
            .filter(|_| !self.dynamic_bone_off)
    }
}

/// How a PhysBone moves (VRChat's `integrationType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PbIntegration {
    /// Pull, Spring, no Stiffness.
    #[default]
    Simplified,
    /// Pull, Momentum, Stiffness.
    Advanced,
}

/// What `immobile` is measured against (VRChat's `immobileType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PbImmobile {
    /// Every movement of the avatar.
    #[default]
    AllMotion,
    /// Only movement in the world (not the avatar's own).
    World,
}

/// A PhysBone's rotation limit (VRChat's `limitType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum PbLimit {
    #[default]
    None,
    Angle,
    Hinge,
    Polar,
}

/// What a PhysBone does at a bone with several children (VRChat's `multiChildType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum PbMultiChild {
    #[default]
    Ignore,
    First,
    Average,
}

/// Resonite's `DynamicBoneChain` values, as the component has them (task 110; doc/mapping.md, physbones).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[allow(missing_docs)]
pub struct DynamicBoneSettings {
    pub inertia: f32,
    pub inertia_force: f32,
    pub damping: f32,
    pub elasticity: f32,
    pub stiffness: f32,
    pub simulate_terminal_bones: bool,
    /// `BaseBoneRadius`, metres.
    pub base_bone_radius: f32,
    pub dynamic_player_collision: bool,
    pub collide_with_own_body: bool,
    pub collide_with_head: bool,
    pub collide_with_body: bool,
    pub collide_with_left_hand: bool,
    pub collide_with_right_hand: bool,
    /// m/s², in the avatar's space.
    pub gravity: [f32; 3],
    pub use_user_gravity_direction: bool,
    pub local_force: [f32; 3],
    pub global_stretch: f32,
    pub max_stretch_ratio: f32,
    pub stretch_restore_speed: f32,
    pub is_grabbable: bool,
    pub allow_steal: bool,
    pub ignore_grab_on_first_bone: bool,
    pub grab_radius_tolerance: f32,
    pub grab_release_distance: f32,
    pub grab_slipping: bool,
    pub grab_terminal_bones: bool,
    /// Per bone of the chain (bone name ->): what differs from the worked-out values (task 113). A bone not listed
    /// gets its radius modifier from the PhysBone's Radius curve (1 without one) and collides.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub bones: BTreeMap<String, DynamicBoneBone>,
}

/// One bone's settings in a Resonite chain (`DynamicBoneChain.Bones`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DynamicBoneBone {
    /// Multiplies the chain's bone radius.
    pub radius_modifier: f32,
    /// Collides at all.
    pub collide: bool,
}

impl Default for DynamicBoneSettings {
    /// The Resonite component's defaults.
    fn default() -> Self {
        Self {
            inertia: 0.2,
            inertia_force: 2.0,
            damping: 5.0,
            elasticity: 100.0,
            stiffness: 0.2,
            simulate_terminal_bones: true,
            base_bone_radius: 0.025,
            dynamic_player_collision: true,
            collide_with_own_body: false,
            collide_with_head: true,
            collide_with_body: true,
            collide_with_left_hand: true,
            collide_with_right_hand: true,
            gravity: [0.0; 3],
            use_user_gravity_direction: true,
            local_force: [0.0; 3],
            global_stretch: 1.0,
            max_stretch_ratio: 1.0,
            stretch_restore_speed: 6.0,
            is_grabbable: false,
            allow_steal: true,
            ignore_grab_on_first_bone: false,
            grab_radius_tolerance: 1.25,
            grab_release_distance: 1.0,
            grab_slipping: false,
            grab_terminal_bones: false,
            bones: BTreeMap::new(),
        }
    }
}

/// VRChat's PhysBone values, as the component has them (curves left out); doc/mapping.md converts them for
/// Resonite. The fields after `allowSelfCollision` came with task 110; older files get their defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct PhysBoneSettings {
    /// Pull, 0-1.
    pub pull: f32,
    /// Spring (Simplified) / Momentum (Advanced), 0-1.
    pub spring: f32,
    /// Stiffness, 0-1 (Advanced only in VRChat).
    pub stiffness: f32,
    /// Gravity, 0-1 (world down).
    pub gravity: f32,
    /// Collision radius in metres.
    pub radius: f32,
    /// Max stretch (0 = none).
    pub max_stretch: f32,
    /// Allow grabbing (by the wearer and others).
    pub allow_grabbing: bool,
    /// Allow collision with the wearer's own hands.
    pub allow_self_collision: bool,
    /// Simplified or Advanced.
    pub integration: PbIntegration,
    /// Gravity falloff, 0-1.
    pub gravity_falloff: f32,
    /// What immobile is measured against.
    pub immobile_type: PbImmobile,
    /// Immobile, 0-1.
    pub immobile: f32,
    /// Allow collision with others' hands.
    pub allow_others_collision: bool,
    /// Rotation limit.
    pub limit: PbLimit,
    /// Max angle X (degrees; the cone for Angle, the swing for Hinge and Polar).
    pub max_angle_x: f32,
    /// Max angle Z (degrees; Polar).
    pub max_angle_z: f32,
    /// Limit rotation (degrees, x y z).
    pub limit_rotation: [f32; 3],
    /// Max squish, 0-1.
    pub max_squish: f32,
    /// Stretch motion, 0-1.
    pub stretch_motion: f32,
    /// Allow posing (by the wearer and others).
    pub allow_posing: bool,
    /// Grab movement, 0-1.
    pub grab_movement: f32,
    /// Snap to hand when grabbed.
    pub snap_to_hand: bool,
    /// Several children.
    pub multi_child: PbMultiChild,
    /// Is animated.
    pub is_animated: bool,
    /// Reset when disabled.
    pub reset_when_disabled: bool,
    /// Parameter prefix (`<name>_IsGrabbed`, ...); empty: none.
    pub parameter: String,
    /// The fields' curves along the chain (task 113); none set: left out of the file.
    #[serde(skip_serializing_if = "PbCurves::is_empty")]
    pub curves: PbCurves,
}

/// One point of a [`PbCurve`]: where along the chain (0 the root, 1 the end), the multiplier there, and its tangents
/// as Unity's curve editor has them (task 116). The tangent fields are left out of the file while they are the
/// defaults (straight lines), so a curve from before task 116 reads and writes as it did.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CurveKey {
    pub time: f32,
    pub value: f32,
    /// The slope coming in (from the left), used while the left side is [`TangentMode::Free`].
    #[serde(default, skip_serializing_if = "is_zero")]
    pub in_slope: f32,
    /// The slope going out (to the right), used while the right side is [`TangentMode::Free`] and the key is
    /// broken (not broken: both sides use `inSlope`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub out_slope: f32,
    /// The left side's tangent.
    #[serde(default, skip_serializing_if = "TangentMode::is_linear")]
    pub left: TangentMode,
    /// The right side's tangent.
    #[serde(default, skip_serializing_if = "TangentMode::is_linear")]
    pub right: TangentMode,
    /// The two sides have their own tangents (Unity's Broken). Not broken, a smooth mode is shared by both sides
    /// with one slope.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub broken: bool,
}

impl CurveKey {
    /// A key with straight lines to its neighbours (the default).
    pub fn new(time: f32, value: f32) -> Self {
        CurveKey {
            time,
            value,
            ..Default::default()
        }
    }

    /// A key as Unity's curve editor adds one: Clamped Auto on both sides.
    pub fn clamped_auto(time: f32, value: f32) -> Self {
        CurveKey {
            left: TangentMode::ClampedAuto,
            right: TangentMode::ClampedAuto,
            ..Self::new(time, value)
        }
    }
}

/// How one side of a [`CurveKey`] gets its slope (Unity's tangent modes, task 116).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum TangentMode {
    /// A straight line to the neighbour on this side (an end key: the slope of its other side). The default, so a
    /// curve from before task 116 stays straight lines.
    #[default]
    Linear,
    /// Smooth, without overshooting its neighbours: flat at a highest or lowest point and at the ends (Unity's
    /// default for a new key).
    ClampedAuto,
    /// Smooth: the slope from the key before to the key after; flat at the ends.
    Auto,
    /// The slope stored in the key (`inSlope` / `outSlope`).
    Free,
    /// A step: the segment holds the left key's value up to the next key.
    Constant,
}

impl TangentMode {
    fn is_linear(&self) -> bool {
        *self == TangentMode::Linear
    }

    /// Clamped Auto, Auto or Free: the modes a key that is not broken shares between its sides.
    pub fn smooth(self) -> bool {
        matches!(
            self,
            TangentMode::ClampedAuto | TangentMode::Auto | TangentMode::Free
        )
    }

    /// Unity's number for the mode (`AnimationUtility.TangentMode`).
    pub fn unity(self) -> u32 {
        match self {
            TangentMode::Free => 0,
            TangentMode::Auto => 1,
            TangentMode::Linear => 2,
            TangentMode::Constant => 3,
            TangentMode::ClampedAuto => 4,
        }
    }

    /// The mode of Unity's number, if it is one.
    pub fn from_unity(n: u32) -> Option<Self> {
        Some(match n {
            0 => TangentMode::Free,
            1 => TangentMode::Auto,
            2 => TangentMode::Linear,
            3 => TangentMode::Constant,
            4 => TangentMode::ClampedAuto,
            _ => return None,
        })
    }
}

/// A PhysBone field's curve along the chain (VRChat's AnimationCurve, task 113): the field's value is multiplied by
/// the curve at each bone's place along the chain. Between two keys a cubic (Hermite) from their tangents, straight
/// lines with the default tangents (task 116). Switched off (`off`), it is kept but not used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PbCurve {
    /// At least one point, in time order.
    pub keys: Vec<CurveKey>,
    /// Kept but not used.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

impl PbCurve {
    /// A flat curve at 1 (the value everywhere).
    pub fn flat() -> Self {
        Self::of(&[(0.0, 1.0), (1.0, 1.0)])
    }

    /// A curve through these points, straight lines between them.
    pub fn of(points: &[(f32, f32)]) -> Self {
        PbCurve {
            keys: points
                .iter()
                .map(|&(time, value)| CurveKey::new(time, value))
                .collect(),
            off: false,
        }
    }

    /// The slope of the segment from key `a` to the next one (0 when they share a time).
    fn secant(&self, a: usize) -> f32 {
        let (p, q) = (self.keys[a], self.keys[a + 1]);
        let dt = q.time - p.time;
        if dt > 0.0 {
            (q.value - p.value) / dt
        } else {
            0.0
        }
    }

    /// The modes key `i`'s sides use: its own when broken; not broken, a smooth mode on either side is used on
    /// both.
    pub fn modes(&self, i: usize) -> (TangentMode, TangentMode) {
        let k = self.keys[i];
        if k.broken {
            (k.left, k.right)
        } else if k.left.smooth() {
            (k.left, k.left)
        } else if k.right.smooth() {
            (k.right, k.right)
        } else {
            (k.left, k.right)
        }
    }

    /// Key `i`'s slopes (in, out) as its modes give them; a Constant side is infinite (as Unity writes it).
    pub fn slopes(&self, i: usize) -> (f32, f32) {
        let n = self.keys.len();
        let k = self.keys[i];
        let (left, right) = self.modes(i);
        let before = (i > 0).then(|| self.secant(i - 1));
        let after = (i + 1 < n).then(|| self.secant(i));
        let auto = |clamped: bool| {
            let (Some(d0), Some(d1)) = (before, after) else {
                return 0.0; // an end key is flat
            };
            if clamped && d0 * d1 <= 0.0 {
                return 0.0; // a highest or lowest point
            }
            let (p, q) = (self.keys[i - 1], self.keys[i + 1]);
            let dt = q.time - p.time;
            let m = if dt > 0.0 {
                (q.value - p.value) / dt
            } else {
                0.0
            };
            if clamped {
                // no overshoot: at most 3 times the flatter neighbouring segment (Fritsch–Carlson)
                let limit = 3.0 * d0.abs().min(d1.abs());
                m.clamp(-limit, limit)
            } else {
                m
            }
        };
        let side = |mode: TangentMode, own: Option<f32>, other: Option<f32>, free: f32| match mode {
            TangentMode::Linear => own.or(other).unwrap_or(0.0),
            TangentMode::Constant => f32::INFINITY,
            TangentMode::Auto => auto(false),
            TangentMode::ClampedAuto => auto(true),
            TangentMode::Free => free,
        };
        let out_free = if k.broken { k.out_slope } else { k.in_slope };
        (
            side(left, before, after, k.in_slope),
            side(right, after, before, out_free),
        )
    }

    /// The multiplier at `t` (0 the root, 1 the end): between two keys a cubic from the left key's out-slope and
    /// the right key's in-slope (a straight line when both sides are Linear, a step when either is Constant), the
    /// end points' values beyond them.
    pub fn eval(&self, t: f32) -> f32 {
        let k = &self.keys;
        let (Some(first), Some(last)) = (k.first(), k.last()) else {
            return 1.0;
        };
        if t <= first.time {
            return first.value;
        }
        if t >= last.time {
            return last.value;
        }
        for i in 0..k.len() - 1 {
            let (a, b) = (k[i], k[i + 1]);
            if t > b.time {
                continue;
            }
            let span = b.time - a.time;
            let f = if span > 0.0 { (t - a.time) / span } else { 0.0 };
            let (right, left) = (self.modes(i).1, self.modes(i + 1).0);
            if right == TangentMode::Linear && left == TangentMode::Linear {
                return a.value + (b.value - a.value) * f;
            }
            let (m0, m1) = (self.slopes(i).1, self.slopes(i + 1).0);
            if !m0.is_finite() || !m1.is_finite() {
                return if t < b.time { a.value } else { b.value };
            }
            let (f2, f3) = (f * f, f * f * f);
            return a.value * (2.0 * f3 - 3.0 * f2 + 1.0)
                + m0 * span * (f3 - 2.0 * f2 + f)
                + b.value * (3.0 * f2 - 2.0 * f3)
                + m1 * span * (f3 - f2);
        }
        last.value
    }
}

/// The curves a PhysBone's fields can have (VRChat's `<field>Curve`), each optional (task 113).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[allow(missing_docs)]
pub struct PbCurves {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spring: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stiffness: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gravity: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gravity_falloff: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub immobile: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_angle_x: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_angle_z: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_rotation_x: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_rotation_y: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_rotation_z: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_stretch: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_squish: Option<PbCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stretch_motion: Option<PbCurve>,
}

/// A field that can have a curve: its name in Unity's PhysBone (`<name>Curve`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum PbCurveField {
    Pull,
    Spring,
    Stiffness,
    Gravity,
    GravityFalloff,
    Immobile,
    Radius,
    MaxAngleX,
    MaxAngleZ,
    LimitRotationX,
    LimitRotationY,
    LimitRotationZ,
    MaxStretch,
    MaxSquish,
    StretchMotion,
}

impl PbCurveField {
    pub const ALL: [PbCurveField; 15] = [
        Self::Pull,
        Self::Spring,
        Self::Stiffness,
        Self::Gravity,
        Self::GravityFalloff,
        Self::Immobile,
        Self::Radius,
        Self::MaxAngleX,
        Self::MaxAngleZ,
        Self::LimitRotationX,
        Self::LimitRotationY,
        Self::LimitRotationZ,
        Self::MaxStretch,
        Self::MaxSquish,
        Self::StretchMotion,
    ];

    /// The field's name in Unity's PhysBone (its curve is `<name>Curve`).
    pub fn unity_name(self) -> &'static str {
        match self {
            Self::Pull => "pull",
            Self::Spring => "spring",
            Self::Stiffness => "stiffness",
            Self::Gravity => "gravity",
            Self::GravityFalloff => "gravityFalloff",
            Self::Immobile => "immobile",
            Self::Radius => "radius",
            Self::MaxAngleX => "maxAngleX",
            Self::MaxAngleZ => "maxAngleZ",
            Self::LimitRotationX => "limitRotationX",
            Self::LimitRotationY => "limitRotationY",
            Self::LimitRotationZ => "limitRotationZ",
            Self::MaxStretch => "maxStretch",
            Self::MaxSquish => "maxSquish",
            Self::StretchMotion => "stretchMotion",
        }
    }
}

impl PbCurves {
    pub fn is_empty(&self) -> bool {
        PbCurveField::ALL.iter().all(|f| self.get(*f).is_none())
    }

    pub fn get(&self, f: PbCurveField) -> Option<&PbCurve> {
        self.slot(f).as_ref()
    }

    /// The curve while it is used (set and not switched off).
    pub fn used(&self, f: PbCurveField) -> Option<&PbCurve> {
        self.get(f).filter(|c| !c.off)
    }

    /// The multiplier at `t` (1 without a used curve).
    pub fn at(&self, f: PbCurveField, t: f32) -> f32 {
        self.used(f).map_or(1.0, |c| c.eval(t))
    }

    pub fn get_mut(&mut self, f: PbCurveField) -> &mut Option<PbCurve> {
        match f {
            PbCurveField::Pull => &mut self.pull,
            PbCurveField::Spring => &mut self.spring,
            PbCurveField::Stiffness => &mut self.stiffness,
            PbCurveField::Gravity => &mut self.gravity,
            PbCurveField::GravityFalloff => &mut self.gravity_falloff,
            PbCurveField::Immobile => &mut self.immobile,
            PbCurveField::Radius => &mut self.radius,
            PbCurveField::MaxAngleX => &mut self.max_angle_x,
            PbCurveField::MaxAngleZ => &mut self.max_angle_z,
            PbCurveField::LimitRotationX => &mut self.limit_rotation_x,
            PbCurveField::LimitRotationY => &mut self.limit_rotation_y,
            PbCurveField::LimitRotationZ => &mut self.limit_rotation_z,
            PbCurveField::MaxStretch => &mut self.max_stretch,
            PbCurveField::MaxSquish => &mut self.max_squish,
            PbCurveField::StretchMotion => &mut self.stretch_motion,
        }
    }

    fn slot(&self, f: PbCurveField) -> &Option<PbCurve> {
        match f {
            PbCurveField::Pull => &self.pull,
            PbCurveField::Spring => &self.spring,
            PbCurveField::Stiffness => &self.stiffness,
            PbCurveField::Gravity => &self.gravity,
            PbCurveField::GravityFalloff => &self.gravity_falloff,
            PbCurveField::Immobile => &self.immobile,
            PbCurveField::Radius => &self.radius,
            PbCurveField::MaxAngleX => &self.max_angle_x,
            PbCurveField::MaxAngleZ => &self.max_angle_z,
            PbCurveField::LimitRotationX => &self.limit_rotation_x,
            PbCurveField::LimitRotationY => &self.limit_rotation_y,
            PbCurveField::LimitRotationZ => &self.limit_rotation_z,
            PbCurveField::MaxStretch => &self.max_stretch,
            PbCurveField::MaxSquish => &self.max_squish,
            PbCurveField::StretchMotion => &self.stretch_motion,
        }
    }
}

impl Default for PhysBoneSettings {
    /// The VRChat PhysBone component's defaults.
    fn default() -> Self {
        Self {
            pull: 0.2,
            spring: 0.2,
            stiffness: 0.2,
            gravity: 0.0,
            radius: 0.0,
            max_stretch: 0.0,
            allow_grabbing: true,
            allow_self_collision: false,
            integration: PbIntegration::Simplified,
            gravity_falloff: 0.0,
            immobile_type: PbImmobile::AllMotion,
            immobile: 0.0,
            allow_others_collision: true,
            limit: PbLimit::None,
            max_angle_x: 45.0,
            max_angle_z: 45.0,
            limit_rotation: [0.0; 3],
            max_squish: 0.0,
            stretch_motion: 0.0,
            allow_posing: true,
            grab_movement: 0.5,
            snap_to_hand: false,
            multi_child: PbMultiChild::Ignore,
            is_animated: false,
            reset_when_disabled: false,
            parameter: String::new(),
            curves: PbCurves::default(),
        }
    }
}

/// A PhysBone collider on a bone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhysBoneCollider {
    /// Collider name (unique), referenced by chains.
    pub name: String,
    /// Bone the collider sits on.
    pub bone: String,
    /// Shape.
    pub shape: ColliderShape,
    /// Offset from the bone in metres (x, y, z).
    #[serde(default)]
    pub offset: [f32; 3],
    /// Resonite's spheres for this collider (task 110), used instead of the ones mapped from `shape`: the override
    /// while VRChat is a target, the setup itself while only Resonite is. None: mapped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resonite_spheres: Option<Vec<ColliderSphere>>,
    /// The spheres override is switched off: `resoniteSpheres` keeps its values but is not used until it is switched
    /// on again. Left out of the file while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resonite_spheres_off: bool,
}

impl PhysBoneCollider {
    /// Resonite's own spheres while they are used (set and not switched off).
    pub fn spheres_used(&self) -> Option<&Vec<ColliderSphere>> {
        self.resonite_spheres
            .as_ref()
            .filter(|_| !self.resonite_spheres_off)
    }
}

/// One `DynamicBoneSphereCollider` of a collider in Resonite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ColliderSphere {
    /// Radius in metres.
    pub radius: f32,
    /// Centre, from the bone in metres (x, y, z), in the bone's axes as the collider's offset.
    pub offset: [f32; 3],
}

/// Collider shape. Resonite only has spheres (doc/mapping.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ColliderShape {
    /// Sphere.
    Sphere {
        /// Radius in metres.
        radius: f32,
    },
    /// Capsule along the bone's Y axis.
    Capsule {
        /// Radius in metres.
        radius: f32,
        /// Height in metres.
        height: f32,
    },
    /// Plane (dropped for Resonite).
    Plane,
}

// ---------------------------------------------------------------- textures

/// Texture assignment overrides and output settings.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TextureConfig {
    /// Material name -> what feeds it, replacing the automatic match for that material.
    pub assignments: BTreeMap<String, TextureAssignment>,
    /// Output settings.
    pub output: TextureOutput,
}

/// A user's texture choice for one material.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TextureAssignment {
    /// Texture set (from a `.spp` or grouped loose files) for the material; empty = keep the automatic one.
    pub texture_set: String,
    /// Single maps set or replaced by hand: role -> texture file path.
    pub maps: BTreeMap<crate::derived::TextureRole, String>,
    /// Use no textures for this material at all.
    pub none: bool,
}

/// Texture output settings. The size and compression of each written texture (an output file of the repacking, by
/// its file name): its own value when it has one, else the value for all ([`crate::textures::size`]).
///
/// Read through [`TextureOutputFile`]: a file saved before task 129 has task 080's `format` / `formatPerTexture`
/// (or neither) instead of `compression` / `compressionPerTexture`; those read as the legacy intents
/// ([`TextureQuality::CompressedAsBefore`], [`TextureQuality::HighQualityAsBefore`]), so old projects give the
/// same output until the user picks an intent. Saved with the new keys only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", from = "TextureOutputFile")]
pub struct TextureOutput {
    /// Max size of every texture, in pixels (its longer side; a larger texture is scaled down when it is written,
    /// for every target, and Unity imports it at this max size). Read from `unityMaxSize` too (before task 080).
    pub max_size: u32,
    /// Per-texture max sizes: output file name -> max size. Read from `unityMaxSizePerTexture` too.
    pub max_size_per_texture: BTreeMap<String, u32>,
    /// Compression (quality intent) of every texture; each writer turns it into its own format (task 129).
    pub compression: TextureQuality,
    /// Per-texture compression: output file name -> intent.
    pub compression_per_texture: BTreeMap<String, TextureQuality>,
    /// Crunch the textures of the intents that allow it (Auto, Balanced; Small always crunches): Unity's crunched
    /// formats, Resonite's `*_Crunched` formats. Smaller downloads, same GPU memory, some loss.
    pub crunch: bool,
    /// Also write the loose PNG textures (and FBX) to the output folder.
    pub write_loose_files: bool,
    /// Unity import max size of every texture when the project is built for Android (Quest variants): the
    /// textures' Android override, written only when a Quest variant is built.
    pub quest_max_size: u32,
}

impl Default for TextureOutput {
    fn default() -> Self {
        Self {
            max_size: 2048,
            max_size_per_texture: BTreeMap::new(),
            compression: TextureQuality::default(),
            compression_per_texture: BTreeMap::new(),
            crunch: false,
            write_loose_files: false,
            quest_max_size: 1024,
        }
    }
}

impl TextureOutput {
    /// Whether the value for all or a texture's own value is a legacy intent (an old project not changed yet).
    pub fn has_legacy(&self) -> bool {
        self.compression.is_legacy() || self.compression_per_texture.values().any(|q| q.is_legacy())
    }
}

/// [`TextureOutput`] as a file holds it: the keys of every version (task 080's `format` / `formatPerTexture`, the
/// size keys from before task 080).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TextureOutputFile {
    /// [`TextureOutput::max_size`].
    #[serde(alias = "unityMaxSize")]
    pub max_size: u32,
    /// [`TextureOutput::max_size_per_texture`].
    #[serde(alias = "unityMaxSizePerTexture")]
    pub max_size_per_texture: BTreeMap<String, u32>,
    /// Task 129's intent for all; when missing the file is older and `format` is read as a legacy intent.
    pub compression: Option<TextureQuality>,
    /// [`TextureOutput::compression_per_texture`].
    pub compression_per_texture: Option<BTreeMap<String, TextureQuality>>,
    /// [`TextureOutput::crunch`].
    pub crunch: bool,
    /// Task 080's format for all (read only).
    pub format: Option<TextureFormat>,
    /// Task 080's per-texture formats (read only).
    pub format_per_texture: BTreeMap<String, TextureFormat>,
    /// [`TextureOutput::write_loose_files`].
    pub write_loose_files: bool,
    /// [`TextureOutput::quest_max_size`].
    pub quest_max_size: u32,
}

impl Default for TextureOutputFile {
    fn default() -> Self {
        let d = TextureOutput::default();
        Self {
            max_size: d.max_size,
            max_size_per_texture: BTreeMap::new(),
            compression: None,
            compression_per_texture: None,
            crunch: false,
            format: None,
            format_per_texture: BTreeMap::new(),
            write_loose_files: d.write_loose_files,
            quest_max_size: d.quest_max_size,
        }
    }
}

impl From<TextureOutputFile> for TextureOutput {
    fn from(f: TextureOutputFile) -> Self {
        let (compression, compression_per_texture) = match f.compression {
            Some(c) => (c, f.compression_per_texture.unwrap_or_default()),
            // saved before task 129: task 080's formats as the legacy intents
            None => (
                f.format.unwrap_or_default().legacy(),
                f.format_per_texture
                    .into_iter()
                    .map(|(k, v)| (k, v.legacy()))
                    .collect(),
            ),
        };
        Self {
            max_size: f.max_size,
            max_size_per_texture: f.max_size_per_texture,
            compression,
            compression_per_texture,
            crunch: f.crunch,
            write_loose_files: f.write_loose_files,
            quest_max_size: f.quest_max_size,
        }
    }
}

/// How a texture is compressed (task 129): one intent for both platforms, each writer turns it into its own
/// concrete format by what the texture holds ([`crate::textures::size::unity_format`],
/// [`crate::textures::size::resonite_format`]; doc/config/textures.md, textures). Android (Quest variants) always gets
/// ASTC 6x6.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum TextureQuality {
    /// Best for performance with the least loss, by role: DXT1 / BC1, DXT5 / BC3 with alpha, DXT5nm / BC3nm for
    /// normal maps, BC4 for single-channel masks in Unity.
    #[default]
    Auto,
    /// Auto's block formats, always crunched (smaller download, same GPU memory).
    Small,
    /// The same as Auto.
    Balanced,
    /// BC7 (BC5 for normal maps in Unity; Resonite BC3nm): twice the memory of DXT1, much less loss.
    HighQuality,
    /// Not compressed: Unity "None" (RGBA 32 bit), Resonite `Uncompressed`.
    Uncompressed,
    /// Task 080's "Compressed" from an old project: Unity "Normal quality" with its automatic format, Resonite's
    /// automatic format, crunched.
    CompressedAsBefore,
    /// Task 080's "High quality" from an old project: Unity "High quality" with its automatic format, Resonite as
    /// [`TextureQuality::CompressedAsBefore`].
    HighQualityAsBefore,
}

impl TextureQuality {
    /// The intents a user picks, in the order the UI offers them (the legacy ones only show while used).
    pub const PICKS: [TextureQuality; 5] = [
        TextureQuality::Auto,
        TextureQuality::Small,
        TextureQuality::Balanced,
        TextureQuality::HighQuality,
        TextureQuality::Uncompressed,
    ];

    /// The legacy intents, in the order the UI shows them.
    pub const LEGACY: [TextureQuality; 2] = [
        TextureQuality::CompressedAsBefore,
        TextureQuality::HighQualityAsBefore,
    ];

    /// Read from an old project, kept until the user picks an intent.
    pub fn is_legacy(self) -> bool {
        matches!(
            self,
            TextureQuality::CompressedAsBefore | TextureQuality::HighQualityAsBefore
        )
    }

    /// Unity's `textureCompression` of the default platform entry (`TextureImporterCompression`: 0 none, 1 normal
    /// quality, 2 high quality), as before task 129.
    pub fn unity_compression(self) -> u8 {
        match self {
            TextureQuality::Uncompressed => 0,
            TextureQuality::HighQuality | TextureQuality::HighQualityAsBefore => 2,
            _ => 1,
        }
    }
}

/// Task 080's texture format, only read from files saved before task 129 (`format` / `formatPerTexture`).
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum TextureFormat {
    /// Unity "Normal quality", Resonite's default compression.
    #[default]
    Compressed,
    /// Unity "High quality".
    HighQuality,
    /// Not compressed.
    Uncompressed,
}

impl TextureFormat {
    /// The intent it reads as.
    pub fn legacy(self) -> TextureQuality {
        match self {
            TextureFormat::Compressed => TextureQuality::CompressedAsBefore,
            TextureFormat::HighQuality => TextureQuality::HighQualityAsBefore,
            TextureFormat::Uncompressed => TextureQuality::Uncompressed,
        }
    }
}

// ---------------------------------------------------------------- resonite

/// Resonite-only settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ResoniteConfig {
    /// Shader for every material not listed in `materialShaders`.
    pub shader: ResoniteShader,
    /// Material name -> shader.
    pub material_shaders: BTreeMap<String, ResoniteShader>,
    /// Most buttons one context menu page shows, its back button included (doc/mapping.md, toggles); a longer
    /// menu is split into pages. Values below [`ResoniteConfig::MIN_MENU_PAGE_SIZE`] count as that.
    pub menu_page_size: u32,
    /// Avatar protection (`SimpleAvatarProtection` on the root and every mesh): only whoever imports the package
    /// can wear or save it (doc/resonite_avatar.md, avatar root).
    pub avatar_protection: bool,
    /// Meshes that stay whole on the wearer's head in first person (`show`). Of every other mesh the parts that move
    /// with the head are hidden in the wearer's own view (the head's `RenderTransformOverride`). A copy not listed
    /// follows its source mesh; `hide` is for a copy of a shown mesh and means nothing on other meshes.
    pub first_person: BTreeMap<String, FirstPerson>,
    /// The Resonite avatar standard's dynamic variables (doc/resonite_avatar.md, avatar standard); left out of the
    /// JSON while untouched.
    #[serde(skip_serializing_if = "AvatarStandard::is_default")]
    pub standard: AvatarStandard,
    /// The user's own dynamic variable spaces beside the standard's (task 089; doc/resonite_avatar.md, custom spaces
    /// beside the standard): one `DynamicVariableSpace` each on the root. None by default; left out of the JSON
    /// while empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom_spaces: Vec<CustomSpace>,
    /// The slots materials, textures, proxies and toggle logic go under (task 147); left out of the JSON while
    /// untouched.
    #[serde(skip_serializing_if = "AssetSlots::is_default")]
    pub assets: AssetSlots,
}

/// The slots the package's parts go under ([`ResoniteConfig::assets`]; the rules: [`crate::resonite::assets`]).
/// Each row is left out of the JSON while it is its default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct AssetSlots {
    /// A slot per material (`Assets/Materials` under the root by default).
    #[serde(skip_serializing_if = "AssetSlots::default_materials")]
    pub materials: SlotPick,
    /// A slot per texture (`Assets/Textures`).
    #[serde(skip_serializing_if = "AssetSlots::default_textures")]
    pub textures: SlotPick,
    /// The avatar setup's proxies (`Proxies`).
    #[serde(skip_serializing_if = "AssetSlots::default_proxies")]
    pub proxies: SlotPick,
    /// The toggle logic, a slot per scope (`Toggles`).
    #[serde(skip_serializing_if = "AssetSlots::default_toggles")]
    pub toggles: SlotPick,
}

impl AssetSlots {
    pub const MATERIALS: &str = "Assets/Materials";
    pub const TEXTURES: &str = "Assets/Textures";
    pub const PROXIES: &str = "Proxies";
    pub const TOGGLES: &str = "Toggles";

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    fn default_materials(p: &SlotPick) -> bool {
        *p == SlotPick::root(Self::MATERIALS)
    }

    fn default_textures(p: &SlotPick) -> bool {
        *p == SlotPick::root(Self::TEXTURES)
    }

    fn default_proxies(p: &SlotPick) -> bool {
        *p == SlotPick::root(Self::PROXIES)
    }

    fn default_toggles(p: &SlotPick) -> bool {
        *p == SlotPick::root(Self::TOGGLES)
    }
}

impl Default for AssetSlots {
    fn default() -> Self {
        AssetSlots {
            materials: SlotPick::root(Self::MATERIALS),
            textures: SlotPick::root(Self::TEXTURES),
            proxies: SlotPick::root(Self::PROXIES),
            toggles: SlotPick::root(Self::TOGGLES),
        }
    }
}

/// One custom dynamic variable space and its variables.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct CustomSpace {
    /// The space's name (`SpaceName`), cleaned by the standard's rule when written.
    pub name: String,
    /// The new slot its variables are added to (task 109), as a standard box's; none: [`DEFAULT_PLACEMENT_SLOT`]
    /// under the root. The space itself is on the root, so every variable finds it.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "placement"
    )]
    pub placement: Option<SlotPick>,
    /// Its variables, in the order written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<CustomVariable>,
}

/// A variable of a [`CustomSpace`]: `<space>/<name>`, holding [`CustomValue`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", from = "CustomVariableFile")]
pub struct CustomVariable {
    /// The name without the space, cleaned by the standard's rule when written.
    pub name: String,
    /// What it holds.
    pub value: CustomValue,
}

/// A [`CustomVariable`] as the file holds it. A new slot read without a path below its slot (written before task
/// 127, when the slot was named after the variable) gets the variable's name as its path.
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CustomVariableFile {
    /// The name without the space, cleaned by the standard's rule when written.
    name: String,
    /// What it holds.
    value: CustomValue,
}

impl From<CustomVariableFile> for CustomVariable {
    fn from(f: CustomVariableFile) -> Self {
        let mut value = f.value;
        if let CustomValue::NewSlot { suffix, .. } = &mut value
            && suffix_parts(suffix).is_empty()
        {
            *suffix = f.name.trim().to_owned();
        }
        CustomVariable {
            name: f.name,
            value,
        }
    }
}

/// What a custom variable holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum CustomValue {
    /// A slot of the avatar (`DynamicReferenceVariable<Slot>` on it).
    Slot { slot: SlotRef },
    /// A new empty slot (task 127: a slot picker's new slot): `suffix` below `slot`, its last part the new slot's
    /// name (coloured `color`), at a position (metres) and rotation (degrees, Euler X Y Z) in the picked slot's
    /// space: an attachment point. Before task 127 the slot was `parent` and the name the variable's.
    NewSlot {
        #[serde(default, alias = "parent")]
        slot: SlotRef,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        suffix: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<String>,
        #[serde(default)]
        position: [f32; 3],
        #[serde(default)]
        rotation: [f32; 3],
    },
    /// On / off (`DynamicValueVariable<bool>` on the root).
    Bool { value: bool },
    /// A number (`float`).
    Float { value: f32 },
    /// A whole number (`int`).
    Int { value: i32 },
    /// Text (`string`).
    Text { value: String },
    /// A colour as `#rrggbb` (`colorX`, sRGB).
    Color { value: String },
    /// A mesh's renderer (`SkinnedMeshRenderer`).
    Renderer { mesh: String },
    /// A material (`IAssetProvider<Material>`).
    Material { material: String },
}

/// A slot of the avatar a custom variable points at.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SlotRef {
    /// The avatar's root slot.
    #[default]
    Root,
    /// The standard's `Systems` slot (made when missing).
    Systems,
    /// The context menu's root.
    Menu,
    /// A proxy of the avatar setup, by its `BodyNode` name (`Head`, `LeftHand`, ...).
    Proxy { node: String },
    /// A mesh slot.
    Mesh { mesh: String },
    /// A bone slot.
    Bone { bone: String },
}

/// The new slot under the root a context's standard variables go on when the project names no other place
/// ([`AvatarStandard::placement`]).
pub const DEFAULT_PLACEMENT_SLOT: &str = "Variables";

/// What a slot picker picks (task 127; doc/ui/resonite_pages.md, the slot picker): a slot of the avatar, a path below it and the
/// colour of the slot the path ends in. Every slot of the path that is not there is made when the package is
/// written (once: pickers naming the same path share it); the last one's name gets the colour as Resonite's rich
/// text tag (`<color=purple>Name</color>`, `<color=#rrggbb>Name</color>`), the ones along the way plain names.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlotPick {
    /// The slot of the avatar (the avatar root when left out).
    #[serde(default)]
    pub slot: SlotRef,
    /// The path below it, `/` between the levels; empty: the slot itself. Read from `name` too, a new slot's
    /// name under the root before task 127.
    #[serde(default, alias = "name", skip_serializing_if = "String::is_empty")]
    pub suffix: String,
    /// The colour of the slot the path ends in: one of Resonite's names (`purple`, `hero.cyan`;
    /// [`crate::colors::NAMED_COLORS`]) or `#rrggbb`; none: a plain name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl SlotPick {
    /// A path below the avatar root.
    pub fn root(suffix: &str) -> Self {
        SlotPick {
            slot: SlotRef::Root,
            suffix: suffix.to_owned(),
            color: None,
        }
    }

    /// Whether it is the avatar root itself (the slot, no path below it).
    pub fn is_root(&self) -> bool {
        self.slot == SlotRef::Root && suffix_parts(&self.suffix).is_empty()
    }
}

/// The slot names of a picker's path (`suffix`), trimmed, empty parts dropped: `" a / b /"` is `["a", "b"]`.
pub fn suffix_parts(suffix: &str) -> Vec<&str> {
    suffix
        .split('/')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect()
}

/// A slot's name as written: `name` in Resonite's rich text colour tag, with the colour's name when `color` is one
/// Resonite knows (`<color=purple>name</color>`, task 144), as `<color=#rrggbb>name</color>` when it is a `#rrggbb`
/// colour, else `name` alone.
pub fn colored_name(name: &str, color: Option<&str>) -> String {
    if let Some(c) = color.and_then(crate::colors::named_color) {
        return format!("<color={}>{name}</color>", c.name);
    }
    match color.and_then(parse_rgb) {
        Some([r, g, b]) => format!("<color=#{r:02x}{g:02x}{b:02x}>{name}</color>"),
        None => name.to_owned(),
    }
}

/// A slot name without its rich text tags (`<color=#ff0000>Name</color>` is `Name`): how a picker's path finds a
/// slot that is there already.
pub fn plain_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(open) = rest.find('<') {
        match rest[open..].find('>') {
            Some(close) => {
                out.push_str(&rest[..open]);
                rest = &rest[open + close + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// Where a box's or custom space's variables are added while the project names no other place: a new slot
/// [`DEFAULT_PLACEMENT_SLOT`] under the root.
pub fn default_placement() -> SlotPick {
    SlotPick::root(DEFAULT_PLACEMENT_SLOT)
}

/// How a project file may hold a placement: a [`SlotPick`], before task 157 with a `type`. Only read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlacementFile {
    #[serde(default, rename = "type")]
    kind: PlacementKind,
    #[serde(default)]
    slot: SlotRef,
    /// `name`: a new slot's under the root before task 127.
    #[serde(default, alias = "name")]
    suffix: String,
    #[serde(default)]
    color: Option<String>,
}

/// The kinds of placement before task 157; only the new slot is left.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum PlacementKind {
    #[default]
    NewSlot,
    /// A slot of the avatar, or a path below it.
    Slot,
    /// Each variable on the part it points at.
    Own,
}

impl PlacementFile {
    /// The new slot it means now; none: the default.
    fn pick(self) -> Option<SlotPick> {
        let mut pick = SlotPick {
            slot: self.slot,
            suffix: self.suffix,
            color: self.color,
        };
        match self.kind {
            PlacementKind::Own => return None,
            PlacementKind::Slot if suffix_parts(&pick.suffix).is_empty() => {
                pick.suffix = DEFAULT_PLACEMENT_SLOT.to_owned();
            }
            PlacementKind::Slot | PlacementKind::NewSlot => {}
        }
        Some(pick)
    }
}

/// Reads [`AvatarStandard::placement`] ([`PlacementFile`]).
fn placements<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, SlotPick>, D::Error> {
    let map = BTreeMap::<String, PlacementFile>::deserialize(d)?;
    Ok(map
        .into_iter()
        .filter_map(|(id, p)| Some((id, p.pick()?)))
        .collect())
}

/// Reads [`CustomSpace::placement`] ([`PlacementFile`]).
fn placement<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<SlotPick>, D::Error> {
    Ok(Option::<PlacementFile>::deserialize(d)?.and_then(PlacementFile::pick))
}

/// A slot a standard variable points at (task 094: `Booper`, `MenuToggles`): a slot of the avatar, or a new slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SlotTarget {
    /// A slot of the avatar.
    Slot { slot: SlotRef },
    /// A new empty slot (task 127: a slot picker's new slot): `suffix` below `slot`, its last part the new slot's
    /// name (coloured `color`), at a position (metres) and rotation (degrees, Euler X Y Z) in the picked slot's
    /// space. Before task 127 `name` (empty: the variable's) under `parent`.
    NewSlot {
        #[serde(default, alias = "parent")]
        slot: SlotRef,
        #[serde(default, alias = "name", skip_serializing_if = "String::is_empty")]
        suffix: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<String>,
        #[serde(default)]
        position: [f32; 3],
        #[serde(default)]
        rotation: [f32; 3],
    },
}

/// Reads [`AvatarStandard::slots`]: a new slot without a path (an empty name before task 127 meant the variable's
/// name) gets the variable's name.
fn slot_targets<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, SlotTarget>, D::Error> {
    let mut map = BTreeMap::<String, SlotTarget>::deserialize(d)?;
    for (id, t) in &mut map {
        if let SlotTarget::NewSlot { suffix, .. } = t
            && suffix_parts(suffix).is_empty()
        {
            *suffix = id.clone();
        }
    }
    Ok(map)
}

/// What the package exposes as the Resonite avatar standard's dynamic variables (`Avatar/<name>` in an `Avatar`
/// space on the root; doc/resonite_avatar.md, avatar standard). Every part can be switched off; all off (or
/// `enabled` off), the package is as without the standard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct AvatarStandard {
    /// The whole standard: off, no space and no variables.
    pub enabled: bool,
    /// `Root`, `Name`, `Systems`, `Base`, `Base.Variant`.
    pub avatar: bool,
    /// Filled when the avatar is worn: `User`, `HasUser`, `Voice`, `EyeData`, `MouthData` (each off until switched
    /// on, `on`).
    pub user: bool,
    /// `Material.<name>` per material and the drivers on the renderers' material slots, `Material.<name>.Away`.
    pub materials: bool,
    /// `Renderer.<mesh>` per mesh, `Renderer.<mesh>.Enabled`, `Renderers` and `Visible`.
    pub renderers: bool,
    /// `Blendshape.<key>` per key in `blendshapeKeys`.
    pub blendshapes: bool,
    /// `Bone.<bone>` per bone.
    pub bones: bool,
    /// `BodyNode.<node>` per humanoid bone.
    pub body_nodes: bool,
    /// `Proxy.<node>` per proxy of the avatar setup.
    pub proxies: bool,
    /// `Anchor.<point>.<side>` per tool anchor of the avatar setup.
    pub anchors: bool,
    /// `SimplifiedColliderEnabled`, `RigCollidersEnabled`.
    pub colliders: bool,
    /// `VisemeAnalyzer`, `VisemeAnalyzer.Silence`, `VisemeAnalyzer.Strength`, `Volume`.
    pub voice: bool,
    /// `Menu`: the context menu's root and its colour.
    pub menu: bool,
    /// The proposals that can be written once set (task 094): `Booper`, `MenuToggles`, `Color.*`.
    pub proposals: bool,
    /// Single variables switched off, by their default name (without `Avatar/`).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub off: BTreeSet<String>,
    /// Variables that are off until switched on (`User`, `Visible`, `Renderer.<mesh>.Enabled`, ...), switched on, by
    /// their default name.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub on: BTreeSet<String>,
    /// Renames from task 087, ignored since task 093: the standard's names are fixed, that is its point. Read so
    /// older projects still open, never written.
    #[serde(skip_serializing)]
    #[schemars(skip)]
    pub names: BTreeMap<String, String>,
    /// Context (`user`, `bones`, `bodyNodes`, ... as the switches above are named) -> the new slot its
    /// variables are added to (the path's last part is its name, required); a context not listed puts them on
    /// [`DEFAULT_PLACEMENT_SLOT`] under the root.
    #[serde(
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "placements"
    )]
    pub placement: BTreeMap<String, SlotPick>,
    /// `Base`: the avatar base's name; empty = not written.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub base: String,
    /// `Base.Variant`: the base's variant; empty = not written.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub base_variant: String,
    /// Material -> the material shown while the wearer is away (`Material.<name>.Away`); unset = not written.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub away_materials: BTreeMap<String, String>,
    /// Shape key names written as `Blendshape.<key>` (a `DynamicField<float>` on the key's weight, per mesh with it).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub blendshape_keys: BTreeSet<String>,
    /// Slot variables of the proposals (`Booper`, `MenuToggles`) -> the slot they point at; unset = not written.
    #[serde(
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "slot_targets"
    )]
    pub slots: BTreeMap<String, SlotTarget>,
    /// Colour variables of the proposals (`Color.Primary`, `Color.Secondary`, `Color.Tertiary`) -> `#rrggbb`;
    /// unset or empty = not written.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, String>,
}

impl AvatarStandard {
    /// Whether it is the default (all on, every variable on the default new slot).
    pub fn is_default(&self) -> bool {
        *self == AvatarStandard::default()
    }

    /// Everything off: the package as before the standard.
    pub fn off() -> Self {
        AvatarStandard {
            enabled: false,
            ..AvatarStandard::default()
        }
    }
}

impl Default for AvatarStandard {
    fn default() -> Self {
        AvatarStandard {
            enabled: true,
            avatar: true,
            user: true,
            materials: true,
            renderers: true,
            blendshapes: true,
            bones: true,
            body_nodes: true,
            proxies: true,
            anchors: true,
            colliders: true,
            voice: true,
            menu: true,
            proposals: true,
            off: BTreeSet::new(),
            on: BTreeSet::new(),
            names: BTreeMap::new(),
            placement: BTreeMap::new(),
            base: String::new(),
            base_variant: String::new(),
            away_materials: BTreeMap::new(),
            blendshape_keys: BTreeSet::new(),
            slots: BTreeMap::new(),
            colors: BTreeMap::new(),
        }
    }
}

/// A mesh's first person setting ([`ResoniteConfig::first_person`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum FirstPerson {
    /// Hide what moves with the head in the wearer's own view, as without a setting.
    Hide,
    /// Keep it whole.
    Show,
}

impl ResoniteConfig {
    /// The default page size.
    pub const MENU_PAGE_SIZE: u32 = 8;
    /// The smallest page size that works: a back button and two entries.
    pub const MIN_MENU_PAGE_SIZE: u32 = 3;
    /// The largest the UI offers.
    pub const MAX_MENU_PAGE_SIZE: u32 = 16;

    /// The page size in use (at least [`Self::MIN_MENU_PAGE_SIZE`]).
    pub fn page_size(&self) -> usize {
        self.menu_page_size.max(Self::MIN_MENU_PAGE_SIZE) as usize
    }
}

impl Default for ResoniteConfig {
    fn default() -> Self {
        ResoniteConfig {
            shader: ResoniteShader::default(),
            material_shaders: BTreeMap::new(),
            menu_page_size: Self::MENU_PAGE_SIZE,
            avatar_protection: true,
            first_person: BTreeMap::new(),
            standard: AvatarStandard::default(),
            custom_spaces: Vec::new(),
            assets: AssetSlots::default(),
        }
    }
}

/// Resonite material shader (doc/mapping.md, materials).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ResoniteShader {
    /// `XiexeToonMaterial`.
    #[default]
    XiexeToon,
    /// `PBS_Metallic` / `PBS_DualSidedMetallic`.
    PbsMetallic,
    /// `PBS_Specular` / `PBS_DualSidedSpecular`.
    PbsSpecular,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_order_resolves_moves_and_forgets() {
        // Stored order, a hand edit with repeats and positions out of range, entries added later at the end.
        assert_eq!(ListOrder::resolve(&[], 3), [0, 1, 2]);
        assert_eq!(ListOrder::resolve(&[2, 2, 7, 0], 4), [2, 0, 1, 3]);

        let mut order = Vec::new();
        assert!(
            !ListOrder::shift(&mut order, 3, 0, false),
            "first can't go up"
        );
        assert!(
            !ListOrder::shift(&mut order, 3, 2, true),
            "last can't go down"
        );
        assert!(ListOrder::shift(&mut order, 3, 2, false));
        assert_eq!(order, [0, 2, 1]);
        assert!(ListOrder::shift(&mut order, 3, 2, false));
        assert_eq!(order, [2, 0, 1]);
        // Back to the stored order: nothing stored.
        assert!(ListOrder::shift(&mut order, 3, 2, true));
        assert!(ListOrder::shift(&mut order, 3, 2, true));
        assert!(order.is_empty());

        let mut order = vec![2, 0, 1];
        ListOrder::removed(&mut order, 0);
        assert_eq!(order, [1, 0]);
        ListOrder::removed(&mut order, 1);
        assert!(order.is_empty());

        // A copy pushed as entry 3 shows right after entry 0; after the last one, nothing is stored.
        let mut order = vec![2, 0, 1];
        ListOrder::place_after(&mut order, 4, 3, Some(0));
        assert_eq!(order, [2, 0, 3, 1]);
        let mut order = Vec::new();
        ListOrder::place_after(&mut order, 4, 3, Some(2));
        assert!(order.is_empty());
        ListOrder::place_after(&mut order, 4, 3, Some(0));
        assert_eq!(order, [0, 3, 1, 2]);
    }

    #[test]
    fn list_order_is_left_out_of_the_file_until_used() {
        let mut c = AvatarConfig::default();
        assert!(!c.to_json().contains("listOrder"));
        // An avatar.json from before the list order loads, and the order round-trips.
        assert_eq!(
            AvatarConfig::from_json(r#"{"formatVersion": 1}"#).unwrap(),
            c
        );
        c.list_order.chains = vec![1, 0];
        let json = c.to_json();
        assert!(json.contains("listOrder"));
        assert_eq!(AvatarConfig::from_json(&json).unwrap(), c);
    }

    #[test]
    fn a_shape_key_default_value_is_left_out_when_0() {
        let mut c = AvatarConfig::default();
        c.shape_keys.push(ShapeKeyConfig {
            bake: false,
            mesh: "Body".into(),
            key: "Smile".into(),
            purpose: ShapeKeyPurpose::Unassigned,
            default_value: 0.0,
        });
        assert!(!c.to_json().contains("defaultValue"));
        // A key from before the default value loads at 0.
        let old = r#"{"formatVersion": 1, "shapeKeys": [
            {"mesh": "Body", "key": "Smile", "purpose": {"type": "unassigned"}}]}"#;
        assert_eq!(AvatarConfig::from_json(old).unwrap(), c);
        c.shape_keys[0].default_value = 0.5;
        let json = c.to_json();
        assert!(json.contains("\"defaultValue\": 0.5"));
        assert_eq!(AvatarConfig::from_json(&json).unwrap(), c);
    }

    /// Task 086: Bake is left out of the file when off; a key is baked at its value only while it is not used
    /// (a purpose, or moved by a toggle or cycler), and a baked key gets no load weight in the outputs.
    #[test]
    fn a_shape_key_is_baked_only_while_not_used() {
        let mut c = AvatarConfig::default();
        let key = |key: &str, purpose| ShapeKeyConfig {
            mesh: "Body".into(),
            key: key.into(),
            purpose,
            default_value: 0.5,
            bake: true,
        };
        c.shape_keys = vec![
            key("Smile", ShapeKeyPurpose::Unassigned),
            key("Frown", ShapeKeyPurpose::Ignored),
            key("Shirt_off", ShapeKeyPurpose::Toggle),
            key("A", ShapeKeyPurpose::Viseme { viseme: Viseme::Aa }),
        ];
        let json = c.to_json();
        assert_eq!(json.matches("\"bake\": true").count(), 4);
        assert_eq!(AvatarConfig::from_json(&json).unwrap(), c);
        let baked: Vec<String> = c.baked_keys().into_iter().map(|b| b.key).collect();
        assert_eq!(baked, ["Smile", "Frown"]);
        assert_eq!(c.baked_keys()[0].value, 0.5);
        // a toggle (or cycler option) that moves Frown: used, not baked
        c.make_key_toggle("Body", "Frown", None);
        assert!(!c.bakes_key("Body", "Frown"));
        assert!(c.bakes_key("Body", "Smile"));
        // no load weight for a baked key; Frown (used) keeps its own
        let weights = c.baked(Platform::Resonite, None).shape_keys;
        assert!(!weights.contains_key(&("Body".into(), "Smile".into())));
        c.shape_keys[0].bake = false;
        let json = c.to_json();
        assert_eq!(json.matches("\"bake\"").count(), 3, "left out when off");
        assert_eq!(
            c.baked(Platform::Resonite, None).shape_keys[&("Body".into(), "Smile".into())],
            0.5
        );
    }

    /// Each tangent mode's slopes (task 116): Linear the segments', Auto across the neighbours, Clamped Auto flat
    /// at an extremum and limited, Free the stored ones (shared while not broken), Constant infinite.
    #[test]
    fn curve_slopes_per_tangent_mode() {
        let mut c = PbCurve::of(&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.5)]);
        assert_eq!(c.slopes(0), (2.0, 2.0), "an end key takes its one segment");
        assert_eq!(c.slopes(1), (2.0, -1.0));
        assert_eq!(c.slopes(2), (-1.0, -1.0));
        c.keys[1].left = TangentMode::Auto;
        assert_eq!(c.slopes(1), (0.5, 0.5), "not broken: Auto on both sides");
        c.keys[1].left = TangentMode::ClampedAuto;
        assert_eq!(c.slopes(1), (0.0, 0.0), "a highest point is flat");
        c.keys[0] = CurveKey::clamped_auto(0.0, 0.0);
        assert_eq!(c.slopes(0), (0.0, 0.0), "an end key is flat");
        // limited to 3 times the flatter segment
        let mut steep = PbCurve::of(&[(0.0, 0.0), (0.5, 0.05), (0.6, 1.0)]);
        steep.keys[1] = CurveKey::clamped_auto(0.5, 0.05);
        let (m, _) = steep.slopes(1);
        assert!((m - 0.3).abs() < 1e-5, "{m}");
        c.keys[1] = CurveKey {
            left: TangentMode::Free,
            in_slope: 0.25,
            out_slope: 9.0,
            ..CurveKey::new(0.5, 1.0)
        };
        assert_eq!(c.slopes(1), (0.25, 0.25), "not broken: one slope");
        c.keys[1].broken = true;
        c.keys[1].right = TangentMode::Constant;
        assert_eq!(c.slopes(1), (0.25, f32::INFINITY));
        c.keys[1].right = TangentMode::Linear;
        assert_eq!(c.slopes(1), (0.25, -1.0));
        // old JSON (time and value only) still reads, and writes the same
        let old: PbCurve = serde_json::from_str(r#"{"keys":[{"time":0.0,"value":1.0}]}"#).unwrap();
        assert_eq!(old, PbCurve::of(&[(0.0, 1.0)]));
        assert_eq!(
            serde_json::to_string(&old).unwrap(),
            r#"{"keys":[{"time":0.0,"value":1.0}]}"#
        );
    }

    /// Between keys: straight lines (Linear), a cubic from the tangents, a step for Constant; Clamped Auto does not
    /// overshoot.
    #[test]
    fn curve_eval_hermite_constant_and_clamped() {
        let line = PbCurve::of(&[(0.0, 1.0), (0.5, 0.5), (1.0, 0.25)]);
        assert_eq!(line.eval(0.75), 0.375);
        assert_eq!(line.eval(-1.0), 1.0);
        assert_eq!(line.eval(2.0), 0.25);
        // flat ends: smoothstep
        let mut ease = PbCurve::of(&[(0.0, 0.0), (1.0, 1.0)]);
        ease.keys = vec![
            CurveKey::clamped_auto(0.0, 0.0),
            CurveKey::clamped_auto(1.0, 1.0),
        ];
        assert_eq!(ease.eval(0.5), 0.5);
        assert!((ease.eval(0.25) - 0.15625).abs() < 1e-6);
        // free slopes: 2 at the start, 0 at the end gives 2t - t^2
        ease.keys[0] = CurveKey {
            left: TangentMode::Free,
            right: TangentMode::Free,
            in_slope: 2.0,
            out_slope: 2.0,
            ..CurveKey::new(0.0, 0.0)
        };
        assert!((ease.eval(0.5) - 0.75).abs() < 1e-6);
        // constant: holds the left key's value up to the next key
        let mut step = PbCurve::of(&[(0.0, 0.2), (0.5, 0.8), (1.0, 0.4)]);
        step.keys[0].right = TangentMode::Constant;
        step.keys[0].broken = true;
        assert_eq!(step.eval(0.499), 0.2);
        assert_eq!(step.eval(0.5), 0.8);
        assert!(
            (step.eval(0.75) - 0.6).abs() < 1e-6,
            "the next segment is a line"
        );
        step.keys[2].left = TangentMode::Constant;
        step.keys[2].broken = true;
        assert_eq!(step.eval(0.9), 0.8);
        // clamped auto stays within each segment's two values
        let mut c = PbCurve::of(&[(0.0, 0.0), (0.1, 0.9), (0.5, 1.0), (0.6, 0.0), (1.0, 0.1)]);
        for k in &mut c.keys {
            k.left = TangentMode::ClampedAuto;
            k.right = TangentMode::ClampedAuto;
        }
        for w in c.keys.windows(2) {
            let (lo, hi) = (w[0].value.min(w[1].value), w[0].value.max(w[1].value));
            for s in 0..=50 {
                let t = w[0].time + (w[1].time - w[0].time) * s as f32 / 50.0;
                let v = c.eval(t);
                assert!(
                    v >= lo - 1e-5 && v <= hi + 1e-5,
                    "{t}: {v} outside {lo}..{hi}"
                );
            }
        }
    }
}
