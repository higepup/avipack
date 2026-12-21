//! The slot picker (task 127, doc/ui/resonite_pages.md, the slot picker): `[colour][slot ▾] / [path]`, the one control for every
//! place that picks where a NEW slot goes or a TARGET something is added to. A slot only referenced keeps the plain
//! [`Dropdown`].
//!
//! - colour: a square in the colour of the slot the picker makes (Resonite's rich text tag on its name); empty
//!   (a crossed square) for none. A click opens egui's colour picker and "No colour". Shown only while the picker
//!   makes a slot: always for a new slot, for a target while its path is not empty
//! - slot: a searchable dropdown of the avatar's slots (the caller's entries)
//! - path: the slots below the picked one, `/` between levels; missing ones are made when the package is written
//! - under the row: for a new slot an error while the path is empty (its last part is the new slot's name), for a
//!   target an info note while the result is the avatar root (`root`)
//!
//! Generic over the slot value: the caller gives the entries, the shown text and its texts (translated).

use eframe::egui::{
    self, Color32, Popup, PopupCloseBehavior, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
    accesskit::Role, vec2,
};

use super::{Dropdown, MenuEntry, row_height, text_field};
use crate::theme;

/// What the picker places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotPickKind {
    /// A new slot: the path is required, its last part the new slot's name.
    NewSlot,
    /// A slot things are added to: the path may be empty (the picked slot itself).
    Target,
}

/// The picker's texts, translated by the caller.
pub struct SlotPickerText {
    /// What the picker is for, read out before each part ("Booper": "Booper colour", "Booper path").
    pub label: String,
    /// The colour square's name ("colour").
    pub color: String,
    /// The popup's button that takes the colour away.
    pub no_color: String,
    /// The path field's name ("path").
    pub path: String,
    /// The path field's placeholder.
    pub path_hint: String,
    /// Under a new slot's empty path.
    pub path_required: String,
    /// Under a target that is the avatar root.
    pub root_note: String,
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

    /// Draws the picker on `slot`, `suffix` (the path) and `color` (`#rrggbb`, `None` for no colour). Returns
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
                ui.horizontal(|ui| {
                    let empty = suffix_empty(suffix);
                    let makes = self.kind == SlotPickKind::NewSlot || !empty;
                    if makes {
                        changed |= color_square(ui, color, self.text);
                    }
                    changed |= Dropdown::new("slot", self.shown.clone())
                        .width(180.0)
                        .search_hint(self.text.search_hint.clone())
                        .show(ui, slot, self.entries);
                    ui.label(RichText::new("/").color(p.muted));
                    let name = format!("{} {}", self.text.label, self.text.path);
                    let l = ui.label("");
                    l.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
                    let warn = self.kind == SlotPickKind::NewSlot && empty;
                    let r =
                        text_field(ui, suffix, &self.text.path_hint, 150.0, warn).labelled_by(l.id);
                    changed |= r.changed();
                });
                let empty = suffix_empty(suffix);
                match self.kind {
                    SlotPickKind::NewSlot if empty => {
                        ui.label(RichText::new(&self.text.path_required).color(p.error));
                    }
                    SlotPickKind::Target if empty && slot == self.root => {
                        ui.label(RichText::new(&self.text.root_note).color(p.info));
                    }
                    _ => {}
                }
            });
        });
        changed
    }
}

/// Whether a path names no slot (only spaces and `/`).
fn suffix_empty(suffix: &str) -> bool {
    suffix.split('/').all(|p| p.trim().is_empty())
}

/// `#rrggbb` (or `rrggbb`) as a colour.
fn parse(hex: &str) -> Option<Color32> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some(Color32::from_rgb(b(0)?, b(2)?, b(4)?))
}

/// The colour square and its popup; whether the colour changed.
fn color_square(ui: &mut Ui, color: &mut Option<String>, text: &SlotPickerText) -> bool {
    let p = theme::palette(ui);
    let h = row_height(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(h, h), Sense::click());
    let current = color.as_deref().and_then(parse);
    let name = format!("{} {}", text.label, text.color);
    let value = current.map_or_else(|| text.no_color.clone(), |c| c.to_hex()[..7].to_owned());
    r.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ColorWell, true, &name);
        info.current_text_value = Some(value.clone());
        info
    });
    if ui.is_rect_visible(rect) {
        let square = rect.shrink(3.0);
        let line = if r.hovered() { p.accent } else { p.muted };
        let painter = ui.painter();
        match current {
            Some(c) => {
                painter.rect_filled(square, 0.0, c);
            }
            None => {
                painter.line_segment(
                    [square.left_bottom(), square.right_top()],
                    Stroke::new(1.0, p.muted),
                );
            }
        }
        painter.rect_stroke(square, 0.0, Stroke::new(1.0, line), StrokeKind::Inside);
    }
    let r = r.on_hover_text(&value);
    let mut changed = false;
    Popup::menu(&r)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let mut c = current.unwrap_or(Color32::WHITE);
            if egui::color_picker::color_picker_color32(
                ui,
                &mut c,
                egui::color_picker::Alpha::Opaque,
            ) {
                *color = Some(c.to_hex()[..7].to_owned());
                changed = true;
            }
            if super::button(ui, &text.no_color).clicked() {
                changed |= color.take().is_some();
                ui.close();
            }
        });
    changed
}
