use avipack_core::derived::Severity;
use eframe::egui::{self, RichText};

use super::View;
use avipack_core::config::Platform;

use crate::state::{AppState, ResonitePage, SetupTab};
use crate::theme;
use crate::widgets;

/// The list of the Avatar setup's parts on its left, grouped under "Avatar" and "Platforms", each with a badge
/// for the warnings that can be fixed there (doc/ui/shell.md, design: warnings). Resonite's pages are entries indented
/// under a "Resonite" heading that opens the first of them and shows their badges' sum (task 091).
#[derive(Default)]
pub struct SetupNav;

/// Where the warning with `code` can be fixed; none when it is not fixed in the setup (e.g. a file that can't be
/// read is fixed in the inputs). The Resonite writer's warnings count where the setup they are about is made:
/// a toggle's under Toggles, a chain's under PhysBones, the rig's on Resonite's Avatar page.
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
    } else {
        None
    }
}

/// The icon of a part of the setup; Resonite's heading has [`widgets::Icon::Avatar`].
pub fn icon(tab: SetupTab) -> widgets::Icon {
    match tab {
        SetupTab::Variants => widgets::Icon::Mesh,
        SetupTab::ShapeKeys => widgets::Icon::ShapeKey,
        SetupTab::Toggles => widgets::Icon::Toggle,
        SetupTab::PhysBones => widgets::Icon::Bone,
        SetupTab::Textures => widgets::Icon::Image,
        SetupTab::Resonite(ResonitePage::Avatar) => widgets::Icon::Bone,
        SetupTab::Resonite(ResonitePage::FirstPerson) => widgets::Icon::Mesh,
        SetupTab::Resonite(ResonitePage::Materials) => widgets::Icon::Image,
        SetupTab::Resonite(ResonitePage::Menu) => widgets::Icon::Folder,
        SetupTab::Resonite(ResonitePage::Standards) => widgets::Icon::Setup,
        SetupTab::Link => widgets::Icon::Avatar,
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

/// One row of the list, `indent` from the left: the icon, the name, the badge; true when clicked.
fn entry(
    ui: &mut egui::Ui,
    indent: f32,
    icon: widgets::Icon,
    text: &str,
    current: bool,
    count: usize,
    badge_hint: &str,
) -> bool {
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
            widgets::badge(ui, count, badge_hint);
        }
        r.clicked()
    })
    .inner
}

/// How far the list's entries are in, and Resonite's pages further.
const INDENT: f32 = 8.0;
const PAGE_INDENT: f32 = 24.0;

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
            ui.label(
                RichText::new(state.i18n.tr(key).to_uppercase())
                    .small()
                    .color(p.muted),
            );
        };
        let hint = state.i18n.tr("setup-badge-hint");
        header(ui, "setup-group-avatar");
        let mut pick = None;
        let row = |ui: &mut egui::Ui, tab: SetupTab, indent: f32| {
            let text = state.i18n.tr(tab.key());
            let count = badge_count(state, Some(tab));
            entry(
                ui,
                indent,
                icon(tab),
                &text,
                state.setup_tab == tab,
                count,
                &hint,
            )
            .then_some(tab)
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
            if entry(
                ui,
                INDENT,
                widgets::Icon::Avatar,
                &text,
                false,
                count,
                &hint,
            ) {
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
        for t in SetupTab::ALL {
            assert!(i18n.has(t.key()), "{}", t.key());
        }
        for t in crate::state::ProjectTab::ALL {
            assert!(i18n.has(t.key()), "{}", t.key());
        }
    }
}
