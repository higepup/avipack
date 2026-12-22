//! The slot picker (task 127, doc/ui/resonite_pages.md, the slot picker): `[colour][slot ▾] / [path]`, the one control for every
//! place that picks where a NEW slot goes or a TARGET something is added to. A slot only referenced keeps the plain
//! [`Dropdown`].
//!
//! - colour: a square in the colour of the slot the picker makes (Resonite's rich text tag on its name); empty
//!   (a crossed square) for none. A click opens the colour popup ([`color_well`]: free picker, Resonite's named
//!   colours, "No colour"); a named colour is stored by its name (task 144). Shown only while the picker
//!   makes a slot: always for a new slot, for a target while its path is not empty
//! - slot: a searchable dropdown of the avatar's slots (the caller's entries)
//! - path: the slots below the picked one, `/` between levels; missing ones are made when the package is written.
//!   Its last part, the slot the colour is for, is drawn in the colour
//! - under the row: for a new slot an error while the path is empty (its last part is the new slot's name), for a
//!   target an info note while the result is the avatar root (`root`)
//!
//! Generic over the slot value: the caller gives the entries, the shown text and its texts (translated).

use avipack_core::colors::{named_color, slot_rgb};
use avipack_core::config::suffix_parts;
use eframe::egui::{self, RichText, Ui, WidgetInfo, accesskit::Role, text::LayoutJob};

use super::{
    ColorPick, ColorWellText, Dropdown, MenuEntry, color_well, name_format, text_field_drawn,
};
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
    /// The heading over the popup's named colours.
    pub named: String,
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

    /// Draws the picker on `slot`, `suffix` (the path) and `color` (a name or `#rrggbb`, `None` for no colour). Returns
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
                    let rgb = color.as_deref().and_then(slot_rgb);
                    let job = move |ui: &Ui, path: &str| path_job(ui, path, rgb);
                    let r =
                        text_field_drawn(ui, suffix, &self.text.path_hint, 150.0, warn, Some(&job))
                            .labelled_by(l.id);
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
/// slot's tag is written with, the free picker `#rrggbb`.
fn color_square(ui: &mut Ui, color: &mut Option<String>, text: &SlotPickerText) -> bool {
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
