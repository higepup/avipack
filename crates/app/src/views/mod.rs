//! Self-contained pieces of UI. A view draws into whatever `Ui` the layout gives it, reads and changes
//! [`AppState`], takes its strings from Fluent and its look from the theme (no colour or size literals).
//!
//! Adding a view: a module here, a [`ViewId`] variant (also in [`ViewId::ALL`]), a field in [`Views`],
//! then place it in `layout.rs`.

mod language_picker;
mod welcome;

use eframe::egui;

use crate::state::AppState;

pub trait View {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ViewId {
    LanguagePicker,
    Welcome,
}

impl ViewId {
    #[allow(dead_code)] // used by the layout test
    pub const ALL: &[ViewId] = &[ViewId::LanguagePicker, ViewId::Welcome];
}

#[derive(Default)]
pub struct Views {
    language_picker: language_picker::LanguagePicker,
    welcome: welcome::Welcome,
}

impl Views {
    pub fn get_mut(&mut self, id: ViewId) -> &mut dyn View {
        match id {
            ViewId::LanguagePicker => &mut self.language_picker,
            ViewId::Welcome => &mut self.welcome,
        }
    }
}
