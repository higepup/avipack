//! The config editors (doc/ui.md, config): every field of `avatar.json`, one tab per part.
//!
//! Each frame the view edits a copy of the config; when the copy differs it goes back through
//! [`AppState::set_config`], which saves `avatar.json`. Choices (meshes, shape keys, bones, materials, texture
//! sets) come from the derived data; a name in the config that the model no longer has stays selected and is
//! marked as missing, so nothing the user set is dropped silently.
//!
//! What only one platform uses is shown only while the project is built for it ([`Ctx::targets`], doc/ui.md,
//! config): the Resonite tab and slider steps for Resonite; UV tile discard, saved parameters, visemes / eyelids
//! and the Unity texture size for Unity.

mod labels;
mod meshes;
mod physbones;
mod resonite;
mod shape_keys;
mod textures;
mod toggles;
mod variants;

use avipack_core::config::{AvatarConfig, Platform, PlatformFlags, Targets};
use avipack_core::derived::{DerivedData, ModelData};
use avipack_i18n::{FluentArgs, Localizer};
use eframe::egui;

use super::View;
use crate::state::AppState;
use crate::theme::{Metrics, Palette};
use crate::thumbnails::Thumbnails;

/// The tabs of the config view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Meshes,
    ShapeKeys,
    Toggles,
    Variants,
    PhysBones,
    Textures,
    Resonite,
}

impl Tab {
    pub(super) const ALL: [Tab; 7] = [
        Tab::Meshes,
        Tab::ShapeKeys,
        Tab::Toggles,
        Tab::Variants,
        Tab::PhysBones,
        Tab::Textures,
        Tab::Resonite,
    ];

    /// Whether the tab is shown: the Resonite tab only for Resonite.
    fn shown(self, targets: Targets) -> bool {
        self != Tab::Resonite || targets.has(Platform::Resonite)
    }

    fn key(self) -> &'static str {
        match self {
            Tab::Meshes => "config-tab-meshes",
            Tab::ShapeKeys => "config-tab-shape-keys",
            Tab::Toggles => "config-tab-toggles",
            Tab::Variants => "config-tab-variants",
            Tab::PhysBones => "config-tab-physbones",
            Tab::Textures => "config-tab-textures",
            Tab::Resonite => "config-tab-resonite",
        }
    }
}

/// View-local state: the open tab and what is typed but not applied yet.
#[derive(Default)]
pub struct ConfigView {
    pub tab: Tab,
    /// Filter text of the shape key list.
    shape_key_filter: String,
    /// The reset button was clicked once; the second click resets.
    confirm_reset: bool,
    /// File name typed for a new per-texture Unity max size.
    new_texture_size: String,
}

/// What the editors read: translations, look, derived data.
pub(super) struct Ctx<'a> {
    pub i18n: &'a Localizer,
    pub palette: Palette,
    pub metrics: &'a Metrics,
    pub derived: Option<&'a DerivedData>,
    pub thumbs: &'a Thumbnails,
    /// The platforms the project is built for; editors for the others are hidden.
    pub targets: Targets,
    /// The config's "set up toggles myself" switches (as at the start of the frame).
    pub own_toggles: PlatformFlags,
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

    pub fn model(&self) -> Option<&ModelData> {
        self.derived.and_then(|d| d.model.as_ref())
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

    /// A texture thumbnail (see [`crate::thumbnails`]).
    pub fn thumbnail(&self, ui: &mut egui::Ui, path: &str) -> egui::Response {
        crate::thumbnails::show(
            ui,
            self.thumbs,
            std::path::Path::new(path),
            self.metrics.thumbnail_size,
            self.palette.error,
            self.i18n,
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

    pub fn heading(&self, ui: &mut egui::Ui, key: &str) {
        ui.add_space(self.metrics.section_gap);
        ui.strong(self.tr(key));
    }
}

impl View for ConfigView {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        let gap = state.theme.metrics.section_gap;
        ui.add_space(gap);
        ui.heading(state.i18n.tr("config-heading"));
        if let Some(e) = &open.config_error {
            let palette = state.theme.palette(ui).clone();
            let mut args = FluentArgs::new();
            args.set("detail", e.clone());
            ui.colored_label(
                palette.error,
                state.i18n.tr_args("config-error-read", &args),
            );
            let can_reset = open.derived.is_some();
            if ui
                .add_enabled(
                    can_reset,
                    egui::Button::new(state.i18n.tr("config-reset-broken")),
                )
                .clicked()
            {
                state.fill_config_from_defaults();
            }
            return;
        }
        let Some(original) = &open.config else {
            ui.weak(state.i18n.tr("config-not-derived"));
            return;
        };
        let mut config = original.clone();
        let mut reset = false;
        {
            let c = Ctx {
                i18n: &state.i18n,
                palette: state.theme.palette(ui).clone(),
                metrics: &state.theme.metrics,
                derived: open.derived.as_ref(),
                thumbs: &state.thumbnails,
                targets: original.targets,
                own_toggles: original.own_toggles,
            };
            let busy = state.job.is_some();
            if !self.tab.shown(c.targets) {
                self.tab = Tab::default();
            }
            ui.add_enabled_ui(!busy, |ui| {
                reset = self.header(ui, &c, &mut config);
                ui.add_space(gap);
                ui.horizontal_wrapped(|ui| {
                    for tab in Tab::ALL.into_iter().filter(|t| t.shown(c.targets)) {
                        ui.selectable_value(&mut self.tab, tab, c.tr(tab.key()));
                    }
                });
                ui.separator();
                match self.tab {
                    Tab::Meshes => meshes::ui(ui, &c, &mut config),
                    Tab::ShapeKeys => {
                        shape_keys::ui(ui, &c, &mut config, &mut self.shape_key_filter)
                    }
                    Tab::Toggles => toggles::ui(ui, &c, &mut config),
                    Tab::Variants => variants::ui(ui, &c, &mut config),
                    Tab::PhysBones => physbones::ui(ui, &c, &mut config),
                    Tab::Textures => textures::ui(ui, &c, &mut config, &mut self.new_texture_size),
                    Tab::Resonite => resonite::ui(ui, &c, &mut config),
                }
            });
        }
        if reset {
            state.fill_config_from_defaults();
        } else {
            state.set_config(config);
        }
    }
}

impl ConfigView {
    /// Avatar name and the reset button. Returns true when the user confirmed the reset.
    fn header(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) -> bool {
        let mut reset = false;
        ui.horizontal_wrapped(|ui| {
            let l = ui.label(c.tr("config-avatar-name"));
            ui.text_edit_singleline(&mut config.name).labelled_by(l.id);
            if self.confirm_reset {
                ui.colored_label(c.palette.warning, c.tr("config-reset-confirm"));
                if ui.button(c.tr("config-reset-yes")).clicked() {
                    reset = true;
                    self.confirm_reset = false;
                }
                if ui.button(c.tr("config-reset-no")).clicked() {
                    self.confirm_reset = false;
                }
            } else if ui
                .add_enabled(c.derived.is_some(), egui::Button::new(c.tr("config-reset")))
                .on_hover_text(c.tr("config-reset-hint"))
                .clicked()
            {
                self.confirm_reset = true;
            }
        });
        if config.name.trim().is_empty() {
            ui.colored_label(c.palette.warning, c.tr("config-avatar-name-empty"));
        }
        reset
    }
}

// ---------------------------------------------------------------- shared widgets

/// A combo box over names from the derived data. A current name that is not among them stays selected and is
/// shown as missing. Returns true when the selection changed.
pub(super) fn name_combo(
    ui: &mut egui::Ui,
    c: &Ctx,
    id: impl egui::AsIdSalt,
    current: &mut String,
    names: &[String],
) -> bool {
    let known = current.is_empty() || names.contains(current);
    let shown = if current.is_empty() {
        c.tr("config-choose")
    } else if known {
        current.clone()
    } else {
        c.tr_args("config-name-missing", &[("name", current.clone())])
    };
    let mut changed = false;
    let combo = egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for n in names {
                if ui.selectable_label(current == n, n).clicked() && current != n {
                    *current = n.clone();
                    changed = true;
                }
            }
        });
    if !known {
        combo
            .response
            .on_hover_text(c.tr("config-name-missing-hint"));
    }
    changed
}

/// A combo box over fixed choices with translated labels (`(value, Fluent key)`).
pub(super) fn choice_combo<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    c: &Ctx,
    id: impl egui::AsIdSalt,
    current: &mut T,
    choices: &[(T, &str)],
) -> bool {
    let shown = choices
        .iter()
        .find(|(v, _)| v == current)
        .map(|(_, k)| c.tr(k))
        .unwrap_or_default();
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, k) in choices {
                if ui.selectable_label(current == v, c.tr(k)).clicked() && current != v {
                    *current = *v;
                    changed = true;
                }
            }
        });
    changed
}

/// A 0-1 value (PhysBone settings, shape key values, decimation ratio).
pub(super) fn unit_slider(ui: &mut egui::Ui, value: &mut f32) -> egui::Response {
    ui.add(egui::Slider::new(value, 0.0..=1.0).max_decimals(3))
}

/// A length in metres.
pub(super) fn metres(ui: &mut egui::Ui, value: &mut f32) -> egui::Response {
    ui.add(
        egui::DragValue::new(value)
            .speed(0.001)
            .range(0.0..=10.0)
            .max_decimals(4),
    )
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

/// A small remove button; true when clicked.
pub(super) fn remove_button(ui: &mut egui::Ui, c: &Ctx) -> bool {
    ui.small_button(c.tr("config-remove")).clicked()
}

/// The platforms a toggle or slider is built for (doc/config.md, excluding toggles): a checkbox per target that is
/// on, off where the user sets up that platform's toggles themselves, and a note where it is left out.
pub(super) fn built_for(ui: &mut egui::Ui, c: &Ctx, unity: &mut bool, resonite: &mut bool) {
    let mut left_out = Vec::new();
    ui.horizontal_wrapped(|ui| {
        ui.label(c.tr("config-built-for"))
            .on_hover_text(c.tr("config-built-for-hint"));
        for p in c.targets.platforms() {
            let flag = match p {
                Platform::Unity => &mut *unity,
                Platform::Resonite => &mut *resonite,
            };
            let own = c.own_toggles.get(p);
            ui.add_enabled(
                !own,
                egui::Checkbox::new(flag, c.tr(crate::views::platform_key(p))),
            )
            .on_disabled_hover_text(c.tr("config-built-for-own"));
            if own || !*flag {
                left_out.push(c.tr(crate::views::platform_key(p)));
            }
        }
    });
    if !left_out.is_empty() {
        ui.weak(c.tr_args("config-left-out", &[("platforms", left_out.join(", "))]));
    }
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
    fn tab_and_label_keys_are_translated() {
        let i18n = Localizer::new("en");
        for t in Tab::ALL {
            assert!(i18n.has(t.key()), "{}", t.key());
        }
        for k in labels::all_keys() {
            assert!(i18n.has(k), "{k} missing from locales/en");
        }
    }
}
