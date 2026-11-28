//! Look of the app: the only place with colours, spacing and sizes.
//!
//! Views never write a colour or size literal: they use egui's style (set here by [`Theme::apply`]) or the
//! semantic colours from [`Theme::palette`] (e.g. `warning` for a warning line). Restyling the app means
//! editing this file only. The current values are egui's defaults; the real style is decided later.

use eframe::egui::{self, Color32, ThemePreference, Vec2};

/// Colours with a meaning, per light/dark mode.
#[derive(Clone, Debug)]
pub struct Palette {
    /// Selection, focused and highlighted elements.
    pub accent: Color32,
    /// Something went well / was matched (e.g. a texture assigned).
    pub success: Color32,
    /// Something the user should look at (e.g. a guess, a dropped setting).
    pub warning: Color32,
    /// Something that blocks generation (e.g. a missing input).
    pub error: Color32,
    /// Secondary text (hints, derived values).
    pub muted: Color32,
    /// Shade over the window while files are dragged over it.
    pub drop_overlay: Color32,
}

impl Palette {
    fn from_visuals(v: &egui::Visuals, success: Color32) -> Self {
        Self {
            accent: v.selection.bg_fill,
            success,
            warning: v.warn_fg_color,
            error: v.error_fg_color,
            muted: v.weak_text_color(),
            drop_overlay: v.extreme_bg_color.gamma_multiply(0.85),
        }
    }

    pub fn dark() -> Self {
        Self::from_visuals(&egui::Visuals::dark(), Color32::from_rgb(110, 200, 120))
    }

    pub fn light() -> Self {
        Self::from_visuals(&egui::Visuals::light(), Color32::from_rgb(30, 130, 50))
    }
}

/// Spacing and sizes.
#[derive(Clone, Debug)]
pub struct Metrics {
    /// Space between widgets.
    pub item_spacing: Vec2,
    /// Padding inside buttons.
    pub button_padding: Vec2,
    /// Default width of side panels.
    pub side_panel_width: f32,
    /// Global UI scale (1.0 = egui default).
    pub zoom: f32,
    /// Space between sections of a view.
    pub section_gap: f32,
    /// Width of the progress bar of a running step.
    pub progress_width: f32,
    /// Space between the cells of a label / value grid.
    pub grid_spacing: Vec2,
    /// Starting height of the bottom panel (warnings).
    pub bottom_panel_height: f32,
    /// Width of the severity column of the warnings list.
    pub severity_width: f32,
    /// Widest a dialog's text runs.
    pub dialog_width: f32,
    /// Edge of a texture thumbnail (logical points; decoded at this size times the pixel density).
    pub thumbnail_size: f32,
}

impl Default for Metrics {
    fn default() -> Self {
        let s = egui::Spacing::default();
        Self {
            item_spacing: s.item_spacing,
            button_padding: s.button_padding,
            side_panel_width: 280.0,
            zoom: 1.0,
            section_gap: 12.0,
            progress_width: 240.0,
            grid_spacing: Vec2::new(16.0, 8.0),
            bottom_panel_height: 180.0,
            severity_width: 64.0,
            thumbnail_size: 40.0,
            dialog_width: 460.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Theme {
    /// Dark, light, or follow the OS.
    pub mode: ThemePreference,
    pub dark: Palette,
    pub light: Palette,
    pub metrics: Metrics,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            mode: ThemePreference::System,
            dark: Palette::dark(),
            light: Palette::light(),
            metrics: Metrics::default(),
        }
    }
}

impl Theme {
    /// Applies the theme to egui's style (both the dark and the light variant).
    pub fn apply(&self, ctx: &egui::Context) {
        ctx.set_theme(self.mode);
        ctx.set_zoom_factor(self.metrics.zoom);
        for (theme, palette) in [
            (egui::Theme::Dark, &self.dark),
            (egui::Theme::Light, &self.light),
        ] {
            ctx.style_mut_of(theme, |style| {
                let v = &mut style.visuals;
                v.selection.bg_fill = palette.accent;
                v.hyperlink_color = palette.accent;
                v.warn_fg_color = palette.warning;
                v.error_fg_color = palette.error;
                v.weak_text_color = Some(palette.muted);
                style.spacing.item_spacing = self.metrics.item_spacing;
                style.spacing.button_padding = self.metrics.button_padding;
            });
        }
    }

    /// The semantic colours for the mode the UI is drawn in.
    pub fn palette(&self, ui: &egui::Ui) -> &Palette {
        if ui.visuals().dark_mode {
            &self.dark
        } else {
            &self.light
        }
    }
}
