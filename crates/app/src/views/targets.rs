use avipack_core::config::Platform;
use eframe::egui;

use super::View;
use crate::state::AppState;

/// The platforms the project is built for (doc/ui.md, config: targets): one switch each, at least one on. A target
/// that is off hides its inputs, editors and warnings everywhere.
#[derive(Default)]
pub struct TargetsView;

/// The Fluent key of a platform's name.
pub fn platform_key(platform: Platform) -> &'static str {
    match platform {
        Platform::Unity => "platform-unity",
        Platform::Resonite => "platform-resonite",
    }
}

impl View for TargetsView {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        let targets = open.targets();
        let editable = state.job.is_none() && open.config_error.is_none();
        let mut change = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(state.i18n.tr("targets-heading"))
                .on_hover_text(state.i18n.tr("targets-hint"));
            for platform in Platform::ALL {
                let mut on = targets.has(platform);
                // The last platform that is on can't be turned off.
                let last = on && targets.platforms().count() == 1;
                let r = ui
                    .add_enabled(
                        editable && !last,
                        egui::Checkbox::new(&mut on, state.i18n.tr(platform_key(platform))),
                    )
                    .on_hover_text(state.i18n.tr("targets-hint"))
                    .on_disabled_hover_text(state.i18n.tr(if last {
                        "targets-last-one"
                    } else {
                        "targets-hint"
                    }));
                if r.changed() {
                    change = Some((platform, on));
                }
            }
        });
        ui.add_space(state.theme.metrics.section_gap);
        if let Some((platform, on)) = change {
            state.set_target(platform, on);
        }
    }
}
