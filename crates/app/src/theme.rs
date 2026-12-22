//! Look of the app: the only place with colours, spacing and sizes.
//!
//! The app uses the "TUI" look of the design (doc/ui/shell.md, design): monospace text, boxed sections with the title in
//! the top line, `[ … ]` buttons and dropdowns, square checkboxes, inverse video for the current tab or choice,
//! square corners, the purple accent. The custom controls that draw it are in [`crate::widgets`]; they read the
//! colours from the [`Palette`] this module stores in the egui context ([`Theme::apply`]).
//!
//! Views never write a colour or size literal: they use egui's style (set here), the widgets, or the semantic
//! colours from [`Theme::palette`] / [`palette`] (e.g. `warning` for a warning line).

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Shadow, Stroke, TextStyle, ThemePreference,
    Vec2,
};

/// Colours with a meaning, per light/dark mode.
#[derive(Clone, Debug)]
pub struct Palette {
    /// Window background, also behind section titles.
    pub bg: Color32,
    /// Lines: section boxes, separators, table rules.
    pub line: Color32,
    /// Normal text.
    pub text: Color32,
    /// Text on the accent colour (current tab, selected choice, slider fill).
    pub on_accent: Color32,
    /// Selection, focused and highlighted elements, the current tab.
    pub accent: Color32,
    /// Something went well / was matched (e.g. a texture assigned).
    pub success: Color32,
    /// Something the user should look at (e.g. a guess, a dropped setting).
    pub warning: Color32,
    /// Something that blocks generation (e.g. a missing input).
    pub error: Color32,
    /// Notes (info messages).
    pub info: Color32,
    /// Secondary text (hints, derived values), brackets around buttons.
    pub muted: Color32,
    /// What can't be used or is not part of something: greyed and struck through.
    pub disabled: Color32,
    /// Slider track, hovered menu row.
    pub field: Color32,
    /// Shade over the window while files are dragged over it.
    pub drop_overlay: Color32,
    /// The two squares of the checkerboard behind texture previews.
    pub checker: [Color32; 2],
    /// A value as it is in the game, next to the app's (the live link, task 132): #00c7ff in both modes.
    pub in_game: Color32,
}

/// The in-game values' colour (decided with the user, task 132).
const IN_GAME: Color32 = Color32::from_rgb(0x00, 0xc7, 0xff);

/// The lowest contrast (WCAG ratio) text in a colour of the user's keeps against the background without a backing.
const MIN_CONTRAST: f32 = 3.0;

/// WCAG contrast ratio of two opaque colours (1 to 21).
fn contrast(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        let c = egui::Rgba::from(c);
        0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
    };
    let (a, b) = (lum(a), lum(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Palette {
    /// What goes behind text in `color` (a slot's name in its colour, task 144) when it is too close to the
    /// background to read: the normal text's colour, light on dark and dark on light.
    pub fn backing(&self, color: Color32) -> Option<Color32> {
        (contrast(color, self.bg) < MIN_CONTRAST).then_some(self.text)
    }

    /// The design's colours (doc/mockups/style.css, `.app.tui`).
    pub fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x18, 0x18, 0x18),
            line: Color32::from_rgb(0x3d, 0x3d, 0x3d),
            text: Color32::from_rgb(0xd6, 0xd6, 0xd6),
            on_accent: Color32::WHITE,
            accent: Color32::from_rgb(0xa2, 0x59, 0xf0),
            success: Color32::from_rgb(0x5f, 0xcf, 0x86),
            warning: Color32::from_rgb(0xf0, 0xb5, 0x4a),
            error: Color32::from_rgb(0xf0, 0x6a, 0x6a),
            info: Color32::from_rgb(0x6a, 0xa8, 0xf0),
            muted: Color32::from_rgb(0x9e, 0x9e, 0x9e),
            disabled: Color32::from_rgb(0x5a, 0x5a, 0x5a),
            field: Color32::from_rgb(0x2a, 0x2a, 0x2a),
            drop_overlay: Color32::from_black_alpha(200),
            checker: [
                Color32::from_rgb(0x5a, 0x5a, 0x5a),
                Color32::from_rgb(0x3a, 0x3a, 0x3a),
            ],
            in_game: IN_GAME,
        }
    }

    /// The same look on a light background (the design only has a dark one).
    pub fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xf4, 0xf4, 0xf4),
            line: Color32::from_rgb(0xc4, 0xc4, 0xc4),
            text: Color32::from_rgb(0x22, 0x22, 0x22),
            on_accent: Color32::WHITE,
            accent: Color32::from_rgb(0x8a, 0x3f, 0xd8),
            success: Color32::from_rgb(0x1f, 0x80, 0x48),
            warning: Color32::from_rgb(0xa8, 0x6a, 0x00),
            error: Color32::from_rgb(0xc8, 0x3c, 0x3c),
            info: Color32::from_rgb(0x2a, 0x68, 0xb8),
            muted: Color32::from_rgb(0x6b, 0x6b, 0x6b),
            disabled: Color32::from_rgb(0xa8, 0xa8, 0xa8),
            field: Color32::from_rgb(0xe0, 0xe0, 0xe0),
            drop_overlay: Color32::from_white_alpha(210),
            checker: [
                Color32::from_rgb(0xcc, 0xcc, 0xcc),
                Color32::from_rgb(0xee, 0xee, 0xee),
            ],
            in_game: IN_GAME,
        }
    }
}

/// Spacing and sizes. The app's margins, used by every page (doc/ui/shell.md, margins): [`Self::page_padding`] around a
/// region's content, [`Self::section_gap`] between boxes in both directions ([`crate::widgets::gap`] stacks them),
/// [`Self::section_padding`] inside a box, [`Self::grid_spacing`] between a table's cells.
#[derive(Clone, Debug)]
pub struct Metrics {
    /// Text size of everything (one monospace size; titles are only stronger).
    pub text_size: f32,
    /// Size of small text (badges, tags).
    pub small_text_size: f32,
    /// Height of a control row (buttons, fields, sliders, segmented choices).
    pub row_height: f32,
    /// Space between widgets.
    pub item_spacing: Vec2,
    /// Global UI scale (1.0 = egui default).
    pub zoom: f32,
    /// Space between the boxes of a page: under each other, and between a list, its detail and the preview.
    pub section_gap: f32,
    /// Padding inside a section box.
    pub section_padding: f32,
    /// Padding around the content of a screen region (the bars: on their left and right).
    pub page_padding: f32,
    /// Padding above and below the content of a bar (title bar, tabs, messages, running step).
    pub bar_padding: f32,
    /// Width of the Avatar setup list on the left.
    pub setup_nav_width: f32,
    /// Edge of an icon's cell in the setup list collapsed to its icons, and the width of its collapse button.
    pub setup_nav_icon: f32,
    /// Width of the list in a list / detail split (variants, toggles, PhysBones).
    pub list_width: f32,
    /// Default width of a slider.
    pub slider_width: f32,
    /// Default width of a dropdown.
    pub dropdown_width: f32,
    /// Default width of a text field.
    pub field_width: f32,
    /// Edge of a checkbox.
    pub checkbox_size: f32,
    /// Width of the progress bar of a running step.
    pub progress_width: f32,
    /// Space between the cells of a label / value grid.
    pub grid_spacing: Vec2,
    /// Starting height of the open messages drawer.
    pub drawer_height: f32,
    /// Width of the severity column of the messages list.
    pub severity_width: f32,
    /// Widest a dialog's text runs.
    pub dialog_width: f32,
    /// Widest a hover hint's text runs, unless it would be too tall for the window.
    pub hint_width: f32,
    /// Edge of a texture thumbnail (logical points; decoded at this size times the pixel density).
    pub thumbnail_size: f32,
    /// Space between thumbnails side by side.
    pub thumbnail_gap: f32,
    /// Longer side of the texture preview in a thumbnail's hover tooltip (task 074).
    pub texture_preview_size: f32,
    /// The narrowest a page's preview gets beside its content (box included).
    pub preview_min_width: f32,
    /// The width a page's content needs beside a preview (the Bones page's two columns), which the preview gives it
    /// while it can; what is wider than its part scrolls sideways.
    pub content_width: f32,
    /// Width of the preview's wireframe lines.
    pub preview_line_width: f32,
    /// Width and height of a project card on the start screen.
    pub card_size: Vec2,
}

impl Metrics {
    /// Height of the title bar and of the tab bar under it: a control row and [`Self::bar_padding`] above and below.
    pub fn bar_height(&self) -> f32 {
        self.row_height + 2.0 * self.bar_padding
    }

    /// Width of the Avatar setup list's region, `collapsed` to its icons or not.
    pub fn setup_nav_width(&self, collapsed: bool) -> f32 {
        if collapsed {
            self.setup_nav_icon + 2.0 * self.page_padding
        } else {
            self.setup_nav_width
        }
    }
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            text_size: 13.0,
            small_text_size: 11.0,
            row_height: 22.0,
            item_spacing: Vec2::new(8.0, 5.0),
            zoom: 1.0,
            section_gap: 12.0,
            section_padding: 8.0,
            page_padding: 12.0,
            bar_padding: 6.0,
            setup_nav_width: 226.0,
            setup_nav_icon: 26.0,
            list_width: 240.0,
            slider_width: 120.0,
            dropdown_width: 150.0,
            field_width: 220.0,
            checkbox_size: 15.0,
            progress_width: 240.0,
            grid_spacing: Vec2::new(12.0, 5.0),
            drawer_height: 200.0,
            severity_width: 64.0,
            thumbnail_size: 22.0,
            thumbnail_gap: 4.0,
            texture_preview_size: 192.0,
            preview_min_width: 280.0,
            content_width: 1010.0,
            preview_line_width: 1.0,
            dialog_width: 460.0,
            hint_width: 420.0,
            card_size: Vec2::new(210.0, 104.0),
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

/// What [`Theme::apply`] keeps in the egui context for the widgets.
#[derive(Clone)]
struct Stored {
    dark: Arc<Palette>,
    light: Arc<Palette>,
    metrics: Arc<Metrics>,
}

fn stored_id() -> egui::Id {
    egui::Id::unique("avipack-theme")
}

/// The palette for the mode `ui` is drawn in, as stored by [`Theme::apply`] (the defaults before that).
pub fn palette(ui: &egui::Ui) -> Arc<Palette> {
    let stored = ui.ctx().data(|d| d.get_temp::<Stored>(stored_id()));
    let dark = ui.visuals().dark_mode;
    match stored {
        Some(s) if dark => s.dark,
        Some(s) => s.light,
        None if dark => Arc::new(Palette::dark()),
        None => Arc::new(Palette::light()),
    }
}

/// The metrics stored by [`Theme::apply`] (the defaults before that).
pub fn metrics(ctx: &egui::Context) -> Arc<Metrics> {
    ctx.data(|d| d.get_temp::<Stored>(stored_id()))
        .map_or_else(|| Arc::new(Metrics::default()), |s| s.metrics)
}

impl Theme {
    /// Applies the theme to egui's style (both the dark and the light variant) and stores the palettes and
    /// metrics for the widgets.
    pub fn apply(&self, ctx: &egui::Context) {
        ctx.set_theme(self.mode);
        ctx.set_zoom_factor(self.metrics.zoom);
        ctx.data_mut(|d| {
            d.insert_temp(
                stored_id(),
                Stored {
                    dark: Arc::new(self.dark.clone()),
                    light: Arc::new(self.light.clone()),
                    metrics: Arc::new(self.metrics.clone()),
                },
            )
        });
        let m = &self.metrics;
        for (theme, p) in [
            (egui::Theme::Dark, &self.dark),
            (egui::Theme::Light, &self.light),
        ] {
            ctx.style_mut_of(theme, |style| {
                // One monospace font for everything.
                let mono = |size| FontId::new(size, FontFamily::Monospace);
                style.text_styles = [
                    (TextStyle::Small, mono(m.small_text_size)),
                    (TextStyle::Body, mono(m.text_size)),
                    (TextStyle::Button, mono(m.text_size)),
                    (TextStyle::Heading, mono(m.text_size + 1.0)),
                    (TextStyle::Monospace, mono(m.text_size)),
                ]
                .into();
                let s = &mut style.spacing;
                s.item_spacing = m.item_spacing;
                s.button_padding = Vec2::new(4.0, 2.0);
                s.interact_size.y = m.row_height;
                s.combo_width = m.dropdown_width;
                s.text_edit_width = m.field_width;
                s.icon_width = m.checkbox_size;
                s.icon_width_inner = m.checkbox_size - 6.0;
                s.slider_width = m.slider_width;
                s.menu_margin = egui::Margin::same(3);
                s.window_margin = egui::Margin::same(10);

                let v = &mut style.visuals;
                v.panel_fill = p.bg;
                v.window_fill = p.bg;
                v.faint_bg_color = p.field;
                v.extreme_bg_color = p.bg;
                v.code_bg_color = p.field;
                v.window_stroke = Stroke::new(1.0, p.line);
                v.window_corner_radius = CornerRadius::ZERO;
                v.menu_corner_radius = CornerRadius::ZERO;
                // TUI menus and windows: a hard shadow, no blur.
                v.popup_shadow = Shadow {
                    offset: [4, 4],
                    blur: 0,
                    spread: 0,
                    color: Color32::from_black_alpha(if theme == egui::Theme::Dark {
                        255
                    } else {
                        60
                    }),
                };
                v.window_shadow = v.popup_shadow;
                v.selection.bg_fill = p.accent;
                v.selection.stroke = Stroke::new(1.0, p.on_accent);
                v.hyperlink_color = p.accent;
                v.warn_fg_color = p.warning;
                v.error_fg_color = p.error;
                v.weak_text_color = Some(p.muted);
                v.override_text_color = None;
                v.striped = false;
                v.indent_has_left_vline = false;
                let w = &mut v.widgets;
                for (state, fill, text) in [
                    (&mut w.noninteractive, p.bg, p.text),
                    (&mut w.inactive, p.field, p.text),
                    (&mut w.hovered, p.line, p.text),
                    (&mut w.active, p.accent, p.on_accent),
                    (&mut w.open, p.field, p.text),
                ] {
                    state.bg_fill = fill;
                    state.weak_bg_fill = fill;
                    state.corner_radius = CornerRadius::ZERO;
                    state.fg_stroke = Stroke::new(1.0, text);
                    state.expansion = 0.0;
                }
                w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
                w.inactive.bg_stroke = Stroke::new(1.0, p.muted);
                w.hovered.bg_stroke = Stroke::new(1.0, p.accent);
                w.active.bg_stroke = Stroke::new(1.0, p.accent);
                w.open.bg_stroke = Stroke::new(1.0, p.accent);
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
