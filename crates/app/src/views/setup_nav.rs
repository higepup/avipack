use avipack_core::derived::Severity;
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::View;
use avipack_core::config::Platform;

use crate::settings::Settings;
use crate::state::{AppState, ResonitePage, SetupTab};
use crate::theme::{self, Metrics};
use crate::widgets::{self, HintExt};

/// The list of the Avatar setup's parts on its left, grouped under "Avatar" and "Resonite" (its pages, only while it is
/// a target), each with a badge for the warnings that can be fixed there (doc/ui/shell.md, design: warnings).
///
/// Its right edge ([`edge`]) is dragged to resize it; far to the left it collapses to its icons (tasks 142, 155,
/// [`crate::settings::Settings::setup_nav_collapsed`]): the same rows at the same heights, the names on hover, a badge
/// as a dot, the group headings as lines.
#[derive(Default)]
pub struct SetupNav;

/// Where the warning with `code` can be fixed; none when it is not fixed in the setup (e.g. a file that can't be
/// read is fixed in the inputs). The Resonite writer's warnings count where the setup they are about is made:
/// a toggle's under Toggles, a chain's under PhysBones, the rig's on Resonite's Avatar page, a slot's that can't be
/// used on its Assets page.
pub fn fix_tab(code: &str) -> Option<SetupTab> {
    use avipack_core::resonite::codes as resonite;
    if code.starts_with("warn-assign-")
        || code.starts_with("warn-repack-")
        || code == resonite::TEXTURE_UNREADABLE
    {
        Some(SetupTab::Textures)
    } else if code.starts_with("warn-uv-discard-")
        || matches!(
            code,
            "warn-rules-duplicate-key" | "warn-rules-no-visemes" | "warn-rules-visemes-partial"
        )
    {
        Some(SetupTab::ShapeKeys)
    } else if code.starts_with("warn-rules-physbone")
        || matches!(
            code,
            resonite::BONE_MISSING
                | resonite::CHAIN_EMPTY
                | resonite::COLLIDER_MISSING
                | resonite::COLLIDER_PLANE
        )
    {
        Some(SetupTab::PhysBones)
    } else if code.starts_with("warn-export-decimation") || code.starts_with("warn-export-clone") {
        Some(SetupTab::Variants)
    } else if matches!(
        code,
        resonite::MATERIAL_SWAP
            | resonite::DRIVEN_TWICE
            | resonite::KEY_MISSING
            | resonite::MENU_ICON
    ) {
        Some(SetupTab::Toggles)
    } else if code == resonite::NO_HUMANOID {
        Some(SetupTab::Resonite(ResonitePage::Avatar))
    } else if code == resonite::ASSET_SLOT {
        Some(SetupTab::Resonite(ResonitePage::Assets))
    } else {
        None
    }
}

/// The icon of a part of the setup, each its own (collapsed, the list is only icons).
pub fn icon(tab: SetupTab) -> widgets::Icon {
    match tab {
        SetupTab::Variants => widgets::Icon::Mesh,
        SetupTab::ShapeKeys => widgets::Icon::ShapeKey,
        SetupTab::Toggles => widgets::Icon::Toggle,
        SetupTab::PhysBones => widgets::Icon::Bone,
        SetupTab::Textures => widgets::Icon::Image,
        SetupTab::Resonite(ResonitePage::Avatar) => widgets::Icon::Avatar,
        SetupTab::Resonite(ResonitePage::Assets) => widgets::Icon::Package,
        SetupTab::Resonite(ResonitePage::Standards) => widgets::Icon::Setup,
        SetupTab::Link => widgets::Icon::Link,
    }
}

/// Warnings (not notes) of the open project, what the last build said included (as in the messages drawer), that can
/// be fixed in `tab` (all setup tabs when `None`).
pub fn badge_count(state: &AppState, tab: Option<SetupTab>) -> usize {
    let Some(open) = &state.project else {
        return 0;
    };
    let Some(derived) = &open.derived else {
        return 0;
    };
    let targets = open.targets();
    open.last_build
        .iter()
        .flat_map(|b| &b.warnings)
        .chain(&derived.warnings)
        .chain(&open.rule_warnings)
        .filter(|w| w.severity != Severity::Info && targets.shows_warning(w))
        .filter_map(|w| fix_tab(&w.code))
        .filter(|t| t.shown(targets) && tab.is_none_or(|x| x == *t))
        .count()
}

/// One row of the list: the icon, the name (cut where the list is too narrow for it), the badge; with the list
/// collapsed only the icon, with a dot for the badge. True when clicked.
fn entry(
    ui: &mut egui::Ui,
    state: &AppState,
    icon: widgets::Icon,
    text: &str,
    current: bool,
    count: usize,
) -> bool {
    if state.settings.setup_nav_collapsed {
        let mark = (count > 0).then(|| {
            let mut args = FluentArgs::new();
            args.set("count", count);
            state.i18n.tr_args("setup-nav-warnings", &args)
        });
        let width = theme::metrics(ui.ctx()).setup_nav_icon;
        return widgets::icon_item(ui, width, icon, text, current, mark.as_deref()).clicked();
    }
    ui.horizontal(|ui| {
        ui.add_space(INDENT);
        let r = ui
            .scope(|ui| {
                if count > 0 {
                    ui.set_max_width(ui.available_width() - 30.0);
                }
                widgets::nav_item(ui, icon, text, current)
            })
            .inner;
        if count > 0 {
            widgets::badge(ui, count, &state.i18n.tr("setup-badge-hint"));
        }
        r.clicked()
    })
    .inner
}

/// How far the list's entries are in from the group headings.
const INDENT: f32 = 8.0;

/// The narrowest and widest the list can be with its names, and the least the page beside it keeps (the list gives
/// way down to its narrowest).
const MIN_WIDTH: f32 = 180.0;
const MAX_WIDTH: f32 = 400.0;
const PAGE_MIN: f32 = 320.0;
/// The edge held left of the first collapses the list to its icons, right of the second brings the names back; apart,
/// so the list doesn't flicker between the two.
const COLLAPSE_AT: f32 = 110.0;
const EXPAND_AT: f32 = 130.0;
/// How wide the edge is to grab, and how far an arrow key moves it.
const GRAB_WIDTH: f32 = 8.0;
const KEY_STEP: f32 = 16.0;

fn widest(window: f32) -> f32 {
    (window - PAGE_MIN).clamp(MIN_WIDTH, MAX_WIDTH)
}

/// The width of the list's region in a window `window` wide: the dragged or the usual one, within the limits, or the
/// icons'.
pub fn width(settings: &Settings, window: f32, m: &Metrics) -> f32 {
    if settings.setup_nav_collapsed {
        m.setup_nav_icon + 2.0 * m.page_padding
    } else {
        let width = settings.setup_nav_width.unwrap_or(m.setup_nav_width);
        width.clamp(MIN_WIDTH, widest(window))
    }
}

/// The list's width with its edge held at `x` from its left; none: only the icons.
fn width_at(x: f32, collapsed: bool, window: f32) -> Option<f32> {
    let from = if collapsed { EXPAND_AT } else { COLLAPSE_AT };
    (x >= from).then(|| x.clamp(MIN_WIDTH, widest(window)))
}

/// The edge while it is held: where the pointer took it, from the edge, and the width set before, which a list let go
/// collapsed has again when it is expanded.
#[derive(Clone, Copy)]
struct Held {
    grab: f32,
    width: Option<f32>,
}

/// The right edge of the list's region `list`, in a window `window` wide: dragged, or moved with Left / Right while it
/// has the focus, it resizes, collapses and expands the list. A double-click puts the usual width back, or expands the
/// collapsed list. Saved once the edge is let go.
pub fn edge(ui: &mut egui::Ui, state: &mut AppState, list: egui::Rect, window: f32) {
    let id = egui::Id::unique("setup-nav-edge");
    let grab =
        egui::Rect::from_center_size(list.right_center(), egui::vec2(GRAB_WIDTH, list.height()));
    let r = ui.interact(grab, id, egui::Sense::click_and_drag());
    let label = state.i18n.tr("setup-nav-resize");
    r.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Splitter, ui.is_enabled(), &label)
    });
    let collapsed = state.settings.setup_nav_collapsed;
    let r = r
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_hint(state.i18n.tr(if collapsed {
            "setup-nav-expand-hint"
        } else {
            "setup-nav-resize-hint"
        }));
    let set = |s: &mut Settings, collapsed: bool, width: Option<f32>| {
        s.setup_nav_collapsed = collapsed;
        s.setup_nav_width = width;
        ui.ctx().request_repaint();
    };
    let mut held = ui.data(|d| d.get_temp::<Held>(id));
    let stored = state.settings.setup_nav_width;
    if r.dragged()
        && let Some(at) = r.interact_pointer_pos()
    {
        let h = *held.get_or_insert_with(|| Held {
            grab: ui.input(|i| i.pointer.press_origin()).unwrap_or(at).x - list.right(),
            width: stored,
        });
        let new = width_at(at.x - h.grab - list.left(), collapsed, window);
        set(&mut state.settings, new.is_none(), new.or(h.width));
    }
    let mut key_down = false;
    if r.has_focus() {
        // Left and Right are the edge's own, they don't hand the focus on
        let filter = egui::EventFilter {
            horizontal_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|mem| mem.set_focus_lock_filter(id, filter));
        let (left, right) = (egui::Key::ArrowLeft, egui::Key::ArrowRight);
        let steps = ui.input(|i| {
            key_down = i.key_down(left) || i.key_down(right);
            i.num_presses(right) as f32 - i.num_presses(left) as f32
        });
        if steps != 0.0 {
            held.get_or_insert(Held {
                grab: 0.0,
                width: stored,
            });
            let now = width(&state.settings, window, &theme::metrics(ui.ctx()));
            if collapsed {
                set(&mut state.settings, steps < 0.0, stored);
            } else if steps < 0.0 && now <= MIN_WIDTH {
                set(&mut state.settings, true, stored);
            } else {
                let new = (now + steps * KEY_STEP).clamp(MIN_WIDTH, widest(window));
                set(&mut state.settings, false, Some(new));
            }
        }
    }
    let double = r.double_clicked();
    if double {
        set(&mut state.settings, false, stored.filter(|_| collapsed));
    }
    if double || (held.is_some() && !r.dragged() && !key_down) {
        ui.data_mut(|d| d.remove::<Held>(id));
        state.save_settings();
    } else if let Some(h) = held {
        ui.data_mut(|d| d.insert_temp(id, h));
    }
    if r.hovered() || r.dragged() || r.has_focus() {
        ui.painter().vline(
            list.right() - 1.0,
            list.y_range(),
            egui::Stroke::new(2.0, theme::palette(ui).accent),
        );
    }
}

impl View for SetupNav {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        let targets = open.targets();
        let p = theme::palette(ui);
        if !state.setup_tab.shown(targets) {
            state.setup_tab = SetupTab::default();
        }
        let header = |ui: &mut egui::Ui, key: &str| {
            ui.add_space(4.0);
            let text = RichText::new(state.i18n.tr(key).to_uppercase()).small();
            if state.settings.setup_nav_collapsed {
                // a line as high as the heading, so the rows stay where they are
                let height = ui.text_style_height(&egui::TextStyle::Small).ceil();
                let (rect, r) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), height),
                    egui::Sense::hover(),
                );
                ui.painter().hline(
                    rect.x_range(),
                    rect.center().y,
                    egui::Stroke::new(1.0, p.line),
                );
                r.on_hover_hint(state.i18n.tr(key));
            } else {
                ui.label(text.color(p.muted));
            }
        };
        header(ui, "setup-group-avatar");
        let mut pick = None;
        let row = |ui: &mut egui::Ui, tab: SetupTab| {
            let text = state.i18n.tr(tab.key());
            let count = badge_count(state, Some(tab));
            let current = state.setup_tab == tab;
            entry(ui, state, icon(tab), &text, current, count).then_some(tab)
        };
        for tab in SetupTab::ALL {
            if !matches!(tab, SetupTab::Resonite(_) | SetupTab::Link) {
                pick = pick.or(row(ui, tab));
            }
        }
        if targets.has(Platform::Resonite) {
            ui.add_space(6.0);
            header(ui, "setup-group-resonite");
            for page in ResonitePage::ALL {
                pick = pick.or(row(ui, SetupTab::Resonite(page)));
            }
            // the live link (doc/resonite_link.md)
            pick = pick.or(row(ui, SetupTab::Link));
        }
        if let Some(t) = pick {
            state.setup_tab = t;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_width_keeps_within_its_limits() {
        let m = Metrics::default();
        let mut s = Settings::default();
        assert_eq!(width(&s, 1600.0, &m), m.setup_nav_width);
        s.setup_nav_width = Some(5000.0);
        assert_eq!(width(&s, 1600.0, &m), MAX_WIDTH);
        assert_eq!(width(&s, 600.0, &m), 600.0 - PAGE_MIN);
        assert_eq!(width(&s, 300.0, &m), MIN_WIDTH);
        s.setup_nav_width = Some(-1.0);
        assert_eq!(width(&s, 1600.0, &m), MIN_WIDTH);
        // between the two thresholds the list stays as it is
        for collapsed in [false, true] {
            assert_eq!(width_at(COLLAPSE_AT - 1.0, collapsed, 1600.0), None);
            assert_eq!(width_at(EXPAND_AT, collapsed, 1600.0), Some(MIN_WIDTH));
        }
        assert_eq!(width_at(120.0, true, 1600.0), None);
        assert_eq!(width_at(120.0, false, 1600.0), Some(MIN_WIDTH));
    }

    #[test]
    fn warnings_count_where_they_are_fixed() {
        assert_eq!(fix_tab("warn-assign-file-unused"), Some(SetupTab::Textures));
        assert_eq!(fix_tab("warn-uv-discard-empty"), Some(SetupTab::ShapeKeys));
        assert_eq!(
            fix_tab("warn-rules-physbone-unknown-bone"),
            Some(SetupTab::PhysBones)
        );
        assert_eq!(fix_tab("warn-export-clone-name"), Some(SetupTab::Variants));
        assert_eq!(fix_tab("warn-texture-unreadable"), None);
        // the Resonite writer's, where their setup is made (task 091)
        assert_eq!(
            fix_tab("warn-resonite-no-humanoid"),
            Some(SetupTab::Resonite(ResonitePage::Avatar))
        );
        assert_eq!(
            fix_tab("warn-resonite-driven-twice"),
            Some(SetupTab::Toggles)
        );
        assert_eq!(
            fix_tab("warn-resonite-chain-empty"),
            Some(SetupTab::PhysBones)
        );
        assert_eq!(
            fix_tab("warn-resonite-texture-unreadable"),
            Some(SetupTab::Textures)
        );
        // every Resonite warning has a place
        for code in avipack_core::resonite::codes::ALL {
            assert!(fix_tab(code).is_some(), "{code}");
        }
        let i18n = avipack_i18n::Localizer::new("en");
        let mut icons = Vec::new();
        for t in SetupTab::ALL {
            assert!(i18n.has(t.key()), "{}", t.key());
            // collapsed, only the icon tells the entries apart
            assert!(!icons.contains(&icon(t)), "{}", t.key());
            icons.push(icon(t));
        }
        for t in crate::state::ProjectTab::ALL {
            assert!(i18n.has(t.key()), "{}", t.key());
        }
    }
}
