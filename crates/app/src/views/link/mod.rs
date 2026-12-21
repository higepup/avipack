//! The live link to Resonite (doc/resonite_link.md; doc/ui/in_world.md, task 121 and on): the page "In-world
//! avatar" under Platforms > Resonite in the setup list. It has its own state ([`state::LinkState`]) and strings
//! (`locales/en/link.ftl`) and uses `avipack-link`; the rest of the app does not know about either.

mod compare;
mod inline;
mod picker;
mod project;
mod refresh;
mod state;
mod summary;
mod sync;
mod world;

use std::time::Instant;

use avipack_i18n::FluentArgs;
use avipack_link::protocol::CHECKED_LINK_VERSION;
use avipack_link::{Lost, Session, State};
use eframe::egui::{self, RichText};

use super::View;
use crate::state::{AppState, SetupTab};
use crate::theme;
use crate::widgets::{self, Section};

pub use inline::Inline;
pub use state::LinkState;
use state::{parse_port, remember_port};

/// The page; drawn in the centre of the Avatar setup tab while its entry is picked.
#[derive(Default)]
pub struct LinkView {
    pub link: LinkState,
}

impl LinkView {
    /// Moves the connection along; called every frame by the app.
    pub fn update(&mut self, ctx: &egui::Context, state: &AppState) {
        self.link.update(ctx, state);
    }

    /// The hook the config pages draw the in-game values and Take / Send through (task 132).
    pub fn inline(&mut self) -> Inline<'_> {
        Inline::new(&mut self.link)
    }
}

impl View for LinkView {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        if state.setup_tab != SetupTab::Link || state.project.is_none() {
            return;
        }
        let p = theme::palette(ui);
        let m = theme::metrics(ui.ctx());
        let i18n = &state.i18n;
        let conn_state = self
            .link
            .connection
            .as_ref()
            .map_or(State::Disconnected, |c| c.state().clone());
        let mut connect = None;
        let mut disconnect = false;
        let mut text = self.link.port_text(state).clone();
        let mut open = None;
        Section::new(i18n.tr("link-title"))
            .tip(i18n.tr("link-title-hint"))
            .show(ui, |ui| {
                egui::Grid::new("link-connection")
                    .spacing(m.grid_spacing)
                    .show(ui, |ui| {
                        let l = ui.label(RichText::new(i18n.tr("link-port")).color(p.muted));
                        ui.horizontal(|ui| {
                            let port = parse_port(&text);
                            let typed = !text.trim().is_empty();
                            let r = widgets::text_field(
                                ui,
                                &mut text,
                                &i18n.tr("link-port-placeholder"),
                                80.0,
                                typed && port.is_none(),
                            )
                            .labelled_by(l.id);
                            let enter =
                                r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if matches!(conn_state, State::Disconnected) {
                                if widgets::primary(ui, port.is_some(), i18n.tr("link-connect"))
                                    .clicked()
                                    || (enter && port.is_some())
                                {
                                    connect = port;
                                }
                            } else {
                                if enter && port.is_some() && port != conn_state.port() {
                                    connect = port;
                                }
                                if widgets::button(ui, i18n.tr("link-disconnect")).clicked() {
                                    disconnect = true;
                                }
                            }
                            if typed && port.is_none() {
                                ui.label(
                                    RichText::new(i18n.tr("link-port-invalid")).color(p.warning),
                                );
                            }
                        });
                        ui.end_row();
                        ui.label(RichText::new(i18n.tr("link-state")).color(p.muted));
                        state_text(ui, i18n, &p, &conn_state);
                        ui.end_row();
                        // Always listed, so the page does not jump when they come in.
                        let session = conn_state.session();
                        for (key, value) in [
                            (
                                "link-resonite-version",
                                session.map(|s| s.resonite_version.as_str()),
                            ),
                            (
                                "link-link-version",
                                session.map(|s| s.resonite_link_version.as_str()),
                            ),
                        ] {
                            ui.label(RichText::new(i18n.tr(key)).color(p.muted));
                            match value {
                                Some(v) => ui.label(v),
                                None => ui.label(RichText::new("–").color(p.muted)),
                            };
                            ui.end_row();
                        }
                    });
                if let Some(s) = conn_state.session()
                    && !s.link_version_checked()
                {
                    let mut a = FluentArgs::new();
                    a.set("checked", CHECKED_LINK_VERSION);
                    ui.label(
                        RichText::new(i18n.tr_args("link-version-unchecked", &a)).color(p.warning),
                    );
                }
            });
        if let Some(session_id) = self.link.session_id() {
            ui.add_space(m.section_gap);
            if self.link.world.picked.is_some() {
                summary::show(ui, i18n, &mut self.link.world);
                ui.add_space(m.section_gap);
                if let Some(tab) =
                    compare::show(ui, state, &mut self.link.compare, &self.link.world)
                {
                    open = Some(tab);
                }
                // fresh counts when the page shows them (task 136)
                if self.link.compare.current(&self.link.world).is_some() {
                    self.link.show_item(ui.ctx(), refresh::Item::All);
                    inline::reread_marker(ui, i18n, self.link.marker(&refresh::Item::All));
                }
                ui.add_space(m.section_gap);
            }
            picker::show(ui, i18n, &mut self.link.world, &session_id);
        }
        ui.add_space(m.section_gap);
        Section::new(i18n.tr("link-conditions")).show(ui, |ui| {
            for key in [
                "link-condition-host",
                "link-condition-world",
                "link-condition-switch",
                "link-condition-same-pc",
                "link-condition-read-only",
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("·").color(p.muted));
                    ui.label(i18n.tr(key));
                });
            }
        });
        self.link.port_text = Some(text);
        if let Some(tab) = open {
            state.setup_tab = tab;
        }
        if let Some(port) = connect {
            remember_port(state, port);
            if let Some(c) = self.link.connection.as_mut() {
                c.connect(port);
            }
        }
        if disconnect && let Some(c) = self.link.connection.as_mut() {
            c.disconnect();
            self.link.world.clear();
        }
    }
}

/// The state in words, coloured by how it stands.
fn state_text(ui: &mut egui::Ui, i18n: &avipack_i18n::Localizer, p: &theme::Palette, s: &State) {
    let mut a = FluentArgs::new();
    if let Some(port) = s.port() {
        a.set("port", port.to_string());
    }
    let (text, color, detail) = match s {
        State::Disconnected => (i18n.tr("link-state-disconnected"), p.muted, None),
        State::Connecting { retry: false, .. } => {
            (i18n.tr_args("link-state-connecting", &a), p.text, None)
        }
        State::Connecting { retry: true, .. } => {
            (i18n.tr_args("link-state-retrying", &a), p.warning, None)
        }
        State::Connected { session, .. } => match session {
            Session::Waiting => (i18n.tr_args("link-state-waiting", &a), p.text, None),
            Session::Known(_) => (i18n.tr_args("link-state-connected", &a), p.success, None),
            Session::Unknown(e) => (
                i18n.tr_args("link-state-no-session", &a),
                p.warning,
                Some(e.to_string()),
            ),
        },
        State::Lost { why, retry_at, .. } => {
            let secs = retry_at
                .saturating_duration_since(Instant::now())
                .as_secs_f32()
                .ceil() as i64;
            a.set("seconds", secs);
            match why {
                Lost::Dropped(reason) => (
                    i18n.tr_args("link-state-dropped", &a),
                    p.warning,
                    reason.clone(),
                ),
                Lost::NotReached(reason) => (
                    i18n.tr_args("link-state-not-reached", &a),
                    p.warning,
                    reason.clone(),
                ),
            }
        }
    };
    let r = ui.label(RichText::new(text).color(color));
    if let Some(d) = detail {
        r.on_hover_text(d);
    }
}
