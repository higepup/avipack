//! The live link's own state (doc/resonite_link.md): the connection, which lives as long as the app, and the port
//! the user typed, remembered in `settings.json` as `resoniteLinkPort` (kept through the settings' unknown
//! fields, so the shared settings code knows nothing of the link).

use std::sync::Arc;
use std::time::{Duration, Instant};

use avipack_link::Connection;
use avipack_link::socket::{Connector, WsConnector};
use eframe::egui;

use super::compare::Comparison;
use super::refresh::{Item, Marker, Refresher};
use super::world::World;
use crate::state::AppState;

/// The settings field that keeps the port.
const PORT_SETTING: &str = "resoniteLinkPort";

#[derive(Default)]
pub struct LinkState {
    /// Made on the first frame, when the repaint callback is known.
    pub connection: Option<Connection>,
    /// The connector the next connection uses; the real WebSocket when none is set (tests set the fake).
    connector: Option<Box<dyn Connector>>,
    /// The port field's text; `None` until it is filled from the settings.
    pub port_text: Option<String>,
    /// The avatar list and the picked avatar.
    pub world: World,
    /// The comparison of the picked avatar with the project.
    pub compare: Comparison,
    /// The targeted re-reads of what the pages show (task 136).
    pub refresh: Refresher,
}

impl LinkState {
    /// Uses `connector` from now on, dropping any connection (UI tests: the fake Resonite).
    #[cfg(test)]
    pub fn use_connector(&mut self, connector: Box<dyn Connector>) {
        self.connection = None;
        self.connector = Some(connector);
    }

    /// Moves the connection, the comparison and a sync along; runs every frame, whatever page is shown (the
    /// in-game values show on the module pages too, task 132).
    pub fn update(&mut self, ctx: &egui::Context, state: &AppState) {
        let connection = self.connection.get_or_insert_with(|| {
            let connector = self
                .connector
                .take()
                .unwrap_or_else(|| Box::new(WsConnector));
            let ctx = ctx.clone();
            Connection::new(connector, Arc::new(move || ctx.request_repaint()))
        });
        let now = Instant::now();
        self.refresh.frame();
        connection.update(now);
        let events = connection.take_events();
        self.world.on_events(&events);
        let completions = connection.take_completions();
        self.world.update(ctx, connection, completions);
        self.refresh.after_world(&mut self.world);
        self.compare.update(ctx, state, &mut self.world);
        // Sends what the readers (and a sync) asked for now rather than on the next frame.
        connection.update(now);
        if let Some(after) = connection.next_update(now) {
            // While retrying, also once a second for the countdown.
            ctx.request_repaint_after(after.min(Duration::from_secs(1)));
        }
    }

    /// A page draws `item` (task 136): on a new showing its ids are read again (see [`Refresher::show`]).
    pub fn show_item(&mut self, ctx: &egui::Context, item: Item) {
        if self.refresh.show(item, &mut self.world, &self.compare) {
            ctx.request_repaint();
            // the marker shows once the re-read takes a while
            ctx.request_repaint_after(super::refresh::MARKER_DELAY);
        }
    }

    /// What `item`'s marker says now.
    pub fn marker(&self, item: &Item) -> Option<Marker> {
        self.refresh.marker(item, &self.world)
    }

    /// The session's unique id, while connected and known.
    pub fn session_id(&self) -> Option<String> {
        self.connection
            .as_ref()?
            .state()
            .session()
            .map(|s| s.unique_session_id.clone())
    }

    /// The port field's text, filled from the settings the first time.
    pub fn port_text(&mut self, state: &AppState) -> &mut String {
        self.port_text.get_or_insert_with(|| {
            state
                .settings
                .other
                .get(PORT_SETTING)
                .and_then(serde_json::Value::as_u64)
                .map(|p| p.to_string())
                .unwrap_or_default()
        })
    }
}

/// Remembers `port` in the settings.
pub fn remember_port(state: &mut AppState, port: u16) {
    let value = serde_json::Value::from(port);
    if state.settings.other.get(PORT_SETTING) != Some(&value) {
        state.settings.other.insert(PORT_SETTING.into(), value);
        state.save_settings();
    }
}

/// Reads a port: a whole number from 1 to 65535, spaces around it ignored.
pub fn parse_port(text: &str) -> Option<u16> {
    let t = text.trim();
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<u16>().ok().filter(|p| *p != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports() {
        assert_eq!(parse_port(" 4242 "), Some(4242));
        assert_eq!(parse_port("65535"), Some(65535));
        assert_eq!(parse_port("0"), None);
        assert_eq!(parse_port("65536"), None);
        assert_eq!(parse_port("-1"), None);
        assert_eq!(parse_port("+1"), None);
        assert_eq!(parse_port(""), None);
        assert_eq!(parse_port("12a"), None);
    }
}
