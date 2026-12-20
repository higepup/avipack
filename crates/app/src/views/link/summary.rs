//! The box of the picked avatar (task 123): what its last read found, how long it took and how large it was, when
//! it was read, and Refresh.

use std::time::SystemTime;

use avipack_i18n::{FluentArgs, Localizer};
use eframe::egui::{self, RichText};

use super::world::World;
use crate::theme;
use crate::views::build::size_text;
use crate::widgets::{self, Section};

/// A moment as the local time to the second.
fn clock(t: SystemTime) -> String {
    jiff::Timestamp::try_from(t)
        .map(|ts| {
            ts.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%H:%M:%S")
                .to_string()
        })
        .unwrap_or_default()
}

/// Draws the box while an avatar is picked.
pub fn show(ui: &mut egui::Ui, i18n: &Localizer, world: &mut World) {
    let Some(picked) = &world.picked else {
        return;
    };
    let p = theme::palette(ui);
    let m = theme::metrics(ui.ctx());
    let mut title = FluentArgs::new();
    title.set("name", picked.name.as_str());
    let not_set_up = world.picked_in_list().is_some_and(|a| !a.is_set_up());
    let reading = world.reading();
    let mut refresh = false;
    Section::new(i18n.tr_args("link-read-title", &title))
        .tip(i18n.tr("link-read-hint"))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                refresh = widgets::button_enabled(ui, !world.busy(), i18n.tr("link-read-refresh"))
                    .clicked();
                if reading {
                    ui.label(RichText::new(i18n.tr("link-read-reading")).color(p.muted));
                }
            });
            if let Some(e) = &world.read_error {
                let mut a = FluentArgs::new();
                a.set("error", e.as_str());
                ui.label(RichText::new(i18n.tr_args("link-read-error", &a)).color(p.warning));
            }
            if not_set_up {
                ui.label(RichText::new(i18n.tr("link-read-not-set-up")).color(p.muted));
            }
            let Some(live) = &world.live else {
                return;
            };
            let s = &live.summary;
            let n = |key: &str, count: usize| {
                let mut a = FluentArgs::new();
                a.set("count", count);
                i18n.tr_args(key, &a)
            };
            let mut chains = FluentArgs::new();
            chains.set("chains", s.dynamic_bone_chains);
            chains.set("bones", s.dynamic_bones);
            let mut read = FluentArgs::new();
            read.set("seconds", format!("{:.1}", live.took.as_secs_f64()));
            read.set("size", size_text(s.bytes as u64));
            read.set("requests", s.requests);
            let rows = [
                ("link-read-meshes", s.meshes.to_string()),
                ("link-read-materials", s.materials.to_string()),
                ("link-read-toggles", s.toggles.to_string()),
                ("link-read-sliders", s.sliders.to_string()),
                (
                    "link-read-chains",
                    i18n.tr_args("link-read-chains-value", &chains),
                ),
                (
                    "link-read-size",
                    i18n.tr_args("link-read-size-value", &read),
                ),
                ("link-read-last", clock(live.at)),
            ];
            egui::Grid::new("link-read")
                .spacing(m.grid_spacing)
                .show(ui, |ui| {
                    for (key, value) in rows {
                        ui.label(RichText::new(i18n.tr(key)).color(p.muted));
                        ui.label(value);
                        ui.end_row();
                    }
                });
            let h = &live.avatar.hints;
            if s.outside_assets > 0 {
                ui.label(RichText::new(n("link-read-outside", s.outside_assets)).color(p.muted));
            }
            if h.limit_reached || !h.not_read.is_empty() {
                ui.label(RichText::new(n("link-read-not-read", s.not_read)).color(p.warning));
            }
            if h.away {
                ui.label(RichText::new(i18n.tr("link-read-away")).color(p.muted));
            }
        });
    if refresh {
        world.refresh_read();
    }
}
