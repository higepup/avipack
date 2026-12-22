//! The box "Avatars in your world" (task 122): the avatars standing in the world and those worn, one row each
//! with where it is, its mesh count, a "not set up" mark and a Pick button.

use crate::widgets::HintExt as _;
use avipack_i18n::{FluentArgs, Localizer};
use avipack_link::avatars::{FoundAvatar, Place};
use eframe::egui::{self, RichText};

use super::world::World;
use crate::theme;
use crate::widgets::{self, Section};

/// Where the avatar is, in words: worn by whom, or where in the world.
pub fn place_text(i18n: &Localizer, a: &FoundAvatar) -> String {
    let mut args = FluentArgs::new();
    match &a.place {
        Place::Worn { user, .. } => {
            args.set("user", user.as_str());
            i18n.tr_args("link-avatar-worn", &args)
        }
        Place::InWorld if a.path.len() > 1 => {
            args.set("path", a.path[..a.path.len() - 1].join(" / "));
            i18n.tr_args("link-avatar-in-world-under", &args)
        }
        Place::InWorld => i18n.tr("link-avatar-in-world"),
    }
}

/// Draws the box; returns the avatar the user picked.
pub fn show(
    ui: &mut egui::Ui,
    i18n: &Localizer,
    world: &mut World,
    session_id: &str,
) -> Option<FoundAvatar> {
    let p = theme::palette(ui);
    let m = theme::metrics(ui.ctx());
    let mut picked = None;
    let listing = world.listing();
    Section::new(i18n.tr("link-avatars"))
        .tip(i18n.tr("link-avatars-hint"))
        .show(ui, |ui| {
            if let Some(name) = &world.gone {
                let mut a = FluentArgs::new();
                a.set("name", name.as_str());
                ui.label(RichText::new(i18n.tr_args("link-avatar-gone", &a)).color(p.warning));
            }
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!world.busy(), |ui| {
                    if widgets::button(ui, i18n.tr("link-avatars-refresh")).clicked() {
                        world.refresh_list();
                    }
                });
                if listing {
                    ui.label(RichText::new(i18n.tr("link-avatars-reading")).color(p.muted));
                }
            });
            if let Some(e) = &world.list_error {
                let mut a = FluentArgs::new();
                a.set("error", e.as_str());
                ui.label(RichText::new(i18n.tr_args("link-avatars-error", &a)).color(p.warning));
            }
            let Some(list) = &world.list else {
                return;
            };
            if list.avatars.is_empty() {
                ui.label(RichText::new(i18n.tr("link-avatars-none")).color(p.muted));
            } else {
                egui::Grid::new("link-avatars")
                    .spacing(m.grid_spacing)
                    .show(ui, |ui| {
                        for a in &list.avatars {
                            let current = world
                                .picked
                                .as_ref()
                                .is_some_and(|p| p.slot_id == a.slot_id);
                            let name = RichText::new(&a.name);
                            ui.label(if current { name.strong() } else { name });
                            ui.label(RichText::new(place_text(i18n, a)).color(p.muted));
                            let mut c = FluentArgs::new();
                            c.set("count", a.meshes);
                            ui.label(i18n.tr_args("link-avatar-meshes", &c));
                            if a.is_set_up() {
                                ui.label("");
                            } else {
                                widgets::tag(ui, &i18n.tr("link-avatar-not-set-up"), false)
                                    .on_hover_hint(i18n.tr("link-avatar-not-set-up-hint"));
                            }
                            if current {
                                ui.label(
                                    RichText::new(i18n.tr("link-avatar-picked")).color(p.success),
                                );
                            } else if widgets::button_enabled(
                                ui,
                                !world.busy(),
                                i18n.tr("link-avatar-pick"),
                            )
                            .clicked()
                            {
                                picked = Some(a.clone());
                            }
                            ui.end_row();
                        }
                    });
            }
            if list.not_read > 0 {
                let mut a = FluentArgs::new();
                a.set("count", list.not_read);
                ui.label(RichText::new(i18n.tr_args("link-avatars-skipped", &a)).color(p.muted));
            }
        });
    if let Some(a) = &picked {
        world.pick(a, session_id);
    }
    picked
}
