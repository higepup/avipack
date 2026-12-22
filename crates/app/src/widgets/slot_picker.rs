//! The slot picker (task 127, doc/ui/resonite_pages.md, the slot picker): `[colour][slot ▾] / [name]`, the one control for every
//! place that picks where a NEW slot goes or a TARGET something is added to. A slot only referenced keeps the plain
//! [`Dropdown`].
//!
//! - colour: a square in the colour of the slot the picker makes (Resonite's rich text tag on its name); empty
//!   (a crossed square) for none. A click opens the colour popup ([`color_well`]: free picker, Resonite's named
//!   colours, "No colour"); a named colour is stored by its name (task 144). Disabled while the name is empty:
//!   there is no slot to colour
//! - slot: a searchable dropdown of the avatar's slots (the caller's entries)
//! - name: the slot below the picked one, `/` for deeper levels; missing ones are made when the package is written.
//!   Its last part, the slot the colour is for, is drawn in the colour
//! - at the end of the row a warning triangle while the avatar root (`root`) is picked and the name is empty
//! - under the row, for a new slot, an error while the name is empty
//!
//! All parts are always there (the triangle's place is kept free), so nothing moves while typing. In a narrow window
//! the slot and the name shrink, then the name goes on a second line, so the triangle stays in view (task 145).
//!
//! Generic over the slot value: the caller gives the entries, the shown text and its texts (translated).

use avipack_core::colors::{named_color, slot_rgb};
use avipack_core::config::suffix_parts;
use eframe::egui::{self, RichText, Sense, Ui, WidgetInfo, accesskit::Role, text::LayoutJob, vec2};

use super::{
    ColorPick, ColorWellText, Dropdown, ICON_WIDTH, Icon, MenuEntry, color_well, name_format,
    paint_icon, row_height, text_field_drawn,
};
use crate::theme;
use crate::widgets::HintExt as _;

/// The slot dropdown's and the name field's width, and the least they shrink to in a narrow window.
const SLOT_WIDTH: f32 = 180.0;
const SLOT_MIN: f32 = 90.0;
const NAME_WIDTH: f32 = 150.0;
const NAME_MIN: f32 = 70.0;
/// Kept free right of the row: the box's edge and the page's scroll bar.
const EDGE: f32 = 20.0;

/// What the picker places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotPickKind {
    /// A new slot: the name is required.
    NewSlot,
    /// A slot things are added to: the name may be empty (the picked slot itself).
    Target,
}

/// The picker's texts, translated by the caller.
pub struct SlotPickerText {
    /// What the picker is for, read out before each part ("Booper": "Booper colour", "Booper slot name").
    pub label: String,
    /// The colour square's name ("colour").
    pub color: String,
    /// The heading over the popup's named colours.
    pub named: String,
    /// The popup's button that takes the colour away.
    pub no_color: String,
    /// On hover over the square while the name is empty.
    pub color_disabled: String,
    /// The name field's name ("slot name").
    pub name: String,
    /// The name field's placeholder.
    pub name_hint: String,
    /// On hover over the name field.
    pub name_tip: String,
    /// Under a new slot's empty name.
    pub name_required: String,
    /// The triangle's text: the avatar root with an empty name.
    pub root_warning: String,
    /// The search field's placeholder in the slot dropdown.
    pub search_hint: String,
}

/// A slot picker; [`SlotPicker::show`] draws it.
pub struct SlotPicker<'a, T> {
    salt: egui::IdSalt,
    kind: SlotPickKind,
    entries: &'a [MenuEntry<T>],
    shown: String,
    root: &'a T,
    text: &'a SlotPickerText,
}

impl<'a, T: PartialEq + Clone> SlotPicker<'a, T> {
    /// `shown` is how the current slot reads, `root` the entry that is the avatar root.
    pub fn new(
        id_salt: impl egui::AsIdSalt,
        kind: SlotPickKind,
        entries: &'a [MenuEntry<T>],
        shown: impl Into<String>,
        root: &'a T,
        text: &'a SlotPickerText,
    ) -> Self {
        SlotPicker {
            salt: egui::IdSalt::new(id_salt),
            kind,
            entries,
            shown: shown.into(),
            root,
            text,
        }
    }

    /// Draws the picker on `slot`, `suffix` (the name) and `color` (a name or `#rrggbb`, `None` for no colour). Returns
    /// whether any of them changed.
    pub fn show(
        self,
        ui: &mut Ui,
        slot: &mut T,
        suffix: &mut String,
        color: &mut Option<String>,
    ) -> bool {
        let p = theme::palette(ui);
        let mut changed = false;
        ui.push_id(self.salt, |ui| {
            ui.vertical(|ui| {
                let room = room(ui) - fixed_width(ui);
                // too narrow for one line even at the least widths: the slash and the name go on a second one
                let split = room < SLOT_MIN + NAME_MIN;
                let name_width = (room - SLOT_WIDTH).clamp(NAME_MIN, NAME_WIDTH);
                let slot_width = (room - name_width).max(SLOT_MIN);
                let empty = suffix_empty(suffix);
                let mut name_part = |ui: &mut Ui, slot: &T, color: &Option<String>| {
                    ui.label(RichText::new("/").color(p.muted));
                    let name = format!("{} {}", self.text.label, self.text.name);
                    let l = ui.label("");
                    l.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
                    let warn = self.kind == SlotPickKind::NewSlot && empty;
                    let rgb = color.as_deref().and_then(slot_rgb);
                    let job = move |ui: &Ui, path: &str| path_job(ui, path, rgb);
                    let hint = &self.text.name_hint;
                    let r = text_field_drawn(ui, suffix, hint, name_width, warn, Some(&job))
                        .labelled_by(l.id)
                        .on_hover_hint(&self.text.name_tip);
                    let bare_root = slot == self.root && suffix_empty(suffix);
                    root_triangle(ui, bare_root.then_some(self.text.root_warning.as_str()));
                    r.changed()
                };
                ui.horizontal(|ui| {
                    changed |= color_square(ui, color, self.text, !empty);
                    changed |= Dropdown::new("slot", self.shown.clone())
                        .width(SLOT_WIDTH.min(slot_width))
                        .max_width(slot_width)
                        .search_hint(self.text.search_hint.clone())
                        .show(ui, slot, self.entries);
                    if !split {
                        changed |= name_part(ui, slot, color);
                    }
                });
                if split {
                    ui.horizontal(|ui| changed |= name_part(ui, slot, color));
                }
                if self.kind == SlotPickKind::NewSlot && suffix_empty(suffix) {
                    ui.label(RichText::new(&self.text.name_required).color(p.error));
                }
            });
        });
        changed
    }
}

/// The width from the cursor to the page's edge. Not `available_width`: in a table's cell that is the column's width
/// of the last frame, which would never grow again.
fn room(ui: &Ui) -> f32 {
    ui.clip_rect().right() - EDGE - ui.cursor().left()
}

/// What the row takes beside the slot and the name: the square, the slash, the triangle and the gaps.
fn fixed_width(ui: &Ui) -> f32 {
    let p = theme::palette(ui);
    let slash = ui
        .painter()
        .layout_no_wrap("/".to_owned(), super::font(ui), p.muted)
        .size()
        .x;
    // the name's hidden label has a gap too
    row_height(ui) + slash + ICON_WIDTH + 5.0 * ui.spacing().item_spacing.x
}

/// Whether a picker fits at its full width in the rest of this row; else it is better put on a row of its own.
pub fn slot_picker_fits(ui: &Ui) -> bool {
    room(ui) >= fixed_width(ui) + SLOT_WIDTH + NAME_WIDTH
}

/// The warning triangle at the end of the row, `text` on hover; none: its place is kept free.
fn root_triangle(ui: &mut Ui, text: Option<&str>) {
    let size = vec2(ICON_WIDTH, row_height(ui));
    let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
    let Some(text) = text else {
        return;
    };
    r.widget_info(|| WidgetInfo::labeled(Role::Image, true, text));
    if ui.is_rect_visible(rect) {
        let p = theme::palette(ui);
        paint_icon(ui.painter(), rect.center(), Icon::Warning, p.warning, p.bg);
    }
    r.on_hover_hint(text);
}

/// Whether a path names no slot (only spaces and `/`).
fn suffix_empty(suffix: &str) -> bool {
    suffix.split('/').all(|p| p.trim().is_empty())
}

/// The path as drawn: its last part, the slot that gets the colour's tag, in that colour (task 144).
fn path_job(ui: &Ui, path: &str, color: Option<[u8; 3]>) -> LayoutJob {
    let name = suffix_parts(path).last().map_or(0..0, |n| {
        // the parts are slices of the path
        let start = n.as_ptr() as usize - path.as_ptr() as usize;
        start..start + n.len()
    });
    let plain = name_format(ui, None);
    let mut job = LayoutJob::default();
    job.append(&path[..name.start], 0.0, plain.clone());
    job.append(&path[name.clone()], 0.0, name_format(ui, color));
    job.append(&path[name.end..], 0.0, plain);
    job
}

/// The colour square and its popup; whether the colour changed. A swatch stores the colour's name, which is what the
/// slot's tag is written with, the free picker `#rrggbb`. Without a named slot (`named_slot`) it is disabled.
fn color_square(
    ui: &mut Ui,
    color: &mut Option<String>,
    text: &SlotPickerText,
    named_slot: bool,
) -> bool {
    let named = color.as_deref().and_then(named_color).map(|c| c.name);
    let rgb = color.as_deref().and_then(slot_rgb);
    let value = match (named, rgb) {
        (Some(name), _) => name.to_owned(),
        (None, Some(rgb)) => hex(rgb),
        (None, None) => text.no_color.clone(),
    };
    let well = ColorWellText {
        name: &format!("{} {}", text.label, text.color),
        value: &value,
        named: &text.named,
        no_color: Some(&text.no_color),
        disabled: (!named_slot).then_some(text.color_disabled.as_str()),
    };
    let new = match color_well(ui, rgb, named, &well) {
        None => return false,
        Some(ColorPick::Named(c)) => Some(c.name.to_owned()),
        Some(ColorPick::Free(rgb)) => Some(hex(rgb)),
        Some(ColorPick::Unset) => None,
    };
    let changed = *color != new;
    *color = new;
    changed
}

/// `#rrggbb`.
fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    #[test]
    fn only_the_last_path_part_is_coloured() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let plain = name_format(ui, None).color;
            let red = Color32::from_rgb(255, 0, 0);
            let parts = |path: &str| -> Vec<(String, Color32)> {
                let job = path_job(ui, path, Some([255, 0, 0]));
                assert_eq!(job.text, path, "the field's text itself is unchanged");
                job.sections
                    .iter()
                    .map(|s| {
                        let r = s.byte_range.start.0..s.byte_range.end.0;
                        (job.text[r].to_owned(), s.format.color)
                    })
                    .filter(|(t, _)| !t.is_empty())
                    .collect()
            };
            assert_eq!(
                parts("Ä/B b / "),
                [
                    ("Ä/".to_owned(), plain),
                    ("B b".to_owned(), red),
                    (" / ".to_owned(), plain)
                ]
            );
            assert_eq!(parts(" / "), [(" / ".to_owned(), plain)]);
        });
        out.textures_delta.clear();
    }
}
