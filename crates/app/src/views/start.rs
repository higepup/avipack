use crate::widgets::HintExt as _;
use std::time::SystemTime;

use avipack_core::config::Platform;
use avipack_i18n::{FluentArgs, Localizer};
use eframe::egui::{
    self, Align2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, UiBuilder,
    WidgetInfo, accesskit::Role, pos2,
};

use super::{View, platform_key, status_line};
use crate::state::{AppState, ProjectCard};
use crate::theme;
use crate::widgets;

/// The start screen (no project open): a "New avatar" card and one card per project with its model, inputs, when
/// it was last read and its platforms (a project whose folder is gone: "Not found" with Locate and Remove), and
/// "Open project…". Files dropped on the window start a new project (`AppState::add_inputs`); a dropped project
/// folder or project file opens its project.
#[derive(Default)]
pub struct Start;

/// "Read 2 hours ago" / "Not read yet".
fn read_text(i18n: &Localizer, read: Option<SystemTime>) -> String {
    let Some(t) = read else {
        return i18n.tr("card-not-read");
    };
    let secs = SystemTime::now()
        .duration_since(t)
        .map_or(0, |d| d.as_secs());
    let (key, n) = match secs {
        s if s < 60 => return i18n.tr("card-read-now"),
        s if s < 3600 => ("card-read-minutes", s / 60),
        s if s < 86_400 => ("card-read-hours", s / 3600),
        s => ("card-read-days", s / 86_400),
    };
    let mut args = FluentArgs::new();
    args.set("count", n);
    i18n.tr_args(key, &args)
}

impl View for Start {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let p = theme::palette(ui);
        let m = theme::metrics(ui.ctx());
        if state.storage.is_none() {
            ui.colored_label(p.error, state.i18n.tr("projects-no-storage"));
            return;
        }
        let gap = m.section_gap;
        let columns = 3;
        let width = columns as f32 * m.card_size.x + (columns - 1) as f32 * gap;
        let mut open = None;
        let mut create = false;
        let mut open_file = None;
        let mut locate = None;
        let mut remove = None;
        ui.add_space(36.0);
        ui.vertical_centered(|ui| {
            ui.set_max_width(width);
            let cards: Vec<Option<&ProjectCard>> = std::iter::once(None)
                .chain(state.cards.iter().map(Some))
                .collect();
            for row in cards.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for card in row {
                        let found = card.is_none_or(|c| c.found);
                        let sense = if found {
                            Sense::click()
                        } else {
                            Sense::hover()
                        };
                        let (rect, r) = ui.allocate_exact_size(m.card_size, sense);
                        match card {
                            None => {
                                let label = state.i18n.tr("project-new");
                                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
                                let c = if r.hovered() { p.accent } else { p.muted };
                                ui.painter().extend(Shape::dashed_line(
                                    &[
                                        rect.left_top(),
                                        rect.right_top(),
                                        rect.right_bottom(),
                                        rect.left_bottom(),
                                        rect.left_top(),
                                    ],
                                    Stroke::new(1.0, p.line),
                                    4.0,
                                    3.0,
                                ));
                                ui.painter().text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    format!("+ {label}"),
                                    TextStyle::Body.resolve(ui.style()),
                                    c,
                                );
                                if r.on_hover_hint(state.i18n.tr("project-new-hint")).clicked() {
                                    create = true;
                                }
                            }
                            Some(card) if !card.found => {
                                ui.painter().rect_stroke(
                                    rect,
                                    0.0,
                                    Stroke::new(1.0, p.line),
                                    StrokeKind::Inside,
                                );
                                let (l, rm) =
                                    missing_card(ui, state, card, rect.shrink(m.section_padding));
                                if l {
                                    locate = Some(card.id.clone());
                                }
                                if rm {
                                    remove = Some(card.id.clone());
                                }
                            }
                            Some(card) => {
                                r.widget_info(|| {
                                    WidgetInfo::labeled(Role::Button, true, &card.name)
                                });
                                let edge = if r.hovered() { p.accent } else { p.line };
                                ui.painter().rect_stroke(
                                    rect,
                                    0.0,
                                    Stroke::new(1.0, edge),
                                    StrokeKind::Inside,
                                );
                                card_contents(ui, state, card, rect.shrink(m.section_padding));
                                if r.clicked() {
                                    open = Some(card.id.clone());
                                }
                            }
                        }
                    }
                });
                widgets::gap(ui);
            }
            // a project folder kept elsewhere or sent by someone, or an old project file (doc/storage.md, project
            // folder): its project.json is picked
            if ui
                .add_enabled_ui(state.job.is_none(), |ui| {
                    widgets::button_icon(ui, widgets::Icon::File, state.i18n.tr("project-open"))
                })
                .inner
                .on_hover_hint(state.i18n.tr("project-open-hint"))
                .clicked()
            {
                let filter = state.i18n.tr("filter-project");
                open_file =
                    super::pick_path(state, |d| d.add_filter(filter, &["json"]).pick_file());
            }
            widgets::gap(ui);
            ui.horizontal(|ui| status_line(ui, state));
        });
        if let Some(id) = locate {
            let filter = state.i18n.tr("filter-project");
            if let Some(path) =
                super::pick_path(state, |d| d.add_filter(filter, &["json"]).pick_file())
            {
                state.locate_project(&id, &path);
            }
        } else if let Some(id) = remove {
            state.forget_project(&id);
        } else if let Some(path) = open_file {
            state.open_project_path(&path);
        } else if create {
            state.create_project("");
        } else if let Some(id) = open {
            state.open_project(&id);
        }
    }
}

/// A card whose project folder is not found: its name, "Not found", where it was, Locate… and Remove. Returns which
/// of the two was clicked.
fn missing_card(
    ui: &mut egui::Ui,
    state: &AppState,
    card: &ProjectCard,
    rect: Rect,
) -> (bool, bool) {
    let p = theme::palette(ui);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let ui = &mut child;
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(RichText::new(&card.name).strong());
    let mut args = FluentArgs::new();
    args.set("folder", card.dir.display().to_string());
    ui.label(RichText::new(state.i18n.tr("project-not-found")).color(p.warning))
        .on_hover_hint(state.i18n.tr_args("project-not-found-hint", &args));
    ui.add(
        egui::Label::new(RichText::new(card.dir.display().to_string()).color(p.muted)).truncate(),
    );
    let mut out = (false, false);
    ui.add_enabled_ui(state.job.is_none(), |ui| {
        ui.horizontal(|ui| {
            out.0 = widgets::button(ui, state.i18n.tr("project-locate")).clicked();
            out.1 = widgets::button(ui, state.i18n.tr("project-remove"))
                .on_hover_hint(state.i18n.tr("project-remove-hint"))
                .clicked();
        });
    });
    out
}

fn card_contents(ui: &mut egui::Ui, state: &AppState, card: &ProjectCard, rect: Rect) {
    let p = theme::palette(ui);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let ui = &mut child;
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(RichText::new(&card.name).strong());
    let mut args = FluentArgs::new();
    args.set("count", card.textures);
    let inputs = match &card.model {
        Some(m) if card.textures > 0 => {
            format!("{m} · {}", state.i18n.tr_args("card-textures", &args))
        }
        Some(m) => m.clone(),
        None => state.i18n.tr("card-no-model"),
    };
    ui.add(egui::Label::new(RichText::new(inputs).color(p.muted)).truncate());
    ui.label(RichText::new(read_text(&state.i18n, card.read)).color(p.muted));
    // The platforms, at the bottom of the card (shown only; changed in the project).
    let line = pos2(
        rect.left(),
        rect.bottom() - ui.text_style_height(&TextStyle::Body),
    );
    let mut x = line.x;
    for platform in Platform::ALL {
        if !card.targets.has(platform) {
            continue;
        }
        let r = ui.painter().text(
            pos2(x, line.y),
            Align2::LEFT_TOP,
            format!("● {}", state.i18n.tr(platform_key(platform))),
            TextStyle::Body.resolve(ui.style()),
            p.accent,
        );
        x = r.right() + 10.0;
    }
}
