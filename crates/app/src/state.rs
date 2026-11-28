//! State shared by all views.

use avipack_i18n::{FALLBACK_LANGUAGE, Language, Localizer, available_languages};

use crate::theme::Theme;

pub struct AppState {
    pub i18n: Localizer,
    pub languages: Vec<Language>,
    pub theme: Theme,
    theme_changed: bool,
}

impl AppState {
    pub fn new() -> Self {
        // Language and theme are stored with the app settings once storage exists (task 002).
        Self {
            i18n: Localizer::new(FALLBACK_LANGUAGE),
            languages: available_languages(),
            theme: Theme::default(),
            theme_changed: false,
        }
    }

    /// Call after changing [`Self::theme`], so it is applied before the next frame is drawn.
    #[allow(dead_code)] // used once a settings view edits the theme
    pub fn mark_theme_changed(&mut self) {
        self.theme_changed = true;
    }

    pub fn take_theme_changed(&mut self) -> bool {
        std::mem::take(&mut self.theme_changed)
    }
}
