//! The hook the config pages show the avatar in the world through (task 132; doc/ui/bones.md, in-game values, Take
//! and Send; doc/ui/meshes.md, the in-game state). The pages know only this trait and core's types: the live link
//! (`views/link/inline.rs`) implements it and draws the in-game values, Take / Send and their boxes, with its own
//! strings. Without the link the pages get no hook and show nothing of it (doc/resonite_link.md, removing the link).
//!
//! Every method draws at the place the page calls it and does nothing while no avatar is picked and compared.

use avipack_core::config::{ColliderSphere, DynamicBoneBone, DynamicBoneSettings};
use avipack_i18n::Localizer;
use eframe::egui;

/// A value the page shows, handed over after its field: the hook draws the in-game value next to it and writes the
/// in-game value into it when the user clicks that.
pub enum Field<'a> {
    Num(&'a mut f32),
    Bool(&'a mut bool),
    Xyz(&'a mut [f32; 3]),
}

/// A chain the world has and the project not, that the user takes into the project.
pub struct NewChain {
    /// Its root bone.
    pub root: String,
    /// The bones it lists below the root (the others under the root are left out).
    pub bones: Vec<String>,
    /// Its Resonite values.
    pub settings: DynamicBoneSettings,
    /// The project's chain (its index) with these bones, when there is one: taken into, not added again (task 135).
    pub into: Option<usize>,
}

/// A project chain with the bones of a chain only in the game (task 135): Take goes into it.
pub struct Existing {
    /// Its index in the page's chain list.
    pub index: usize,
    /// Its Resonite values now.
    pub settings: DynamicBoneSettings,
    /// Its bones below the root with the values the page shows.
    pub bones: Vec<(String, DynamicBoneBone)>,
}

/// What the top of the Bones page asked for.
#[derive(Default)]
pub struct BarActions {
    pub take_all: bool,
}

/// A project chain as the hook sees it: the root bones of the Resonite chains it gives (one, or one per child) and
/// each of its bones with the values the page shows (stored or worked out).
pub struct ChainRef<'a> {
    pub roots: &'a [String],
    pub bones: &'a [(String, DynamicBoneBone)],
}

/// A project collider as the hook sees it (task 167): its Resonite spheres as the page has them, its own or worked out.
pub struct ColliderRef<'a> {
    pub name: &'a str,
    pub bone: &'a str,
    pub spheres: &'a [ColliderSphere],
    /// A chain names it; else it is in no package.
    pub used: bool,
}

/// A collider only the world has, that the user takes into the project.
pub struct NewCollider {
    /// The name it has in the world; the page makes it unique.
    pub name: String,
    pub bone: String,
    pub sphere: ColliderSphere,
    /// The root bones of the world's chains that name it.
    pub chains: Vec<String>,
}

pub trait InGame {
    /// Whether in-game values are shown now: connected, an avatar picked and compared.
    fn active(&self) -> bool;

    /// Changes whenever what it draws does (another read or comparison).
    fn version(&self) -> u64;

    // --- the Bones page (dynamic bones)

    /// The top of the Bones page: Take all (greyed unless `can_take`), Send all, Refresh, and the box of a Send
    /// all.
    fn bones_bar(&self, ui: &mut egui::Ui, i18n: &Localizer, can_take: bool) -> BarActions;

    /// A chain's Take and Send (under its title) and the box of its Send. `differs`: Take would change something.
    /// True when Take was clicked.
    fn chain_bar(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        chain: &ChainRef<'_>,
        differs: bool,
    ) -> bool;

    /// The chain the values drawn next belong to (until the next call).
    fn begin_chain(&self, roots: &[String]);

    /// After a chain value's field: `field` is core's name of it (`inertia`, `gravity`, …, as in the config file).
    fn value(&self, ui: &mut egui::Ui, i18n: &Localizer, field: &str, value: Field<'_>);

    /// After a per bone field: its radius modifier (`Field::Num`) or collide (`Field::Bool`).
    fn bone_value(&self, ui: &mut egui::Ui, i18n: &Localizer, bone: &str, value: Field<'_>);

    /// Takes every in-game value of the chain into `d` (its per bone values into `d.bones`); true when something
    /// changed.
    fn take(&self, chain: &ChainRef<'_>, d: &mut DynamicBoneSettings) -> bool;

    /// Whether [`InGame::take`] would change something.
    fn differs(&self, chain: &ChainRef<'_>, d: &DynamicBoneSettings) -> bool;

    /// The group "Only in the game" at the end of the chain list: the chains the world has and the project not.
    /// `has_bone` says which bones the model has; `existing` finds the project's chain with a root and these bones
    /// below it. Returns a chain to add (or, with `into`, to take into) when Take was clicked.
    fn only_in_game(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        has_bone: &dyn Fn(&str) -> bool,
        existing: &dyn Fn(&str, &[String]) -> Option<Existing>,
    ) -> Option<NewChain>;

    // --- the Bones page (colliders, task 167)

    /// The collider picked on the page, before the bars are drawn: its box is under it, any other's at the top.
    fn begin_collider(&self, name: &str);

    /// Under the chains' bar: Take all and Send all for the colliders, while there are any on either side. True when
    /// Take all was clicked.
    fn colliders_bar(&self, ui: &mut egui::Ui, i18n: &Localizer, can_take: bool) -> bool;

    /// A collider's Take and Send, its state and the box of its Send. `table`: its spheres are shown with their
    /// values below; else what differs is listed here. True when Take was clicked.
    fn collider_bar(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        collider: &ColliderRef<'_>,
        table: bool,
    ) -> bool;

    /// After the radius (`Field::Num`) or the offset (`Field::Xyz`) of sphere `sphere` of the collider.
    fn sphere_value(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        collider: &str,
        sphere: usize,
        value: Field<'_>,
    );

    /// Takes the in-game radius and offset of each of the collider's spheres into `spheres` (as many as it has);
    /// true when something changed.
    fn take_collider(&self, collider: &ColliderRef<'_>, spheres: &mut [ColliderSphere]) -> bool;

    /// Whether [`InGame::take_collider`] would change something.
    fn collider_differs(&self, collider: &ColliderRef<'_>) -> bool;

    /// The group "Colliders only in the game" at the end of the collider list. `existing` names the project's
    /// collider that is the same sphere on the same bone. Returns one to add when Take was clicked.
    fn colliders_only_in_game(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        has_bone: &dyn Fn(&str) -> bool,
        existing: &dyn Fn(&str, &ColliderSphere) -> Option<String>,
    ) -> Option<NewCollider>;

    // --- Meshes & variants (read only)

    /// After a mesh's name: a marker when its materials differ (the details on hover). `variant`: the table's
    /// (`None`: the Base); only the compared variant's table shows anything.
    fn mesh_marker(&self, ui: &mut egui::Ui, i18n: &Localizer, variant: Option<&str>, mesh: &str);

    /// After a mesh's On / Off: whether the world has it, when that differs.
    fn mesh_on(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        variant: Option<&str>,
        mesh: &str,
        on: bool,
    );

    /// After a mesh's Visible / Hidden: whether it shows in the world, when that differs.
    fn mesh_visible(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        variant: Option<&str>,
        mesh: &str,
        hidden: bool,
    );

    /// Under the meshes table: the counts and how well the meshes matched (task 135).
    fn meshes_summary(&self, ui: &mut egui::Ui, i18n: &Localizer, variant: Option<&str>);

    /// Under the meshes table: the meshes only the world has.
    fn meshes_only_in_game(&self, ui: &mut egui::Ui, i18n: &Localizer, variant: Option<&str>);
}
