use avipack_core::derived::Severity;
use eframe::egui::{self, RichText};

use super::View;
use crate::state::{AppState, SetupTab};
use crate::theme;
use crate::widgets;

/// The list of the Avatar setup's parts on its left, grouped under "Avatar" and "Platforms", each with a badge
/// for the warnings that can be fixed there (doc/ui.md, design: warnings).
#[derive(Default)]
pub struct SetupNav;

/// Where the warning with `code` can be fixed; none when it is not fixed in the setup (e.g. a file that can't be
/// read is fixed in the inputs).
pub fn fix_tab(code: &str) -> Option<SetupTab> {
    if code.starts_with("warn-assign-") || code.starts_with("warn-repack-") {
        Some(SetupTab::Textures)
    } else if code.starts_with("warn-uv-discard-")
        || matches!(
            code,
            "warn-rules-duplicate-key" | "warn-rules-no-visemes" | "warn-rules-visemes-partial"
        )
    {
        Some(SetupTab::ShapeKeys)
    } else if code.starts_with("warn-rules-physbone") {
        Some(SetupTab::PhysBones)
    } else if code.starts_with("warn-export-decimation") || code.starts_with("warn-export-clone") {
        Some(SetupTab::Variants)
    } else {
        None
    }
}

/// The icon of a part of the setup.
pub fn icon(tab: SetupTab) -> widgets::Icon {
    match tab {
        SetupTab::Variants => widgets::Icon::Mesh,
        SetupTab::ShapeKeys => widgets::Icon::ShapeKey,
        SetupTab::Toggles => widgets::Icon::Toggle,
        SetupTab::PhysBones => widgets::Icon::Bone,
        SetupTab::Textures => widgets::Icon::Image,
        SetupTab::Resonite => widgets::Icon::Avatar,
    }
}

/// Warnings (not notes) of the open project that can be fixed in `tab` (all setup tabs when `None`).
pub fn badge_count(state: &AppState, tab: Option<SetupTab>) -> usize {
    let Some(open) = &state.project else {
        return 0;
    };
    let Some(derived) = &open.derived else {
        return 0;
    };
    let targets = open.targets();
    derived
        .warnings
        .iter()
        .chain(&open.rule_warnings)
        .filter(|w| w.severity != Severity::Info && targets.shows_warning(w))
        .filter_map(|w| fix_tab(&w.code))
        .filter(|t| t.shown(targets) && tab.is_none_or(|x| x == *t))
        .count()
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
            ui.label(
                RichText::new(state.i18n.tr(key).to_uppercase())
                    .small()
                    .color(p.muted),
            );
        };
        header(ui, "setup-group-avatar");
        let mut pick = None;
        for tab in SetupTab::ALL {
            if tab == SetupTab::Resonite {
                if !tab.shown(targets) {
                    continue;
                }
                ui.add_space(6.0);
                header(ui, "setup-group-platforms");
            }
            let count = badge_count(state, Some(tab));
            let current = state.setup_tab == tab;
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let r = ui
                    .scope(|ui| {
                        if count > 0 {
                            ui.set_max_width(ui.available_width() - 30.0);
                        }
                        widgets::list_item_icon(
                            ui,
                            Some(icon(tab)),
                            &state.i18n.tr(tab.key()),
                            "",
                            current,
                        )
                    })
                    .inner;
                if r.clicked() {
                    pick = Some(tab);
                }
                if count > 0 {
                    widgets::badge(ui, count, &state.i18n.tr("setup-badge-hint"));
                }
            });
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
        let i18n = avipack_i18n::Localizer::new("en");
        for t in SetupTab::ALL {
            assert!(i18n.has(t.key()), "{}", t.key());
        }
        for t in crate::state::ProjectTab::ALL {
            assert!(i18n.has(t.key()), "{}", t.key());
        }
    }
}
