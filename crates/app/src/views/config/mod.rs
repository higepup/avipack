//! The Avatar setup editors (doc/ui/shell.md, config and design): every field of `avatar.json`, one part per entry of
//! the setup list on the left ([`crate::state::SetupTab`]).
//!
//! Each frame the view edits a copy of the config; when the copy differs it goes back through
//! [`AppState::set_config`], which saves `avatar.json`. Choices (meshes, shape keys, bones, materials, texture
//! sets) come from the derived data; a name in the config that the model no longer has stays selected and is
//! marked as missing, so nothing the user set is dropped silently.
//!
//! What only one platform uses is shown only while the project is built for it ([`Ctx::targets`], doc/ui/shell.md,
//! config): the Resonite part, slider steps and face tracking for Resonite; UV tile discard and saved parameters for
//! Unity (visemes and eyelids are used by both). Platform-specific settings sit in their own column per platform.

mod collider_gizmo;
mod colour;
mod curve_editor;
mod custom_spaces;
pub(super) mod in_game;
mod labels;
mod list_edit;
pub(crate) mod marks;
mod material_preview;
mod menu_tree;
mod mesh_preview;
mod physbone_preview;
mod physbones;
mod quick_toggle;
mod resonite;
mod resonite_assets;
mod shape_keys;
mod slot_preview;
mod sort;
#[cfg(test)]
pub(crate) use collider_gizmo::Handle as ColliderHandle;
#[cfg(test)]
pub(crate) use slot_preview::Handle;
pub(super) mod texture_menu;
mod texture_sizes;
pub(super) mod textures;
mod toggle_preview;
mod toggles;
pub(super) mod variants;

use crate::widgets::HintExt as _;
use std::cell::{Cell, OnceCell};
use std::collections::HashMap;
use std::sync::Arc;

use avipack_core::config::{AvatarConfig, Platform, Targets};
use avipack_core::derived::{DerivedData, ModelData};
use avipack_core::model::wireframe::ModelWireframe;
use avipack_i18n::{FluentArgs, Localizer};
use eframe::egui::{self, RichText};

use super::{View, page, platform_key};
use crate::state::{AppState, SetupTab};
use crate::theme::{self, Metrics, Palette};
use crate::thumbnails::{Texture, Thumbnails};
use crate::widgets::{self, Dropdown, MenuEntry, Rows, SegItem, SegToggle};

/// View-local state: what is selected in the lists and what is typed but not applied yet.
#[derive(Default)]
pub struct ConfigView {
    variants: variants::State,
    shape_keys: shape_keys::State,
    toggles: toggles::State,
    physbones: physbones::State,
    textures: textures::State,
    resonite: resonite::State,
    version: super::Version,
    /// A badge was clicked: the row it goes to ([`marks`]).
    jump: Option<marks::Jump>,
    /// The list's width was dragged and is not saved yet (saved once the button is let go).
    width_unsaved: bool,
}

#[cfg(test)]
impl ConfigView {
    /// The toggle preview as last drawn (task 103): its vertices on the screen.
    pub fn toggle_preview_mesh(&self) -> Vec<egui::Pos2> {
        self.toggles.preview_mesh()
    }

    /// The triangles of the mesh preview's picked mesh, as it shows them now (task 079).
    pub fn mesh_preview_triangles(&self) -> usize {
        self.variants.preview_triangles()
    }

    /// The triangles of the meshes the mesh preview's whole avatar keeps (doc/ui/previews.md, previews leave Off meshes out).
    pub fn mesh_preview_kept_triangles(&self) -> usize {
        self.variants.preview_kept_triangles()
    }

    /// The new slot placement's handles as last drawn (task 094), when its window is open.
    pub fn placement_handles(&self) -> Vec<(slot_preview::Handle, egui::Pos2)> {
        self.resonite.placement_handles()
    }

    /// Opens the lists that start closed: the shape keys' groups, the unused texture files (task 154).
    pub fn open_lists(&mut self, config: &AvatarConfig) {
        self.shape_keys.open_all(config);
        self.textures.open_unused();
    }

    /// Opens these parts of the Avatar Standards page and closes the others (task 154).
    pub fn open_standards(&mut self, parts: &[avipack_core::resonite::standard::Context]) {
        self.resonite.open_parts(parts);
    }

    /// The PhysBones preview's lines: bones, highlighted, colliders (task 081).
    pub fn physbone_preview_edges(&self) -> [usize; 3] {
        self.physbones.preview_edges()
    }

    /// The Bones preview's other colliders' and bone radius's lines (task 119).
    pub fn physbone_preview_extra_edges(&self) -> [usize; 2] {
        self.physbones.preview_extra_edges()
    }

    /// The Bones preview's collider handles as last drawn: config index, handle, place (task 119).
    pub fn physbone_collider_handles(&self) -> Vec<(usize, collider_gizmo::Handle, egui::Pos2)> {
        self.physbones.preview_collider_handles()
    }

    /// The Bones preview's weight-painted lines per step (task 114).
    pub fn physbone_preview_weights(&self) -> Vec<usize> {
        self.physbones.preview_weights()
    }

    /// The Bones preview's simulated bone places (task 115), while a Resonite chain is simulated.
    pub fn physbone_preview_simulated(&self) -> Option<Vec<[f32; 3]>> {
        self.physbones.preview_simulated()
    }

    /// The Bones preview model's first point where it is drawn (task 117: it moves while a dance plays).
    pub fn physbone_preview_first_point(&self) -> Option<[f32; 3]> {
        self.physbones.preview_first_point()
    }
}

/// What the editors read: translations, look, derived data.
pub(super) struct Ctx<'a> {
    pub i18n: &'a Localizer,
    pub palette: Arc<Palette>,
    pub metrics: Arc<Metrics>,
    pub derived: Option<&'a DerivedData>,
    pub thumbs: &'a Thumbnails,
    /// The platforms the project is built for; editors for the others are hidden.
    pub targets: Targets,
    /// The config as at the start of the frame: what is Off in Meshes & variants, whose shape keys, toggles,
    /// materials and PhysBones the other parts hide (task 072, [`Self::mesh_off`]).
    pub setup: &'a AvatarConfig,
    /// Goes up when the derived data changes ([`AppState::revision`]), for caches.
    pub revision: u64,
    /// Changes with everything a page shows of the project ([`super::Version`], the avatar in the world too): what a
    /// long list's rows and a page's cached data are made for.
    pub version: u64,
    /// See [`Self::child_bones`].
    pub children: OnceCell<HashMap<&'a str, Vec<usize>>>,
    /// The project's display name.
    pub project_name: String,
    /// The previews' wireframes (task 049, task 062, task 081); only read for the Textures, Meshes & variants,
    /// Toggles (task 103), PhysBones and Avatar Standards (task 094: a new slot's placement) parts, none
    /// while the cache has none. Without the meshes that are Off (doc/ui/previews.md, previews leave Off meshes out).
    pub wireframe: Option<Arc<ModelWireframe>>,
    /// The same with every mesh, Off ones included: the mesh preview shows a picked Off mesh on its own.
    pub all_meshes: Option<Arc<ModelWireframe>>,
    /// Whether the inputs can be read now (a "Read files again" button's state).
    pub read: crate::views::ReadFiles,
    /// Set by such a button: the view starts reading the inputs after drawing.
    pub read_clicked: std::cell::Cell<bool>,
    /// Set by a mesh's toggle icon (task 096): after drawing, the Toggles page opens with this toggle picked.
    pub open_toggle: std::cell::Cell<Option<usize>>,
    /// The width of a [`split`]'s list (task 100): from the settings, changed by dragging its edge.
    pub list_width: std::cell::Cell<f32>,
    /// The avatar in the world (task 132): the live link's hook, none without it.
    pub in_game: Option<&'a dyn in_game::InGame>,
    /// The page shown, its marked rows and the jump to one (task 160, [`marks`]).
    pub tab: SetupTab,
    pub marks: Arc<marks::Marks>,
    pub jump: Option<&'a marks::Jump>,
    /// The entry the toggle editor shows, for its actions' marks.
    pub editing: Cell<Option<avipack_core::setup_check::Entry>>,
}

impl Ctx<'_> {
    pub fn tr(&self, key: &str) -> String {
        self.i18n.tr(key)
    }

    pub fn tr_args(&self, key: &str, args: &[(&str, String)]) -> String {
        let mut a = FluentArgs::new();
        for (k, v) in args {
            a.set(*k, v.clone());
        }
        self.i18n.tr_args(key, &a)
    }

    /// A string with a `$count` that picks its plural form (`[one]` matches only a number, not the text "1").
    pub fn tr_count(&self, key: &str, count: usize) -> String {
        let mut a = FluentArgs::new();
        a.set("count", count);
        self.i18n.tr_args(key, &a)
    }

    pub fn model(&self) -> Option<&ModelData> {
        self.derived.and_then(|d| d.model.as_ref())
    }

    /// The bones right below `bone` by their place in the armature, in its order. Found once per frame for all of
    /// them: the PhysBones lists ask for every chain.
    pub fn child_bones(&self, bone: &str) -> &[usize] {
        let children = self.children.get_or_init(|| {
            let mut out: HashMap<&str, Vec<usize>> = HashMap::new();
            let arm = self
                .derived
                .and_then(|d| d.model.as_ref()?.armature.as_ref());
            for (i, b) in arm.iter().flat_map(|a| a.bones.iter().enumerate()) {
                if let Some(p) = &b.parent {
                    out.entry(p).or_default().push(i);
                }
            }
            out
        });
        children.get(bone).map_or(&[], Vec::as_slice)
    }

    /// Changes whenever the meshes that are Off do: part of the previews' content keys, as their faint model and
    /// whole avatar leave those meshes out (doc/ui/previews.md, previews leave Off meshes out).
    pub fn off_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.setup.excluded_meshes.hash(&mut h);
        h.finish()
    }

    /// Exported mesh names, in model order.
    pub fn mesh_names(&self) -> Vec<String> {
        self.model()
            .map(|m| m.meshes.iter().map(|m| m.name.clone()).collect())
            .unwrap_or_default()
    }

    pub fn material_names(&self) -> Vec<String> {
        self.model()
            .map(|m| m.materials.iter().map(|m| m.name.clone()).collect())
            .unwrap_or_default()
    }

    pub fn bone_names(&self) -> Vec<String> {
        self.model()
            .and_then(|m| m.armature.as_ref())
            .map(|a| a.bones.iter().map(|b| b.name.clone()).collect())
            .unwrap_or_default()
    }

    /// Whether a mesh or mesh copy is Off in Meshes & variants (or a copy of one that is): what only belongs to it
    /// is hidden in the other parts, its settings kept (task 072, doc/ui/meshes.md, config).
    pub fn mesh_off(&self, mesh: &str) -> bool {
        self.setup.mesh_excluded(mesh)
    }

    /// Whether a material is only used by meshes that are Off ([`AvatarConfig::material_excluded`]).
    pub fn material_off(&self, material: &str) -> bool {
        self.model()
            .is_some_and(|m| self.setup.material_excluded(m, material))
    }

    /// Whether a PhysBone chain only moves meshes that are Off ([`AvatarConfig::chain_excluded`]).
    pub fn chain_off(&self, root_bone: &str) -> bool {
        self.derived
            .is_some_and(|d| self.setup.chain_excluded(d, root_bone))
    }

    /// Material names of the model, without those only meshes that are Off use.
    pub fn shown_material_names(&self) -> Vec<String> {
        let mut names = self.material_names();
        names.retain(|m| !self.material_off(m));
        names
    }

    /// A muted "n entries hidden" and an ⓘ, the reason (they belong to meshes that are Off) on hover; nothing for
    /// none.
    pub fn hidden_note(&self, ui: &mut egui::Ui, count: usize) {
        if count > 0 {
            // "51 entries hidden ⓘ", the reason on hover (task 073)
            ui.horizontal(|ui| {
                let hint = self.tr("config-hidden-off-meshes-hint");
                self.muted(ui, self.tr_count("config-hidden-off-meshes", count))
                    .on_hover_hint(&hint);
                widgets::tip(ui, hint);
            });
        }
    }

    /// "3 archived ⓘ": entries that act on what is no longer in the model (task 107), the reason on hover.
    pub fn archived_note(&self, ui: &mut egui::Ui, count: usize) {
        if count > 0 {
            ui.horizontal(|ui| {
                let hint = self.tr("config-archived-hint");
                self.muted(ui, self.tr_count("config-archived", count))
                    .on_hover_hint(&hint);
                widgets::tip(ui, hint);
            });
        }
    }

    /// Shape keys of a mesh (separators left out).
    pub fn shape_key_names(&self, mesh: &str) -> Vec<String> {
        self.model()
            .and_then(|m| m.meshes.iter().find(|m| m.name == mesh))
            .map(|m| {
                m.shape_keys
                    .iter()
                    .filter(|k| !k.separator)
                    .map(|k| k.name.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The additional model a mesh comes from (task 043): its file name and, when the mesh was renamed, its name
    /// there. None for a mesh of the main model.
    pub fn mesh_source(&self, mesh: &str) -> Option<(String, Option<String>)> {
        let d = self.derived?;
        let (m, name) = avipack_core::model::additional::source_of(&d.additional_models, mesh)?;
        Some((
            avipack_core::model::additional::label(&m.path),
            (name != mesh).then(|| name.to_owned()),
        ))
    }

    /// Triangles of a mesh of the model (without modifiers).
    pub fn triangles(&self, mesh: &str) -> u32 {
        self.model()
            .and_then(|m| m.meshes.iter().find(|m| m.name == mesh))
            .map_or(0, |m| m.triangles)
    }

    /// A texture thumbnail (see [`crate::thumbnails`]) that senses clicks (focusable), for a texture menu
    /// ([`texture_menu::attach`]) on a right-click; a left-click opens it large in the lightbox (task 074). The file as
    /// it is; [`Self::texture_target`] shows what an engine gets.
    pub fn thumbnail_target(&self, ui: &mut egui::Ui, path: &str) -> egui::Response {
        self.texture_target(ui, &Texture::File(path.into()), path)
    }

    /// [`Self::thumbnail_target`] of `texture`, whose role is the one of the source file `path`.
    pub fn texture_target(
        &self,
        ui: &mut egui::Ui,
        texture: &Texture,
        path: &str,
    ) -> egui::Response {
        crate::thumbnails::show_target(
            ui,
            self.thumbs,
            texture,
            self.metrics.thumbnail_size,
            &self.palette,
            self.i18n,
            || texture_role_label(self.i18n, self.derived, path),
        )
    }

    /// Whether the project is built for Unity.
    pub fn unity(&self) -> bool {
        self.targets.has(Platform::Unity)
    }

    /// Whether the project is built for Resonite.
    pub fn resonite(&self) -> bool {
        self.targets.has(Platform::Resonite)
    }

    /// A muted label (the left column of a label / value grid).
    pub fn label(&self, ui: &mut egui::Ui, key: &str) -> egui::Response {
        ui.label(RichText::new(self.tr(key)).color(self.palette.muted))
    }

    /// Muted text.
    pub fn muted(&self, ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
        ui.label(RichText::new(text.into()).color(self.palette.muted))
    }

    /// The gap between sections.
    pub fn gap(&self, ui: &mut egui::Ui) {
        widgets::gap(ui);
    }
}

impl View for ConfigView {
    fn scrolls_itself(&self, state: &AppState) -> bool {
        // the live link's page is not this view's
        state.setup_tab != SetupTab::Link
    }

    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        self.show(ui, state, None);
    }
}

impl ConfigView {
    /// The view, with the live link's hook when there is one (task 132; `Views::show`).
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        in_game: Option<&dyn in_game::InGame>,
    ) {
        // The live link's page is its own view (the link folder of the views).
        if state.setup_tab == SetupTab::Link {
            return;
        }
        // The previews' wireframes, read only where they are shown; the meshes that are Off left out.
        let (wireframe, all_meshes) = if matches!(
            state.setup_tab,
            SetupTab::Textures
                | SetupTab::Variants
                | SetupTab::Toggles
                | SetupTab::PhysBones
                | SetupTab::Resonite(crate::state::ResonitePage::Standards)
        ) {
            (state.shown_wireframe(), state.model_wireframe())
        } else {
            (None, None)
        };
        let Some(open) = &state.project else {
            return;
        };
        let p = theme::palette(ui);
        if let Some(e) = &open.config_error {
            let mut args = FluentArgs::new();
            args.set("detail", e.clone());
            ui.colored_label(p.error, state.i18n.tr_args("config-error-read", &args));
            let can_reset = open.derived.is_some();
            if widgets::button_enabled(ui, can_reset, state.i18n.tr("config-reset-broken"))
                .clicked()
            {
                state.fill_config_from_defaults();
            }
            return;
        }
        let Some(original) = open.config.clone() else {
            crate::views::not_read(ui, state);
            return;
        };
        let mut config = original.clone();
        let tab = state.setup_tab;
        let read;
        let open_toggle;
        let metrics = theme::metrics(ui.ctx());
        // the list's width per project and page (task 105)
        let project_id = open.project.id().as_str().to_owned();
        let list_width = state
            .settings
            .list_width(&project_id, tab.key())
            .unwrap_or(metrics.list_width);
        let new_width;
        let marks = state.marks();
        // a badge was clicked: its row is unfolded and picked, then drawn, scrolled to and highlighted
        if let Some((_, place)) = state.jump.take_if(|(t, _)| *t == tab) {
            self.reveal_mark(&original, open.derived.as_ref(), &place);
            self.jump = Some(marks::Jump::new(ui.ctx(), tab, place));
        }
        let mut version = self.version.of(state, &original);
        {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut h = DefaultHasher::new();
            (version, marks.number).hash(&mut h);
            version = h.finish();
        }
        if let Some(hook) = in_game {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut h = DefaultHasher::new();
            (version, hook.version()).hash(&mut h);
            version = h.finish();
        }
        {
            let c = Ctx {
                i18n: &state.i18n,
                palette: p.clone(),
                metrics: theme::metrics(ui.ctx()),
                derived: open.derived.as_ref(),
                thumbs: &state.thumbnails,
                targets: original.targets,
                setup: &original,
                revision: state.revision,
                version,
                children: Default::default(),
                project_name: open.project.info().name.clone(),
                wireframe,
                all_meshes,
                read: crate::views::ReadFiles::of(state),
                read_clicked: Default::default(),
                open_toggle: Default::default(),
                list_width: std::cell::Cell::new(list_width),
                in_game,
                tab,
                marks,
                jump: self.jump.as_ref(),
                editing: Default::default(),
            };
            let busy = state.job.is_some();
            ui.add_enabled_ui(!busy, |ui| marks::top_lines(ui, &c, &mut config));
            ui.add_enabled_ui(!busy, |ui| match tab {
                SetupTab::Variants => self.variants.ui(ui, &c, &mut config),
                SetupTab::ShapeKeys => page::scroll(ui, "shape-keys", |ui| {
                    self.shape_keys.ui(ui, &c, &mut config)
                }),
                SetupTab::Toggles => self.toggles.ui(ui, &c, &mut config),
                SetupTab::PhysBones => self.physbones.ui(ui, &c, &mut config),
                SetupTab::Textures => self.textures.ui(ui, &c, &mut config),
                SetupTab::Resonite(p) => page::scroll(ui, SetupTab::Resonite(p).key(), |ui| {
                    self.resonite.ui(ui, &c, &mut config, p)
                }),
                SetupTab::Link => {}
            });
            read = c.read_clicked.get();
            open_toggle = c.open_toggle.get();
            new_width = c.list_width.get();
        }
        if let Some(j) = &mut self.jump
            && !j.goes_on(ui.ctx())
        {
            self.jump = None;
        }
        // The Base's "Made for" is the project's targets: switched through the state (it saves and marks inputs).
        let wanted = config.targets;
        config.targets = original.targets;
        // A drag to paint over choices (doc/ui/shell.md, tables) is saved once, when the button is let go.
        if widgets::painting(ui.ctx()) {
            state.hold_config(config);
        } else {
            state.set_config(config);
        }
        for platform in Platform::ALL {
            if wanted.has(platform) != original.targets.has(platform) {
                state.set_target(platform, wanted.has(platform));
            }
        }
        if new_width != list_width {
            let width = (new_width != metrics.list_width).then_some(new_width);
            state.settings.set_list_width(&project_id, tab.key(), width);
            self.width_unsaved = true;
        }
        if self.width_unsaved && !ui.input(|i| i.pointer.any_down()) {
            self.width_unsaved = false;
            state.save_settings();
        }
        if let Some(i) = open_toggle {
            state.setup_tab = SetupTab::Toggles;
            if let Some(config) = state.project.as_ref().and_then(|o| o.config.as_ref()) {
                self.toggles.reveal(config, i);
            }
        }
        if read {
            state.start_derive(Some(ui.ctx().clone()));
        }
    }
}

impl ConfigView {
    /// Opens what a marked row is folded in and picks it, where its page has a pick.
    fn reveal_mark(
        &mut self,
        config: &AvatarConfig,
        derived: Option<&DerivedData>,
        place: &marks::Place,
    ) {
        use marks::Place;
        let model = derived.and_then(|d| d.model.as_ref());
        match place {
            Place::Toggle(entry) => self.toggles.reveal_mark(config, model, *entry),
            Place::ShapeKey { mesh, key } => self.shape_keys.reveal_mark(model, mesh, key),
            Place::Mesh(mesh) => self.variants.reveal_mark(mesh),
            Place::Material(_) | Place::Set(_) | Place::File(_) => self.textures.reveal_mark(place),
            Place::Chain(_) | Place::Collider(_) => self.physbones.reveal_mark(place),
            Place::Top(_) | Place::Asset(_) => {}
        }
    }
}

/// The translated role the derived data gives the texture file `path` (in a texture set or as a loose file), for
/// the lightbox.
pub(super) fn texture_role_label(
    i18n: &Localizer,
    derived: Option<&DerivedData>,
    path: &str,
) -> Option<String> {
    let d = derived?;
    let role = d
        .texture_sets
        .iter()
        .flat_map(|s| s.maps.iter())
        .find(|m| m.image.path == path)
        .and_then(|m| m.role)
        .or_else(|| {
            d.texture_files
                .iter()
                .find(|f| f.image.path == path)
                .and_then(|f| f.role)
        })?;
    Some(i18n.tr(textures::role_key(role)))
}

/// The texture menu ([`texture_menu`]) on a target outside the Avatar setup (the Inputs tab's texture inputs). Picks
/// go into `config`, a copy of the project's config made only while a menu is open, which the caller saves through
/// [`AppState::set_config`] afterwards. Nothing happens while the inputs are not read or the config can't be edited.
pub(super) fn input_texture_menu(
    ui: &mut egui::Ui,
    state: &AppState,
    target: &egui::Response,
    subject: &texture_menu::Subject,
    config: &mut Option<avipack_core::config::AvatarConfig>,
) {
    let Some(open) = &state.project else {
        return;
    };
    let Some(derived) = open.derived.as_ref().filter(|_| !open.needs_derive) else {
        return;
    };
    let Some(original) = open.config.as_ref().filter(|_| open.config_error.is_none()) else {
        return;
    };
    let c = Ctx {
        i18n: &state.i18n,
        palette: theme::palette(ui),
        metrics: theme::metrics(ui.ctx()),
        derived: Some(derived),
        thumbs: &state.thumbnails,
        targets: original.targets,
        setup: original,
        revision: state.revision,
        // only a menu: no long list
        version: 0,
        children: Default::default(),
        project_name: open.project.info().name.clone(),
        wireframe: None,
        all_meshes: None,
        read: Default::default(),
        read_clicked: Default::default(),
        open_toggle: Default::default(),
        list_width: Default::default(),
        in_game: None,
        tab: SetupTab::Textures,
        marks: Default::default(),
        jump: None,
        editing: Default::default(),
    };
    if !texture_menu::active(ui, target) {
        texture_menu::decorate(ui, &c, target);
        return;
    }
    let config = config.get_or_insert_with(|| original.clone());
    let textures = config.textures.clone();
    texture_menu::attach(ui, &c, target, subject, config, || {
        let used = avipack_core::textures::assign::assign(derived, &textures).assignments;
        textures::lists(&c, used)
    });
}

// ---------------------------------------------------------------- shared widgets

/// Every texture role the editors name, in their order.
pub(super) fn labels_roles() -> Vec<avipack_core::derived::TextureRole> {
    labels::ROLES.iter().map(|(r, _)| *r).collect()
}

/// A dropdown over names from the derived data. A current name that is not among them stays selected and is
/// shown as missing. Returns true when the selection changed.
pub(super) fn name_dropdown(
    ui: &mut egui::Ui,
    c: &Ctx,
    id: impl egui::AsIdSalt,
    current: &mut String,
    names: &[String],
    width: f32,
) -> bool {
    let known = current.is_empty() || names.contains(current);
    let shown = if current.is_empty() {
        c.tr("config-choose")
    } else if known {
        current.clone()
    } else {
        c.tr_args("config-name-missing", &[("name", current.clone())])
    };
    let entries: Vec<MenuEntry<String>> = names
        .iter()
        .map(|n| MenuEntry::item(n.clone(), n.clone()))
        .collect();
    let hint = c.tr("config-name-missing-hint");
    let mut d = Dropdown::new(id, shown)
        .width(width)
        .warn(!known)
        .search_hint(c.tr("config-search"));
    if !known {
        d = d.hover(&hint);
    }
    d.show(ui, current, &entries)
}

/// A dropdown over fixed choices with translated labels (`(value, Fluent key)`).
pub(super) fn choice_dropdown<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    c: &Ctx,
    id: impl egui::AsIdSalt,
    current: &mut T,
    choices: &[(T, &str)],
    width: f32,
) -> bool {
    let shown = choices
        .iter()
        .find(|(v, _)| v == current)
        .map(|(_, k)| c.tr(k))
        .unwrap_or_default();
    let entries: Vec<MenuEntry<T>> = choices
        .iter()
        .map(|(v, k)| MenuEntry::item(v.clone(), c.tr(k)))
        .collect();
    Dropdown::new(id, shown)
        .width(width)
        .show(ui, current, &entries)
}

/// Joined choices `[ a │ b ]` with translated labels.
pub(super) fn seg_choice<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    c: &Ctx,
    current: &mut T,
    choices: &[(T, &str)],
) -> bool {
    let items: Vec<SegItem<T>> = choices
        .iter()
        .map(|(v, k)| SegItem::new(v.clone(), c.tr(k)))
        .collect();
    widgets::seg(ui, current, &items)
}

/// The VRChat | Resonite switch of a toggle, slider or variant (doc/config/targets_variants.md, excluding toggles): one part per
/// target that is on, each switching on its own. A part is greyed out with `na` (a reason) where the platform doesn't
/// apply.
pub(super) fn made_for(
    ui: &mut egui::Ui,
    c: &Ctx,
    unity: &mut bool,
    resonite: &mut bool,
    na: [Option<String>; 2],
) -> bool {
    let [unity_na, resonite_na] = na;
    let mut parts = Vec::new();
    if c.unity() {
        parts.push(SegToggle {
            on: unity,
            text: c.tr(platform_key(Platform::Unity)),
            disabled: unity_na,
        });
    }
    if c.resonite() {
        parts.push(SegToggle {
            on: resonite,
            text: c.tr(platform_key(Platform::Resonite)),
            disabled: resonite_na,
        });
    }
    widgets::seg_toggles(ui, &mut parts)
}

/// The platforms a toggle or slider is left out of (not made for them), translated and
/// joined; empty when it is made for every target.
pub(super) fn left_out(c: &Ctx, unity: bool, resonite: bool) -> String {
    c.targets
        .platforms()
        .filter(|p| !match p {
            Platform::Unity => unity,
            Platform::Resonite => resonite,
        })
        .map(|p| c.tr(platform_key(p)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `base`, or `base 2`, `base 3`... whichever is not taken yet.
pub(super) fn unique_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|n| !taken(n))
        .expect("some number is free")
}

/// An error line under a field.
pub(super) fn error_line(ui: &mut egui::Ui, c: &Ctx, key: &str) {
    ui.colored_label(c.palette.error, c.tr(key));
}

/// Names in the config the model no longer has, each with a remove button, in a collapsible box that starts
/// closed (open or closed is kept for the session in egui's memory, per `heading`). Returns the one to remove.
pub(super) fn stale_list(
    ui: &mut egui::Ui,
    c: &Ctx,
    heading: &str,
    names: &[String],
) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let id = egui::Id::unique(("stale-list", heading));
    let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let toggle = if open {
        "config-stale-close"
    } else {
        "config-stale-open"
    };
    let mut remove = None;
    c.gap(ui);
    let response = widgets::Section::new(RichText::new(c.tr(heading)).color(c.palette.warning))
        .collapsible(open, c.tr(toggle))
        .note(RichText::new(names.len().to_string()).color(c.palette.warning))
        .show(ui, |ui| {
            let mut rows = Rows::new(ui, heading, c.version, names.len());
            for n in names {
                rows.row(ui, n, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(n);
                        if widgets::close_button(ui, &c.tr("config-remove")).clicked() {
                            remove = Some(n.clone());
                        }
                    })
                });
            }
            rows.end(ui);
        });
    if response.toggled {
        ui.data_mut(|d| d.insert_temp(id, !open));
    }
    remove
}

/// Up / Down pressed for a list whose entries have the user's own order (doc/ui/shell.md, lists), also with Alt:
/// `Some(down)` when the picked entry is to move. Not while something else uses the arrow keys: a text field, a
/// slider, a dropdown or a preview with the keyboard, an open menu or dialog, or another row of the list (Up / Down
/// then move the focus). The order is display only ([`avipack_core::config::ListOrder`]).
pub(super) fn move_keys(ui: &egui::Ui) -> Option<bool> {
    let ctx = ui.ctx();
    let focused = ctx.memory(|m| m.focused());
    let row = ctx.data(|d| d.get_temp::<egui::Id>(row_id()));
    if !ui.is_enabled()
        || focused.is_some_and(|f| row != Some(f))
        || egui::Popup::is_any_open(ctx)
        || ctx.memory(|m| m.top_modal_layer().is_some())
    {
        return None;
    }
    let pressed = |key| {
        ui.input_mut(|i| {
            !i.modifiers.shift
                && (i.consume_key(egui::Modifiers::ALT, key)
                    || i.consume_key(egui::Modifiers::NONE, key))
        })
    };
    let (up, down) = (pressed(egui::Key::ArrowUp), pressed(egui::Key::ArrowDown));
    if up || down {
        // egui must not also move the focus with this press; the row's ids go by position, so the focus is handed
        // to the row again where it is drawn next
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        if focused.is_some() {
            ctx.data_mut(|d| d.insert_temp(row_id().with("follow"), true));
        }
    }
    (up != down).then_some(down)
}

/// Where the picked row that has the keyboard is noted ([`keep_arrows`]).
fn row_id() -> egui::Id {
    egui::Id::unique("list-row-focus")
}

/// The picked row of a list takes Up / Down for [`move_keys`] while it has the keyboard, instead of handing the
/// focus on, and gets the keyboard back after they moved it.
pub(super) fn keep_arrows(ui: &egui::Ui, r: &egui::Response, current: bool) {
    let follow = current
        && ui
            .data_mut(|d| d.remove_temp::<bool>(row_id().with("follow")))
            .is_some();
    if follow {
        r.request_focus();
    }
    if current && (follow || r.has_focus()) {
        ui.data_mut(|d| d.insert_temp(row_id(), r.id));
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                r.id,
                egui::EventFilter {
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
    } else {
        ui.data_mut(|d| {
            if d.get_temp::<egui::Id>(row_id()) == Some(r.id) {
                d.remove::<egui::Id>(row_id());
            }
        });
    }
}

/// A [`widgets::list_item`] of an entry (`salt`, its position in the config list) that Up / Down can move
/// ([`keep_arrows`]).
pub(super) fn list_row(
    ui: &mut egui::Ui,
    salt: impl egui::AsIdSalt,
    text: &str,
    note: &str,
    current: bool,
) -> egui::Response {
    let r = ui
        .push_id(salt, |ui| widgets::list_item(ui, text, note, current))
        .inner;
    keep_arrows(ui, &r, current);
    r
}

/// The side of a [`split`] being drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    List,
    Detail,
}

/// Narrowest and widest a [`split`]'s list can be dragged to (the widest also at most 70% of the page).
const LIST_MIN: f32 = 180.0;
const LIST_MAX: f32 = 720.0;

/// A list on the left and the detail of its current entry on the right (variants, toggles, PhysBones). `draw` is
/// called once per side. Between them a handle: dragged (or Left / Right while it has the focus) it changes the list's
/// width ([`Ctx::list_width`], saved in the settings, task 100); a double-click puts the theme's width back.
pub(super) fn split(ui: &mut egui::Ui, c: &Ctx, mut draw: impl FnMut(&mut egui::Ui, Side)) {
    let max = LIST_MAX.min(ui.available_width() * 0.7).max(LIST_MIN);
    let width = c.list_width.get().clamp(LIST_MIN, max);
    let spacing = ui.spacing().item_spacing;
    ui.horizontal_top(|ui| {
        // the handle is the gap between the two
        ui.spacing_mut().item_spacing.x = 0.0;
        let list = ui
            .allocate_ui_with_layout(
                egui::vec2(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = spacing;
                    // level with the detail's first box, whose title sits in its top line
                    ui.add_space(c.metrics.row_height / 2.0);
                    widgets::Section::untitled().show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        draw(ui, Side::List);
                    });
                },
            )
            .response;
        // the handle: as tall as the list, between it and the detail
        let (rect, r) = ui.allocate_exact_size(
            egui::vec2(c.metrics.section_gap, list.rect.height()),
            egui::Sense::click_and_drag(),
        );
        let label = c.tr("config-list-resize");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Splitter, true, &label));
        let r = r
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_hint(c.tr("config-list-resize-hint"));
        let mut w = width;
        if r.dragged() {
            w += r.drag_delta().x;
        }
        if r.has_focus() {
            ui.input(|i| {
                if i.key_pressed(egui::Key::ArrowLeft) {
                    w -= 16.0;
                }
                if i.key_pressed(egui::Key::ArrowRight) {
                    w += 16.0;
                }
            });
        }
        if r.double_clicked() {
            w = c.metrics.list_width;
        }
        w = w.clamp(LIST_MIN, max);
        if w != width {
            c.list_width.set(w);
        }
        if r.hovered() || r.dragged() || r.has_focus() {
            let x = rect.center().x;
            ui.painter().line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(2.0, c.palette.accent),
            );
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            draw(ui, Side::Detail);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names_count_up() {
        let taken = ["A".to_owned(), "A 2".to_owned()];
        assert_eq!(unique_name("B", |n| taken.iter().any(|t| t == n)), "B");
        assert_eq!(unique_name("A", |n| taken.iter().any(|t| t == n)), "A 3");
    }

    #[test]
    fn label_keys_are_translated() {
        let i18n = Localizer::new("en");
        for k in labels::all_keys() {
            assert!(i18n.has(k), "{k} missing from locales/en");
        }
    }
}
