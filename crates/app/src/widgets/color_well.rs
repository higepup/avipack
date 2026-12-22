//! The colour well (task 144, doc/ui/resonite_pages.md, the colour popup): a square in the current colour, crossed
//! without one, whose popup has egui's free picker and beside it Resonite's named colours as swatches. The one
//! colour picker of the app; the caller decides what a swatch stores (a slot its name, everything else its hex).

use crate::widgets::HintExt as _;
use avipack_core::colors::{NAMED_COLORS, NamedColor};
use eframe::egui::{
    self, Color32, Popup, PopupCloseBehavior, Response, RichText, Sense, Stroke, StrokeKind,
    TextFormat, Ui, WidgetInfo, accesskit::Role, vec2,
};

use super::{font, row_height};
use crate::theme;

/// Basic names in a row of the grid.
const BASIC_COLUMNS: usize = 7;

/// The well's texts, translated by the caller.
pub struct ColorWellText<'a> {
    /// What the colour is of ("Booper colour").
    pub name: &'a str,
    /// The current colour in words ("purple", "#8000ff", "No colour"), also shown on hover.
    pub value: &'a str,
    /// The heading over the swatches.
    pub named: &'a str,
    /// The popup's button that takes the colour away; none: no such button.
    pub no_color: Option<&'a str>,
    /// Set: the well can't be used, this says why on hover.
    pub disabled: Option<&'a str>,
}

/// What was picked in the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorPick {
    /// A swatch.
    Named(&'static NamedColor),
    /// The free picker.
    Free([u8; 3]),
    /// "No colour".
    Unset,
}

/// The square and its popup. `current` is the colour now, `marked` the name of the swatch shown as the current one.
pub fn color_well(
    ui: &mut Ui,
    current: Option<[u8; 3]>,
    marked: Option<&str>,
    text: &ColorWellText<'_>,
) -> Option<ColorPick> {
    let p = theme::palette(ui);
    let h = row_height(ui);
    let current = current.map(|[r, g, b]| Color32::from_rgb(r, g, b));
    let enabled = text.disabled.is_none();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, r) = ui.allocate_exact_size(vec2(h, h), sense);
    r.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ColorWell, enabled, text.name);
        info.current_text_value = Some(text.value.to_owned());
        info
    });
    if ui.is_rect_visible(rect) {
        let square = rect.shrink(3.0);
        let line = if !enabled {
            p.disabled
        } else if r.hovered() || r.has_focus() {
            p.accent
        } else {
            p.muted
        };
        let painter = ui.painter();
        match current {
            Some(c) => {
                let c = if enabled { c } else { c.gamma_multiply(0.4) };
                painter.rect_filled(square, 0.0, c);
            }
            None => {
                painter.line_segment(
                    [square.left_bottom(), square.right_top()],
                    Stroke::new(1.0, if enabled { p.muted } else { p.disabled }),
                );
            }
        }
        painter.rect_stroke(square, 0.0, Stroke::new(1.0, line), StrokeKind::Inside);
    }
    let r = r.on_hover_hint(text.disabled.unwrap_or(text.value));
    if !enabled {
        return None;
    }
    let mut picked = None;
    Popup::menu(&r)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    let before = current.unwrap_or(Color32::WHITE);
                    let mut c = before;
                    // egui also says "changed" for a rounding in its own colour space
                    if egui::color_picker::color_picker_color32(
                        ui,
                        &mut c,
                        egui::color_picker::Alpha::Opaque,
                    ) && c != before
                    {
                        picked = Some(ColorPick::Free([c.r(), c.g(), c.b()]));
                    }
                    if let Some(label) = text.no_color
                        && super::button(ui, label).clicked()
                    {
                        picked = Some(ColorPick::Unset);
                        ui.close();
                    }
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new(text.named).color(p.muted));
                    if let Some(c) = swatches(ui, marked) {
                        picked = Some(ColorPick::Named(c));
                    }
                });
            });
        });
    picked
}

/// The named colours: the basic names together, the palette with a row per group and a column per hue.
fn swatches(ui: &mut Ui, marked: Option<&str>) -> Option<&'static NamedColor> {
    let p = theme::palette(ui);
    let mut clicked = None;
    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
    let mut show = |ui: &mut Ui, c: &'static NamedColor| {
        if swatch(ui, c, marked == Some(c.name)).clicked() {
            clicked = Some(c);
        }
    };
    let basic: Vec<_> = NAMED_COLORS
        .iter()
        .filter(|c| c.group().is_none())
        .collect();
    for row in basic.chunks(BASIC_COLUMNS) {
        ui.horizontal(|ui| row.iter().for_each(|c| show(ui, c)));
    }
    ui.add_space(6.0);
    let groups = || NAMED_COLORS.chunk_by(|a, b| a.group() == b.group());
    let columns = groups()
        .filter(|g| g[0].group().is_some())
        .map(<[_]>::len)
        .max()
        .unwrap_or(0);
    for row in groups() {
        let Some(group) = row[0].group() else {
            continue;
        };
        ui.horizontal(|ui| {
            row.iter().for_each(|c| show(ui, c));
            // the group as the tag writes it, behind the longest row
            let cell = row_height(ui) + ui.spacing().item_spacing.x;
            ui.add_space(cell * (columns - row.len()) as f32);
            ui.label(RichText::new(group).color(p.muted));
        });
    }
    clicked
}

/// One swatch, `purple #8000ff` for screen readers and on hover; the marked one has a frame around it.
fn swatch(ui: &mut Ui, c: &NamedColor, marked: bool) -> Response {
    let p = theme::palette(ui);
    let h = row_height(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(h, h), Sense::click());
    let [red, green, blue] = c.rgb;
    let label = format!("{} #{red:02x}{green:02x}{blue:02x}", c.name);
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, marked, &label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let square = rect.shrink(3.0);
        painter.rect_filled(square, 0.0, Color32::from_rgb(red, green, blue));
        painter.rect_stroke(square, 0.0, Stroke::new(1.0, p.muted), StrokeKind::Inside);
        let frame = if r.hovered() || r.has_focus() {
            Some(p.accent)
        } else {
            marked.then_some(p.text)
        };
        if let Some(color) = frame {
            painter.rect_stroke(rect, 0.0, Stroke::new(2.0, color), StrokeKind::Inside);
        }
    }
    r.on_hover_hint(label)
}

/// How a slot's name is drawn in its colour: the real colour, on a backing when it can't be read on the window's
/// background (`theme::Palette::backing`); no colour: normal text.
pub fn name_format(ui: &Ui, color: Option<[u8; 3]>) -> TextFormat {
    let p = theme::palette(ui);
    let Some([r, g, b]) = color else {
        return TextFormat::simple(font(ui), p.text);
    };
    let color = Color32::from_rgb(r, g, b);
    let mut f = TextFormat::simple(font(ui), color);
    if let Some(back) = p.backing(color) {
        f.background = back;
    }
    f
}
