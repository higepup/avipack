use avipack_core::derived::Severity;
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::View;
use avipack_core::config::Platform;

use crate::state::{AppState, ResonitePage, SetupTab};
use crate::theme;
use crate::widgets;

/// The list of the Avatar setup's parts on its left, grouped under "Avatar" and "Platforms", each with a badge
/// for the warnings that can be fixed there (doc/ui/shell.md, design: warnings). Resonite's pages are entries indented
/// under a "Resonite" heading that opens the first of them and shows their badges' sum (task 091).
///
/// The button at its top collapses it to its icons and back (task 142, [`crate::settings::Settings::setup_nav_collapsed`]):
/// the same rows at the same heights, the names on hover, a badge as a dot, the group headings as lines.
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

/// The icon of a part of the setup, each its own (collapsed, the list is only icons); Resonite's heading has
/// [`widgets::Icon::Globe`].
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

/// Warnings (not notes) of the open project that can be fixed in `tab` (all setup tabs when `None`).
pub fn badge_count(state: &AppState, tab: Option<SetupTab>) -> usize {
    badge_count_where(state, |t| tab.is_none_or(|x| x == t))
}

/// Warnings (not notes) of the open project that can be fixed on one of Resonite's pages: the heading's badge.
pub fn resonite_badge_count(state: &AppState) -> usize {
    badge_count_where(state, |t| matches!(t, SetupTab::Resonite(_)))
}

/// Warnings (not notes) of the open project, what the last build said included (as in the messages drawer), that
/// can be fixed in a shown entry `pick` accepts.
fn badge_count_where(state: &AppState, pick: impl Fn(SetupTab) -> bool) -> usize {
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
        .filter(|t| t.shown(targets) && pick(*t))
        .count()
}

/// One row of the list, `indent` from the left: the icon, the name, the badge; with the list collapsed only the icon,
/// with a dot for the badge. True when clicked.
fn entry(
    ui: &mut egui::Ui,
    state: &AppState,
    indent: f32,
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
        ui.add_space(indent);
        let r = ui
            .scope(|ui| {
                if count > 0 {
                    ui.set_max_width(ui.available_width() - 30.0);
                }
                widgets::list_item_icon(ui, Some(icon), text, "", current)
            })
            .inner;
        if count > 0 {
            widgets::badge(ui, count, &state.i18n.tr("setup-badge-hint"));
        }
        r.clicked()
    })
    .inner
}

/// How far the list's entries are in, and Resonite's pages further.
const INDENT: f32 = 8.0;
const PAGE_INDENT: f32 = 24.0;

/// The button that collapses the list to its icons and expands it; it stays where it is. True when clicked.
fn collapse_button(ui: &mut egui::Ui, state: &AppState) -> bool {
    let collapsed = state.settings.setup_nav_collapsed;
    let (icon, name) = if collapsed {
        (widgets::Icon::ExpandList, "setup-nav-expand")
    } else {
        (widgets::Icon::CollapseList, "setup-nav-collapse")
    };
    let width = theme::metrics(ui.ctx()).setup_nav_icon;
    let name = state.i18n.tr(name);
    widgets::icon_item(ui, width, icon, &name, false, None).clicked()
}

impl View for SetupNav {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        let targets = open.targets();
        let switch = collapse_button(ui, state);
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
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), height),
                    egui::Sense::hover(),
                );
                ui.painter().hline(
                    rect.x_range(),
                    rect.center().y,
                    egui::Stroke::new(1.0, p.line),
                );
            } else {
                ui.label(text.color(p.muted));
            }
        };
        header(ui, "setup-group-avatar");
        let mut pick = None;
        let row = |ui: &mut egui::Ui, tab: SetupTab, indent: f32| {
            let text = state.i18n.tr(tab.key());
            let count = badge_count(state, Some(tab));
            let current = state.setup_tab == tab;
            entry(ui, state, indent, icon(tab), &text, current, count).then_some(tab)
        };
        for tab in SetupTab::ALL {
            if !matches!(tab, SetupTab::Resonite(_) | SetupTab::Link) {
                pick = pick.or(row(ui, tab, INDENT));
            }
        }
        if targets.has(Platform::Resonite) {
            ui.add_space(6.0);
            header(ui, "setup-group-platforms");
            // The heading: not a page of its own, it opens the first one.
            let text = state.i18n.tr("setup-resonite");
            let count = resonite_badge_count(state);
            if entry(ui, state, INDENT, widgets::Icon::Globe, &text, false, count) {
                pick = Some(SetupTab::Resonite(ResonitePage::default()));
            }
            for page in ResonitePage::ALL {
                pick = pick.or(row(ui, SetupTab::Resonite(page), PAGE_INDENT));
            }
            // the live link (doc/resonite_link.md)
            pick = pick.or(row(ui, SetupTab::Link, PAGE_INDENT));
        }
        if let Some(t) = pick {
            state.setup_tab = t;
        }
        // only now: the region already has its width for this frame
        if switch {
            state.settings.setup_nav_collapsed = !state.settings.setup_nav_collapsed;
            state.save_settings();
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut icons = vec![widgets::Icon::Globe];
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
