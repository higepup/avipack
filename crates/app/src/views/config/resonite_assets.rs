//! Resonite's Assets page (task 147; doc/ui/resonite_pages.md): the slots materials, textures, proxies and toggle
//! logic go under, a slot picker each. What each can be put on, and why a pick can't be used, is the writer's own
//! rule ([`avipack_core::resonite::assets`]).

use avipack_core::config::{AssetSlots, AvatarConfig, SlotRef};
use avipack_core::resonite::assets::{Kind, Problem, allowed, problem};
use eframe::egui::{self, RichText};

use super::Ctx;
use super::custom_spaces::{pick_slot_of, retain_slots};
use super::marks::Place;
use super::resonite::Made;
use crate::widgets::{self, Section, SlotPickKind};

/// Kept free right of a problem's text: the box's edge and the page's scroll bar.
const EDGE: f32 = 20.0;

/// The row's label.
fn label_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Materials => "assets-materials",
        Kind::Textures => "assets-textures",
        Kind::Proxies => "assets-proxies",
        Kind::Toggles => "assets-toggles",
    }
}

/// The Fluent key of why a pick can't be used.
fn problem_key(p: Problem) -> &'static str {
    match p {
        Problem::NotAllowed => "assets-problem-not-allowed",
        Problem::ProxiesOnBone => "assets-problem-proxies-on-bone",
        Problem::BoneMissing => "assets-problem-bone-missing",
        Problem::Reserved => "assets-problem-reserved",
    }
}

/// The page: a row per [`Kind`], under it why its pick can't be used and what is used instead.
pub(super) fn page(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, made: &Made) {
    let found = &made.found;
    // without a model no bone is known to be missing
    let has_model = c.model().is_some();
    let has_bone = |bone: &str| !has_model || found.bones.iter().any(|b| b == bone);
    let defaults = AssetSlots::default();
    Section::new(c.tr("setup-resonite-assets"))
        .icon(widgets::Icon::Package)
        .tip(c.tr("assets-hint"))
        .show(ui, |ui| {
            egui::Grid::new("asset-slots")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    for kind in Kind::ALL {
                        let label = c.tr(label_key(kind));
                        let entries = retain_slots(&made.slots, |s: &SlotRef| allowed(kind, s));
                        let pick = kind.pick_mut(&mut config.resonite.assets);
                        ui.horizontal(|ui| {
                            c.mark(ui, &Place::Asset(kind));
                            ui.label(&label);
                        });
                        pick_slot_of(
                            ui,
                            c,
                            &entries,
                            kind.key(),
                            SlotPickKind::Target,
                            &label,
                            &mut pick.slot,
                            &mut pick.suffix,
                            &mut pick.color,
                        );
                        ui.end_row();
                        // a row of its own, so the label stays beside its picker
                        if let Some(p) = problem(kind, pick, has_bone) {
                            let default = kind.pick(&defaults).suffix.clone();
                            let text = c.tr_args(problem_key(p), &[("default", default)]);
                            ui.label("");
                            ui.vertical(|ui| {
                                // up to the page's edge, not the column's (last frame's) width
                                let room = ui.clip_rect().right() - EDGE - ui.cursor().left();
                                ui.set_max_width(room);
                                ui.label(RichText::new(text).color(c.palette.warning));
                            });
                            ui.end_row();
                        }
                    }
                });
        });
}
