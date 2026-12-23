//! The controls of the TUI look (doc/ui/shell.md, design), drawn by hand on top of egui:
//! - [`button`] `[ text ]`, [`primary`] (filled), [`ghost`] (plain text), [`link`] (accent, `+ Add …`),
//!   [`close_button`] (`✕`)
//! - [`checkbox`]: a square box, filled inside when on; drag down a column of them to paint the new value
//! - [`seg`] / [`seg_toggles`]: a row of joined choices `[ a │ b ]`, the current one in inverse video ([`seg`]: drag
//!   down a column to paint it, [`painting`]); the toggles version switches each part on its own (the VRChat |
//!   Resonite switch)
//! - [`Dropdown`]: `[ name ▾ ]` with a boxed menu, optional search, groups, notes and greyed items
//! - [`slider`]: a square slider with a plain fill; drag to change, click to type (keeps its size while typed in)
//! - [`Fold`]: a part that folds, with an optional (mixed) checkbox, for nesting without boxes in boxes
//! - [`Section`]: a box with its title set into the top line, optionally collapsible (`▸` / `▾`)
//! - [`tip`] (ⓘ with the text on hover), [`tag`], [`badge`], [`chip`] (● / ○), [`list_item`] (its layout:
//!   [`list_row_layout`]), [`icon_button`] (`[ ▴ ]`), [`text_field`]
//! - [`removable_chip`] (a name in a thin box with a `✕`: one of a short list of names)
//! - [`filter_chip`] (a coloured dot and a count that switch a kind of message on and off), [`chevron`] (`▸` / `▾`)
//! - [`HintExt`]: the text shown on hover, with paragraphs and lists (task 146): `widgets/hint.rs`
//! - [`tree_row`] (icon, name and `(n)`, no `▸` on the picked row), [`command_row`] (a right-click menu row with
//!   an icon and its key), [`Icon`], [`paint_drop`] (where a dragged row lands): `widgets/tree.rs`
//! - [`SlotPicker`]: `[colour][slot ▾] / [name]`, where a new slot goes or what things are added to (task 127):
//!   `widgets/slot_picker.rs`
//! - [`color_well`]: the colour square whose popup has the free picker and Resonite's named colours (task 144):
//!   `widgets/color_well.rs`
//! - [`Rows`]: the rows of a list that can get long, only those in view built (task 154): `widgets/rows.rs`
//! - [`ScrollAreaExt`]: how every scroll area is shown, so the middle mouse button scrolls it too (task 164):
//!   `widgets/autoscroll.rs`
//!
//! Every control reports its role, label and value to AccessKit (screen readers and the kittest UI tests), with
//! the plain text as label (no brackets or glyphs). Colours and sizes come from the theme ([`crate::theme`]).

mod autoscroll;
mod color_well;
mod hint;
mod rows;
mod slot_picker;
mod tree;
pub use autoscroll::{ScrollAreaExt, install as install_autoscroll, own_middle_button};
#[cfg(test)]
pub use autoscroll::{anchor as autoscroll_anchor, areas as autoscroll_areas};
pub use color_well::{ColorPick, ColorWellText, color_well, name_format};
pub use hint::{HintExt, plain as plain_hint, with_list as hint_list};
#[cfg(test)]
pub use rows::built as built_rows;
pub use rows::{MARGIN as ROWS_MARGIN, Rows, take_shift as take_rows_shift};
pub use slot_picker::{SlotPickKind, SlotPicker, SlotPickerText, slot_picker_fits};
pub use tree::{
    Detail, DropMark, ICON_WIDTH, Icon, TreeRowState, command_row, icon_link, paint_drop,
    paint_icon, tree_detail_column, tree_row, tree_row_text, tree_row_text_end,
};

use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, TextStyle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText, accesskit,
    accesskit::Role, pos2, text::LayoutJob, vec2,
};

use crate::theme::{self, Palette};

pub(crate) fn font(ui: &Ui) -> FontId {
    TextStyle::Body.resolve(ui.style())
}

pub(crate) fn row_height(ui: &Ui) -> f32 {
    theme::metrics(ui.ctx()).row_height
}

/// A layout job of `(text, colour)` parts in the body font.
fn job(ui: &Ui, parts: &[(&str, Color32)]) -> LayoutJob {
    let font = font(ui);
    let mut job = LayoutJob::default();
    for (t, c) in parts {
        job.append(t, 0.0, egui::TextFormat::simple(font.clone(), *c));
    }
    job
}

/// Text colour of a control in its state.
fn text_color(p: &Palette, enabled: bool, hovered: bool) -> Color32 {
    if !enabled {
        p.disabled
    } else if hovered {
        p.accent
    } else {
        p.text
    }
}

// ---------------------------------------------------------------- buttons

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Bracketed,
    Primary,
    Ghost,
    Link,
    /// `[ text ]` in the error colour: deletes something.
    Danger,
}

fn button_impl(ui: &mut Ui, text: &str, kind: ButtonKind, enabled: bool) -> Response {
    button_labelled(ui, text, kind, enabled, text, None)
}

/// A button showing `text` that screen readers read as `label`, with `icon` before the text (inside the brackets).
fn button_labelled(
    ui: &mut Ui,
    text: &str,
    kind: ButtonKind,
    enabled: bool,
    label: &str,
    icon: Option<Icon>,
) -> Response {
    let p = theme::palette(ui);
    let height = row_height(ui);
    let (pre, post) = match kind {
        ButtonKind::Bracketed | ButtonKind::Primary | ButtonKind::Danger => ("[ ", " ]"),
        ButtonKind::Link => ("+ ", ""),
        ButtonKind::Ghost => ("", ""),
    };
    let measure = ui.painter().layout_job(job(
        ui,
        &[
            (pre, Color32::WHITE),
            (text, Color32::WHITE),
            (post, Color32::WHITE),
        ],
    ));
    let pad = if kind == ButtonKind::Primary {
        6.0
    } else {
        2.0
    };
    let icon_w = if icon.is_some() {
        tree::ICON_WIDTH
    } else {
        0.0
    };
    let size = vec2(measure.size().x + 2.0 * pad + icon_w, height);
    // Drag too, so pressing a part starts a paint (see `seg`) instead of scrolling the list it is in.
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        let (bracket, main) = match kind {
            ButtonKind::Primary if enabled => {
                ui.painter().rect_filled(rect, 0.0, p.accent);
                (p.on_accent, p.on_accent)
            }
            ButtonKind::Primary => {
                ui.painter().rect_filled(rect, 0.0, p.field);
                (p.disabled, p.disabled)
            }
            ButtonKind::Bracketed => (p.muted, text_color(&p, enabled, hovered)),
            ButtonKind::Ghost => {
                let c = if !enabled {
                    p.disabled
                } else if hovered {
                    p.text
                } else {
                    p.muted
                };
                (c, c)
            }
            ButtonKind::Link => {
                let c = if !enabled {
                    p.disabled
                } else if hovered {
                    p.text
                } else {
                    p.accent
                };
                (c, c)
            }
            ButtonKind::Danger if !enabled => (p.disabled, p.disabled),
            ButtonKind::Danger if hovered => {
                ui.painter().rect_filled(rect, 0.0, p.error);
                (p.on_accent, p.on_accent)
            }
            ButtonKind::Danger => (p.error, p.error),
        };
        match icon {
            None => {
                let galley = ui
                    .painter()
                    .layout_job(job(ui, &[(pre, bracket), (text, main), (post, bracket)]));
                let pos = pos2(rect.left() + pad, rect.center().y - galley.size().y / 2.0);
                ui.painter().galley(pos, galley, main);
            }
            Some(icon) => {
                let first = ui.painter().layout_job(job(ui, &[(pre, bracket)]));
                let pos = pos2(rect.left() + pad, rect.center().y - first.size().y / 2.0);
                let after = pos.x + first.size().x;
                ui.painter().galley(pos, first, main);
                // what the icon is drawn on (the plus of an "add" icon is set into it)
                let bg = match kind {
                    ButtonKind::Primary if enabled => p.accent,
                    ButtonKind::Primary => p.field,
                    ButtonKind::Danger if hovered => p.error,
                    _ => p.bg,
                };
                tree::paint_icon(
                    ui.painter(),
                    pos2(after + (tree::ICON_WIDTH - 4.0) / 2.0, rect.center().y),
                    icon,
                    main,
                    bg,
                );
                let rest = ui
                    .painter()
                    .layout_job(job(ui, &[(text, main), (post, bracket)]));
                let pos = pos2(after + icon_w, rect.center().y - rest.size().y / 2.0);
                ui.painter().galley(pos, rest, main);
            }
        }
        if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
    }
    response
}

/// `[ text ]`.
pub fn button(ui: &mut Ui, text: impl AsRef<str>) -> Response {
    button_impl(ui, text.as_ref(), ButtonKind::Bracketed, ui.is_enabled())
}

/// `[ icon text ]`.
pub fn button_icon(ui: &mut Ui, icon: Icon, text: impl AsRef<str>) -> Response {
    let text = text.as_ref();
    let enabled = ui.is_enabled();
    button_labelled(ui, text, ButtonKind::Bracketed, enabled, text, Some(icon))
}

/// [`primary`] with an icon before the text.
pub fn primary_icon(ui: &mut Ui, enabled: bool, icon: Icon, text: impl AsRef<str>) -> Response {
    let text = text.as_ref();
    let enabled = enabled && ui.is_enabled();
    button_labelled(ui, text, ButtonKind::Primary, enabled, text, Some(icon))
}

/// [`ghost`] with an icon before the text.
pub fn ghost_icon(ui: &mut Ui, icon: Icon, text: impl AsRef<str>) -> Response {
    let text = text.as_ref();
    let enabled = ui.is_enabled();
    button_labelled(ui, text, ButtonKind::Ghost, enabled, text, Some(icon))
}

/// [`danger`] with an icon before the text.
pub fn danger_icon(ui: &mut Ui, icon: Icon, text: impl AsRef<str>) -> Response {
    let text = text.as_ref();
    let enabled = ui.is_enabled();
    button_labelled(ui, text, ButtonKind::Danger, enabled, text, Some(icon))
}

/// `[ text ]`, greyed out and not clickable when `enabled` is false.
pub fn button_enabled(ui: &mut Ui, enabled: bool, text: impl AsRef<str>) -> Response {
    button_impl(
        ui,
        text.as_ref(),
        ButtonKind::Bracketed,
        enabled && ui.is_enabled(),
    )
}

/// [`button_enabled`] that screen readers read as `label`.
pub fn button_enabled_labelled(ui: &mut Ui, enabled: bool, text: &str, label: &str) -> Response {
    let enabled = enabled && ui.is_enabled();
    button_labelled(ui, text, ButtonKind::Bracketed, enabled, label, None)
}

/// The width of a [`button`] with `text`.
pub fn button_width(ui: &Ui, text: &str) -> f32 {
    let text = [
        ("[ ", Color32::WHITE),
        (text, Color32::WHITE),
        (" ]", Color32::WHITE),
    ];
    ui.painter().layout_job(job(ui, &text)).size().x + 4.0
}

/// The main action of a screen: `[ text ]` on the accent colour.
pub fn primary(ui: &mut Ui, enabled: bool, text: impl AsRef<str>) -> Response {
    button_impl(
        ui,
        text.as_ref(),
        ButtonKind::Primary,
        enabled && ui.is_enabled(),
    )
}

/// A quiet button: plain muted text (Settings, Delete, Show).
pub fn ghost(ui: &mut Ui, text: impl AsRef<str>) -> Response {
    button_impl(ui, text.as_ref(), ButtonKind::Ghost, ui.is_enabled())
}

/// A delete action: `[ text ]` in the error colour, filled with it on hover.
pub fn danger(ui: &mut Ui, text: impl AsRef<str>) -> Response {
    button_impl(ui, text.as_ref(), ButtonKind::Danger, ui.is_enabled())
}

/// [`danger`] in a list with one per row: `label` says which one it deletes, for screen readers and on hover.
pub fn danger_labelled(ui: &mut Ui, text: impl AsRef<str>, label: &str) -> Response {
    let enabled = ui.is_enabled();
    button_labelled(ui, text.as_ref(), ButtonKind::Danger, enabled, label, None)
        .on_hover_hint(label)
}

/// An "add" action in the accent colour: `＋ text`.
pub fn link(ui: &mut Ui, enabled: bool, text: impl AsRef<str>) -> Response {
    button_impl(
        ui,
        text.as_ref(),
        ButtonKind::Link,
        enabled && ui.is_enabled(),
    )
}

/// `✕`, labelled `label` for screen readers and on hover.
pub fn close_button(ui: &mut Ui, label: &str) -> Response {
    let p = theme::palette(ui);
    let enabled = ui.is_enabled();
    let size = vec2(row_height(ui) * 0.8, row_height(ui));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let c = text_color(&p, enabled, response.hovered());
        let r = rect.width().min(rect.height()) * 0.2;
        let c0 = rect.center();
        let stroke = Stroke::new(1.2, c);
        ui.painter()
            .line_segment([c0 + vec2(-r, -r), c0 + vec2(r, r)], stroke);
        ui.painter()
            .line_segment([c0 + vec2(-r, r), c0 + vec2(r, -r)], stroke);
    }
    response.on_hover_hint(label)
}

// ---------------------------------------------------------------- checkbox

/// A tab (role Tab): an icon and its text, the current one in inverse video, a frame while focused. The project's
/// tabs (doc/ui/shell.md).
pub fn tab_icon(ui: &mut Ui, text: &str, icon: Option<Icon>, current: bool) -> Response {
    let p = theme::palette(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::TextStyle::Body.resolve(ui.style()),
        egui::Color32::PLACEHOLDER,
    );
    let icon_w = if icon.is_some() { ICON_WIDTH } else { 0.0 };
    let size = vec2(galley.size().x + 20.0 + icon_w, row_height(ui));
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Tab, true, current, text));
    let fg = if current {
        ui.painter().rect_filled(rect, 0.0, p.accent);
        p.on_accent
    } else if r.hovered() {
        p.text
    } else {
        p.muted
    };
    let left = rect.left() + 10.0;
    if let Some(icon) = icon {
        let bg = if current { p.accent } else { p.bg };
        paint_icon(
            ui.painter(),
            egui::pos2(left + (icon_w - 4.0) / 2.0, rect.center().y),
            icon,
            fg,
            bg,
        );
    }
    ui.painter().galley(
        egui::pos2(left + icon_w, rect.center().y - galley.size().y / 2.0),
        galley,
        fg,
    );
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, p.accent),
            egui::StrokeKind::Inside,
        );
    }
    r
}

/// A square checkbox, filled inside when on. Returns the response; `changed()` when clicked.
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: impl AsRef<str>) -> Response {
    checkbox_enabled(ui, true, on, text)
}

/// [`checkbox`], greyed out when `enabled` is false.
pub fn checkbox_enabled(
    ui: &mut Ui,
    enabled: bool,
    on: &mut bool,
    text: impl AsRef<str>,
) -> Response {
    let text = text.as_ref();
    checkbox_kind(ui, enabled, on, text, text)
}

/// [`checkbox_enabled`]; a drag paints over the boxes of the same `kind` in the same column.
fn checkbox_kind(ui: &mut Ui, enabled: bool, on: &mut bool, text: &str, kind: &str) -> Response {
    let p = theme::palette(ui);
    let m = theme::metrics(ui.ctx());
    let enabled = enabled && ui.is_enabled();
    let box_size = m.checkbox_size;
    let gap = if text.is_empty() { 0.0 } else { 6.0 };
    // Long labels wrap to the space there is.
    let wrap = (ui.available_width() - box_size - gap).max(40.0);
    let galley = (!text.is_empty()).then(|| {
        ui.painter()
            .layout(text.to_owned(), font(ui), Color32::PLACEHOLDER, wrap)
    });
    let width = box_size + gap + galley.as_ref().map_or(0.0, |g| g.size().x);
    let height = galley
        .as_ref()
        .map_or(m.row_height, |g| g.size().y.max(m.row_height));
    // Drag too: pressing a box and dragging up or down paints its new value over the boxes with the same label in
    // the same column (doc/ui/shell.md, drag to paint), like the joined choices of [`seg`].
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), sense);
    // A pointer press flips the box at once (and starts a paint); the click its release makes is then not a second
    // flip. A click without a press (keyboard, screen reader) flips it.
    let flipped = response.id.with("flipped-on-press");
    let mut pressed = None;
    if enabled && response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed())
    {
        *on = !*on;
        response.mark_changed();
        pressed = Some(usize::from(*on));
        ui.ctx().data_mut(|d| d.insert_temp(flipped, true));
    } else if response.clicked() {
        if ui
            .ctx()
            .data_mut(|d| d.remove_temp::<bool>(flipped))
            .is_none()
        {
            *on = !*on;
            response.mark_changed();
        }
    } else if !ui.input(|i| i.pointer.primary_down()) {
        ui.ctx().data_mut(|d| d.remove::<bool>(flipped));
    }
    let kind = egui::Id::unique(("checkbox-paint", kind));
    if let Some(v) = paint_target(ui, rect, kind, pressed, |_| enabled)
        && *on != (v == 1)
    {
        *on = v == 1;
        response.mark_changed();
    }
    let value = *on;
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, value, text));
    if ui.is_rect_visible(rect) {
        let b = Rect::from_min_size(
            pos2(rect.left(), rect.top() + (m.row_height - box_size) / 2.0),
            Vec2::splat(box_size),
        );
        let hovered = enabled && response.hovered();
        let edge = if !enabled {
            p.disabled
        } else if value || hovered {
            p.accent
        } else {
            p.muted
        };
        ui.painter()
            .rect_stroke(b, 0.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        if value {
            let fill = if enabled { p.accent } else { p.disabled };
            ui.painter().rect_filled(b.shrink(3.0), 0.0, fill);
        }
        if let Some(g) = galley {
            let color = if enabled { p.text } else { p.disabled };
            let pos = pos2(b.right() + gap, rect.center().y - g.size().y / 2.0);
            ui.painter().galley(pos, g, color);
        }
    }
    response
}

// ---------------------------------------------------------------- segmented choices

/// One part of a segmented choice.
pub struct SegItem<T> {
    pub value: T,
    pub text: String,
    /// Why the part can't be picked (greyed, struck through, the reason on hover).
    pub disabled: Option<String>,
}

impl<T> SegItem<T> {
    pub fn new(value: T, text: impl Into<String>) -> Self {
        Self {
            value,
            text: text.into(),
            disabled: None,
        }
    }
}

/// One part of the row: text, on (inverse) or not, greyed with a reason. Returns its response.
fn seg_part(
    ui: &mut Ui,
    p: &Palette,
    text: &str,
    on: bool,
    disabled: Option<&str>,
    role: Role,
) -> Response {
    let enabled = disabled.is_none() && ui.is_enabled();
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font(ui), Color32::PLACEHOLDER);
    let size = vec2(galley.size().x + 12.0, row_height(ui));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::selected(role, enabled, on, text));
    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        let color = if on && enabled {
            ui.painter()
                .rect_filled(rect.shrink2(vec2(0.0, 1.0)), 0.0, p.accent);
            p.on_accent
        } else if on {
            ui.painter()
                .rect_filled(rect.shrink2(vec2(0.0, 1.0)), 0.0, p.field);
            p.disabled
        } else {
            text_color(p, enabled, hovered)
        };
        let pos = pos2(rect.left() + 6.0, rect.center().y - galley.size().y / 2.0);
        let galley_rect = Rect::from_min_size(pos, galley.size());
        ui.painter().galley(pos, galley, color);
        if disabled.is_some() {
            let y = galley_rect.center().y;
            ui.painter().line_segment(
                [pos2(galley_rect.left(), y), pos2(galley_rect.right(), y)],
                Stroke::new(1.0, p.disabled),
            );
        }
    }
    match disabled {
        Some(why) => response.on_hover_hint(why),
        None => response,
    }
}

/// In a row that wraps (a preview's switches in a narrow column), starts a new line when the joined choices with
/// these `texts` don't fit on this one.
fn wrap_seg<'a>(ui: &mut Ui, texts: impl Iterator<Item = &'a str>) {
    if !ui.layout().main_wrap() {
        return;
    }
    if ui.available_size_before_wrap().x < seg_width(ui, texts)
        && ui.cursor().left() > ui.max_rect().left() + 1.0
    {
        ui.end_row();
    }
}

/// How wide the joined choices with these `texts` ([`seg`]) are.
pub fn seg_width<'a>(ui: &Ui, texts: impl Iterator<Item = &'a str>) -> f32 {
    let f = font(ui);
    texts
        .map(|t| {
            let g = ui
                .painter()
                .layout_no_wrap(t.to_owned(), f.clone(), Color32::PLACEHOLDER);
            g.size().x + 13.0
        })
        .sum::<f32>()
        + 2.0 * ui.fonts_mut(|x| x.glyph_width(&f, '['))
}

/// Draws `[ … ]` around the parts drawn by `parts`, with a line between them.
fn seg_row<R>(ui: &mut Ui, parts: impl FnOnce(&mut Ui, &Palette) -> R) -> R {
    let p = theme::palette(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(RichText::new("[").color(p.muted));
        let r = parts(ui, &p);
        ui.label(RichText::new("]").color(p.muted));
        r
    })
    .inner
}

/// A row of joined choices `[ a │ b │ c ]`, the current one in inverse video. Returns true when it changed.
///
/// Drag to paint (doc/ui/shell.md, tables): pressing a part and dragging up or down sets the same part in every row of
/// the column the pointer passes over. The rows that take part are the [`seg`]s with the same parts (texts) whose
/// `[` starts at the same x, drawn in the visible area; a part disabled in a row is skipped there. While a paint
/// runs [`painting`] is true, so a caller can hold back saving until it ends.
pub fn seg<T: PartialEq + Clone>(ui: &mut Ui, current: &mut T, items: &[SegItem<T>]) -> bool {
    let mut changed = false;
    let mut pressed = None;
    wrap_seg(ui, items.iter().map(|i| i.text.as_str()));
    let row = seg_row(ui, |ui, p| {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                separator(ui, p);
            }
            let on = *current == item.value;
            let r = seg_part(
                ui,
                p,
                &item.text,
                on,
                item.disabled.as_deref(),
                Role::RadioButton,
            );
            if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
                pressed = Some(i);
            }
            if r.clicked() && !on {
                *current = item.value.clone();
                changed = true;
            }
        }
        ui.min_rect()
    });
    let texts = egui::Id::unique((
        "seg-paint-texts",
        items.iter().map(|i| &i.text).collect::<Vec<_>>(),
    ));
    if let Some(index) = paint_target(ui, row, texts, pressed, |i| {
        items.get(i).is_some_and(|i| i.disabled.is_none())
    }) && *current != items[index].value
    {
        *current = items[index].value.clone();
        changed = true;
    }
    changed
}

/// A paint over [`seg`] rows (drag to paint): which rows, which part, and the pointer's sweep since the last pass.
#[derive(Clone)]
struct SegPaint {
    /// The parts' texts of the row it started on.
    texts: egui::Id,
    /// Where that row's `[` starts: the column.
    left: f32,
    /// The part pressed, the one painted.
    index: usize,
    /// The pointer's height at the last pass and now: rows between the two are painted, so a fast drag that skips
    /// rows between two frames still sets them.
    from: f32,
    to: f32,
    pass: u64,
}

fn paint_id() -> egui::Id {
    egui::Id::unique("seg-paint")
}

/// True while a drag to paint over [`seg`] rows runs (the button is held after pressing a part).
pub fn painting(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.pointer.primary_down())
        && ctx.data(|d| d.get_temp::<SegPaint>(paint_id()).is_some())
}

/// The part this row is painted to, if any: starts a paint when a part of it was `pressed`, ends it when the
/// button is up. `texts` names the kind of row (rows of the same kind in the same column take part), `usable`
/// whether a part can be set in this row. Also used by [`checkbox`] (the part is the value painted, 0 or 1).
fn paint_target(
    ui: &Ui,
    row: Rect,
    texts: egui::Id,
    pressed: Option<usize>,
    usable: impl Fn(usize) -> bool,
) -> Option<usize> {
    let ctx = ui.ctx();
    let pass = ctx.cumulative_pass_nr();
    if let Some(index) = pressed {
        let y = ctx
            .input(|i| i.pointer.interact_pos())
            .map_or(row.center().y, |p| p.y);
        ctx.data_mut(|d| {
            d.insert_temp(
                paint_id(),
                SegPaint {
                    texts,
                    left: row.left(),
                    index,
                    from: y,
                    to: y,
                    pass,
                },
            )
        });
        return Some(index);
    }
    let mut paint = ctx.data(|d| d.get_temp::<SegPaint>(paint_id()))?;
    if !ctx.input(|i| i.pointer.primary_down()) {
        ctx.data_mut(|d| d.remove::<SegPaint>(paint_id()));
        return None;
    }
    if paint.pass != pass {
        paint.from = paint.to;
        if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
            paint.to = pos.y;
        }
        paint.pass = pass;
        ctx.data_mut(|d| d.insert_temp(paint_id(), paint.clone()));
    }
    if paint.texts != texts || (paint.left - row.left()).abs() > 0.5 || !ui.is_enabled() {
        return None;
    }
    // Only what can be seen: a row scrolled out of view is not painted by a pointer above or below the list.
    let clip = ui.clip_rect();
    let lo = paint.from.min(paint.to).max(clip.top());
    let hi = paint.from.max(paint.to).min(clip.bottom());
    let hit = lo <= hi && row.top() <= hi && lo <= row.bottom();
    (hit && usable(paint.index)).then_some(paint.index)
}

/// One part of [`seg_toggles`]: a flag of its own.
pub struct SegToggle<'a> {
    pub on: &'a mut bool,
    pub text: String,
    /// Why the part doesn't apply. It is then shown and reported off (greyed, struck through, the reason on
    /// hover), whatever `on` holds: `on` is kept as it is for when the part applies again.
    pub disabled: Option<String>,
}

/// Joined parts that each switch on their own (the VRChat | Resonite switch): on in inverse video, off plain,
/// not applicable greyed and struck through (and never filled). Returns true when one changed.
pub fn seg_toggles(ui: &mut Ui, items: &mut [SegToggle<'_>]) -> bool {
    let mut changed = false;
    wrap_seg(ui, items.iter().map(|i| i.text.as_str()));
    seg_row(ui, |ui, p| {
        for (i, item) in items.iter_mut().enumerate() {
            if i > 0 {
                separator(ui, p);
            }
            // A part that doesn't apply is not made for, so it shows off: a filled part reads as "on".
            let shown = *item.on && item.disabled.is_none();
            let r = seg_part(
                ui,
                p,
                &item.text,
                shown,
                item.disabled.as_deref(),
                Role::CheckBox,
            );
            if r.clicked() {
                *item.on = !*item.on;
                changed = true;
            }
        }
    });
    changed
}

fn separator(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, row_height(ui)), Sense::hover());
    ui.painter().line_segment(
        [
            rect.center_top() + vec2(0.0, 3.0),
            rect.center_bottom() - vec2(0.0, 3.0),
        ],
        Stroke::new(1.0, p.line),
    );
}

// ---------------------------------------------------------------- text field

/// A one-line text field: no box, a line under it (accent while typing, warning when `warn`).
pub fn text_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32, warn: bool) -> Response {
    text_field_drawn(ui, text, hint, width, warn, None)
}

/// Lays a text field's text out.
type TextJob = dyn Fn(&Ui, &str) -> LayoutJob;

/// [`text_field`] whose text is drawn as `job` lays it out (a slot's name in its colour).
fn text_field_drawn(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    warn: bool,
    job: Option<&TextJob>,
) -> Response {
    let p = theme::palette(ui);
    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
        let job = job.map(|j| j(ui, text.as_str())).unwrap_or_default();
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let mut edit = egui::TextEdit::singleline(text)
        .hint_text(RichText::new(hint).color(p.muted))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::symmetric(4, 3))
        // in the middle, on one line with the label beside it; egui's default in a column is the top
        .align(Align2::LEFT_CENTER)
        .min_size(vec2(width, row_height(ui)))
        .desired_width(width);
    if job.is_some() {
        edit = edit.layouter(&mut layouter);
    }
    let r = ui.add(edit);
    autoscroll::text_field_at(ui, r.rect);
    let color = if warn {
        p.warning
    } else if r.has_focus() {
        p.accent
    } else {
        p.muted
    };
    ui.painter().line_segment(
        [r.rect.left_bottom(), r.rect.right_bottom()],
        Stroke::new(1.0, color),
    );
    r
}

// ---------------------------------------------------------------- dropdown

/// An item of a [`Dropdown`] menu.
pub enum MenuEntry<T> {
    Item {
        value: T,
        text: String,
        /// Muted text on the right (e.g. which other row already uses the choice).
        note: Option<String>,
        /// Why the item can't be picked (greyed, the reason on hover).
        disabled: Option<String>,
        /// The text's colour (e.g. a Resonite type's), the text colour when `None`.
        color: Option<Color32>,
    },
    /// A small heading over the next items.
    Group(String),
}

impl<T> MenuEntry<T> {
    pub fn item(value: T, text: impl Into<String>) -> Self {
        Self::Item {
            value,
            text: text.into(),
            note: None,
            disabled: None,
            color: None,
        }
    }

    /// Draws the item's text in `c`.
    pub fn colored(mut self, c: Color32) -> Self {
        if let Self::Item { color, .. } = &mut self {
            *color = Some(c);
        }
        self
    }

    pub fn note(mut self, n: Option<String>) -> Self {
        if let Self::Item { note, .. } = &mut self {
            *note = n;
        }
        self
    }

    pub fn disabled(mut self, why: Option<String>) -> Self {
        if let Self::Item { disabled, .. } = &mut self {
            *disabled = why;
        }
        self
    }
}

/// A dropdown `[ name ▾ ]`: a field with a line under it that opens a boxed menu. Long lists get a search field
/// at the top that filters them as you type. Keyboard: Up / Down on the focused field opens the menu; in the open
/// menu Up / Down (Home / End) move the marked row (it starts on the current value, skips disabled rows and
/// headings, wraps around), Enter picks it, Escape closes the menu.
pub struct Dropdown<'a> {
    salt: egui::IdSalt,
    shown: String,
    width: Option<f32>,
    max_width: Option<f32>,
    warn: bool,
    hover: Option<&'a str>,
    search_hint: Option<String>,
    color: Option<Color32>,
}

/// Lists longer than this get a search field.
const SEARCH_FROM: usize = 12;

impl<'a> Dropdown<'a> {
    pub fn new(id_salt: impl egui::AsIdSalt, shown: impl Into<String>) -> Self {
        Self {
            salt: egui::IdSalt::new(id_salt),
            shown: shown.into(),
            width: None,
            max_width: None,
            warn: false,
            hover: None,
            search_hint: None,
            color: None,
        }
    }

    /// Draws the shown value in `c` (e.g. a Resonite type's colour).
    pub fn color(mut self, c: Color32) -> Self {
        self.color = Some(c);
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    /// Never wider than this: a longer text ends in `…` (else the field grows with its text).
    pub fn max_width(mut self, w: f32) -> Self {
        self.max_width = Some(w);
        self
    }

    /// Shows the field in the warning colour.
    pub fn warn(mut self, warn: bool) -> Self {
        self.warn = warn;
        self
    }

    /// Text on hover over the field.
    pub fn hover(mut self, text: &'a str) -> Self {
        self.hover = Some(text);
        self
    }

    /// The placeholder of the search field of long lists.
    pub fn search_hint(mut self, hint: impl Into<String>) -> Self {
        self.search_hint = Some(hint.into());
        self
    }

    /// Draws the field and, while open, the menu. `current` is the selected value; returns true when the user
    /// picked another one.
    pub fn show<T: PartialEq + Clone>(
        self,
        ui: &mut Ui,
        current: &mut T,
        entries: &[MenuEntry<T>],
    ) -> bool {
        let p = theme::palette(ui);
        let m = theme::metrics(ui.ctx());
        let enabled = ui.is_enabled();
        let id = ui.make_persistent_id(self.salt);
        let width = self.width.unwrap_or(m.dropdown_width);
        // Wide enough for the text.
        let text_width = ui
            .painter()
            .layout_no_wrap(format!("[ {} ▾ ]", self.shown), font(ui), p.text)
            .size()
            .x;
        let max_width = self.max_width.unwrap_or(f32::INFINITY);
        let size = vec2(width.max(text_width + 4.0).min(max_width), m.row_height);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let response = ui.interact(rect, id, sense);
        let shown = self.shown.clone();
        response.widget_info(|| {
            let mut info = WidgetInfo::new(Role::ComboBox);
            info.enabled = enabled;
            info.current_text_value = Some(shown.clone());
            info
        });
        let popup_id = id.with("popup");
        let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        if ui.is_rect_visible(rect) {
            let hovered = enabled && response.hovered();
            let main = if !enabled {
                p.disabled
            } else if self.warn {
                p.warning
            } else {
                self.color.unwrap_or(p.text)
            };
            let line = if open || hovered {
                p.accent
            } else if self.warn {
                p.warning
            } else {
                p.muted
            };
            let painter = ui.painter_at(rect.expand(1.0));
            let font = font(ui);
            let y = rect.center().y;
            let left = painter.text(
                pos2(rect.left() + 2.0, y),
                Align2::LEFT_CENTER,
                "[",
                font.clone(),
                p.muted,
            );
            let right = painter.text(
                pos2(rect.right() - 2.0, y),
                Align2::RIGHT_CENTER,
                "▾ ]",
                font.clone(),
                p.muted,
            );
            let text_rect =
                Rect::from_x_y_ranges((left.right() + 6.0)..=(right.left() - 4.0), rect.y_range());
            let mut text = LayoutJob::simple(self.shown.clone(), font, main, f32::INFINITY);
            if text_width + 4.0 > max_width {
                text.wrap = egui::text::TextWrapping::truncate_at_width(text_rect.width());
            }
            let galley = painter.layout_job(text);
            painter.with_clip_rect(text_rect).galley(
                pos2(text_rect.left(), y - galley.size().y / 2.0),
                galley,
                main,
            );
            painter.line_segment(
                [rect.left_bottom(), rect.right_bottom()],
                Stroke::new(1.0, line),
            );
        }
        let response = match self.hover {
            Some(h) => response.on_hover_hint(h),
            None => response,
        };
        let mut changed = false;
        // closed with Enter or Escape: the field takes the keyboard back (a mouse pick leaves it alone, so keys
        // such as the Toggles tree's Delete keep working)
        let mut by_key = false;
        let searchable = entries.len() > SEARCH_FROM;
        let filter_id = popup_id.with("filter");
        let mark_id = popup_id.with("mark");
        // Up / Down on the focused field opens the menu, like a click.
        if !open
            && enabled
            && response.has_focus()
            && ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                    | i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
            })
        {
            egui::Popup::open_id(ui.ctx(), popup_id);
        }
        egui::Popup::menu(&response)
            .id(popup_id)
            .width(size.x)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(size.x);
                ui.spacing_mut().item_spacing.y = 1.0;
                let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
                if searchable {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("/").color(p.muted));
                        let r = text_field(
                            ui,
                            &mut filter,
                            self.search_hint.as_deref().unwrap_or(""),
                            (size.x - 30.0).max(80.0),
                            false,
                        );
                        if !r.has_focus() && filter.is_empty() {
                            r.request_focus();
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
                }
                // Fuzzy search (task 084): while something is typed, only the matching items, best first,
                // without the group headings.
                let search = crate::fuzzy::Fuzzy::new(&filter);
                let order: Vec<usize> = if search.is_empty() {
                    (0..entries.len()).collect()
                } else {
                    let mut scored: Vec<(i32, usize)> = entries
                        .iter()
                        .enumerate()
                        .filter_map(|(i, e)| match e {
                            MenuEntry::Item { text, .. } => search.score(text).map(|s| (s, i)),
                            MenuEntry::Group(_) => None,
                        })
                        .collect();
                    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
                    scored.into_iter().map(|(_, i)| i).collect()
                };
                // The marked row (an index into `entries`), moved by the keys; it starts on the current value,
                // else the first row that can be picked.
                let pickable: Vec<usize> = order
                    .iter()
                    .copied()
                    .filter(|&i| matches!(&entries[i], MenuEntry::Item { disabled: None, .. }))
                    .collect();
                let stored: Option<usize> = ui.data(|d| d.get_temp(mark_id));
                let mut mark = stored.filter(|m| pickable.contains(m)).or_else(|| {
                    pickable
                        .iter()
                        .copied()
                        .find(|&i| matches!(&entries[i], MenuEntry::Item { value, .. } if value == current))
                        .or(pickable.first().copied())
                });
                let (down, up, home, end, enter, escape) = ui.input_mut(|i| {
                    let mut k = |key| i.consume_key(egui::Modifiers::NONE, key);
                    (
                        k(egui::Key::ArrowDown),
                        k(egui::Key::ArrowUp),
                        !searchable && k(egui::Key::Home),
                        !searchable && k(egui::Key::End),
                        k(egui::Key::Enter),
                        k(egui::Key::Escape),
                    )
                });
                let mut moved = false;
                if !pickable.is_empty() && (down || up || home || end) {
                    let at = mark.and_then(|m| pickable.iter().position(|&x| x == m));
                    let n = pickable.len();
                    let next = if home {
                        0
                    } else if end {
                        n - 1
                    } else {
                        match (at, down) {
                            (Some(a), true) => (a + 1) % n,
                            (Some(a), false) => (a + n - 1) % n,
                            (None, true) => 0,
                            (None, false) => n - 1,
                        }
                    };
                    mark = Some(pickable[next]);
                    moved = true;
                }
                ui.data_mut(|d| match mark {
                    Some(m) => {
                        d.insert_temp(mark_id, m);
                    }
                    None => {
                        d.remove::<usize>(mark_id);
                    }
                });
                if escape {
                    by_key = true;
                    ui.close();
                }
                if enter && let Some(MenuEntry::Item { value, .. }) = mark.map(|m| &entries[m]) {
                    if value != current {
                        *current = value.clone();
                        changed = true;
                    }
                    by_key = true;
                    ui.close();
                }
                egui::ScrollArea::vertical()
                    .max_height(m.row_height * 14.0)
                    .show_in(ui, "scroll_area", |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        for &i in &order {
                            match &entries[i] {
                                MenuEntry::Group(t) => {
                                    menu_heading(ui, t);
                                }
                                MenuEntry::Item {
                                    value,
                                    text,
                                    note,
                                    disabled,
                                    color,
                                } => {
                                    let sel = value == current;
                                    let marked = mark == Some(i);
                                    let r = menu_row_marked(
                                        ui,
                                        &p,
                                        text,
                                        note.as_deref(),
                                        sel,
                                        disabled.as_deref(),
                                        marked,
                                        *color,
                                    );
                                    if marked && moved {
                                        r.scroll_to_me(None);
                                    }
                                    if r.clicked() {
                                        if !sel {
                                            *current = value.clone();
                                            changed = true;
                                        }
                                        ui.close();
                                    }
                                }
                            }
                        }
                    });
            });
        if !egui::Popup::is_id_open(ui.ctx(), popup_id) {
            ui.data_mut(|d| {
                d.remove::<String>(filter_id);
                d.remove::<usize>(mark_id);
            });
            if by_key && enabled {
                response.request_focus();
            }
        }
        changed
    }
}

/// A small heading over the next rows of a menu (also a dropdown's group heading).
pub fn menu_heading(ui: &mut Ui, text: &str) -> Response {
    let p = theme::palette(ui);
    ui.label(RichText::new(text.to_uppercase()).small().color(p.muted))
}

/// A row of a dropdown or context menu: `text   note`, inverse when selected, outlined while it has the
/// keyboard focus. The note is also the row's description for screen readers.
pub fn menu_row(
    ui: &mut Ui,
    p: &Palette,
    text: &str,
    note: Option<&str>,
    selected: bool,
    disabled: Option<&str>,
) -> Response {
    menu_row_marked(ui, p, text, note, selected, disabled, false, None)
}

/// A [`menu_row`] that may be `marked`: the row the arrow keys are on in a [`Dropdown`], drawn like the keyboard
/// focus (outlined) while the focus stays in the search field.
#[allow(clippy::too_many_arguments)]
fn menu_row_marked(
    ui: &mut Ui,
    p: &Palette,
    text: &str,
    note: Option<&str>,
    selected: bool,
    disabled: Option<&str>,
    marked: bool,
    color: Option<Color32>,
) -> Response {
    let enabled = disabled.is_none();
    let font = font(ui);
    let main = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER);
    let note_g = note.map(|n| {
        ui.painter()
            .layout_no_wrap(n.to_owned(), font, Color32::PLACEHOLDER)
    });
    let prefix = ROW_PAD;
    let width = (prefix + main.size().x + note_g.as_ref().map_or(0.0, |g| g.size().x + 16.0) + 8.0)
        .max(ui.available_width());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, row_height(ui) - 2.0), sense);
    response.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, enabled, selected, text));
    if let Some(n) = note {
        ui.ctx().accesskit_node_builder(response.id, |b| {
            b.set_description(n.to_owned());
        });
    }
    if ui.is_rect_visible(rect) {
        let hovered = enabled && (response.hovered() || response.has_focus() || marked);
        let (fg, muted) = if selected {
            ui.painter().rect_filled(rect, 0.0, p.accent);
            (p.on_accent, p.on_accent.gamma_multiply(0.8))
        } else if hovered {
            ui.painter().rect_filled(rect, 0.0, p.field);
            (color.unwrap_or(p.text), p.muted)
        } else if !enabled {
            (p.disabled, p.disabled)
        } else {
            (color.unwrap_or(p.text), p.muted)
        };
        let y = rect.center().y;
        ui.painter().galley(
            pos2(rect.left() + prefix, y - main.size().y / 2.0),
            main,
            fg,
        );
        if let Some(g) = note_g {
            ui.painter().galley(
                pos2(rect.right() - 6.0 - g.size().x, y - g.size().y / 2.0),
                g,
                muted,
            );
        }
        if response.has_focus() || marked {
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
    }
    match disabled {
        Some(why) => response.on_hover_hint(why),
        None => response,
    }
}

// ---------------------------------------------------------------- slider

/// A slider: a square bar filled up to the value, a label inside on the left (or none, then the value is centred),
/// the value on the right. Drag it to change the value, click it to type one (Enter or leaving sets it, Escape
/// cancels); while typed in it keeps its size. `drag` is the range the bar shows and dragging covers; a typed
/// value is clamped to `clamp`. Returns the response (`changed()` when the value changed).
pub struct Slider<'a> {
    value: &'a mut f32,
    drag: RangeInclusive<f32>,
    clamp: RangeInclusive<f32>,
    label: String,
    decimals: usize,
    width: Option<f32>,
}

impl<'a> Slider<'a> {
    pub fn new(value: &'a mut f32, range: RangeInclusive<f32>) -> Self {
        Self {
            value,
            clamp: range.clone(),
            drag: range,
            label: String::new(),
            decimals: 2,
            width: None,
        }
    }

    /// Text inside the bar, on the left (also the accessible name).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn decimals(mut self, d: usize) -> Self {
        self.decimals = d;
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    /// Typed values may go beyond the dragged range, up to this.
    pub fn clamp(mut self, range: RangeInclusive<f32>) -> Self {
        self.clamp = range;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let p = theme::palette(ui);
        let m = theme::metrics(ui.ctx());
        let enabled = ui.is_enabled();
        // A label never runs under the value: the bar grows to fit the label, a gap and the widest value it can
        // show.
        let text_w = |t: String| {
            ui.painter()
                .layout_no_wrap(t, font(ui), Color32::PLACEHOLDER)
                .size()
                .x
        };
        let mut width = self.width.unwrap_or(m.slider_width);
        if !self.label.is_empty() {
            let value_w = [
                *self.drag.start(),
                *self.drag.end(),
                *self.clamp.start(),
                *self.clamp.end(),
            ]
            .into_iter()
            .map(|v| text_w(format!("{v:.*}", self.decimals)))
            .fold(0.0, f32::max);
            width = width.max(6.0 + text_w(self.label.clone()) + 12.0 + value_w + 6.0);
        }
        let size = vec2(width, m.row_height);
        let id = ui.next_auto_id();
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(size, sense);
        let edit_id = id.with("edit");
        let mut editing: Option<String> = ui.data(|d| d.get_temp(edit_id));
        let (lo, hi) = (*self.drag.start(), *self.drag.end());
        let clamp = |v: f32| v.clamp(*self.clamp.start(), *self.clamp.end());
        let mut value = *self.value;

        // Screen readers and tests set the value directly.
        ui.input(|i| {
            for req in i.accesskit_action_requests(id, accesskit::Action::SetValue) {
                if let Some(accesskit::ActionData::NumericValue(v)) = req.data {
                    value = clamp(v as f32);
                }
            }
        });

        if editing.is_none() && enabled {
            if response.dragged() {
                let dx = response.drag_delta().x;
                if dx != 0.0 && hi > lo {
                    value = (value + dx / rect.width() * (hi - lo)).clamp(lo, hi);
                    let f = 10f32.powi(self.decimals as i32);
                    value = (value * f).round() / f;
                }
            } else if response.clicked() {
                editing = Some(format!("{value:.*}", self.decimals));
                ui.data_mut(|d| d.insert_temp(edit_id.with("focus"), true));
            }
        }

        if ui.is_rect_visible(rect) {
            ui.painter().rect_filled(rect, 0.0, p.field);
        }
        if let Some(text) = &mut editing {
            let te = egui::TextEdit::singleline(text)
                .id(edit_id)
                .frame(egui::Frame::NONE)
                .align(Align2::RIGHT_CENTER)
                .margin(egui::Margin::symmetric(6, 3))
                .desired_width(rect.width());
            let r = ui.put(rect, te);
            autoscroll::text_field_at(ui, r.rect);
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
            if ui
                .data_mut(|d| d.remove_temp::<bool>(edit_id.with("focus")))
                .is_some()
            {
                r.request_focus();
                if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), edit_id) {
                    let all = egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(text.chars().count()),
                    );
                    state.cursor.set_char_range(Some(all));
                    state.store(ui.ctx(), edit_id);
                }
            }
            let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if escape {
                editing = None;
            } else if r.lost_focus() {
                if let Ok(v) = text.trim().replace(',', ".").parse::<f32>() {
                    value = clamp(v);
                }
                editing = None;
            }
        } else if ui.is_rect_visible(rect) {
            let frac = if hi > lo {
                ((value - lo) / (hi - lo)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let fill = if enabled { p.accent } else { p.disabled };
            let mut filled = rect;
            filled.set_width(rect.width() * frac);
            ui.painter().rect_filled(filled, 0.0, fill);
            let font = font(ui);
            let text = format!("{value:.*}", self.decimals);
            let fg = if enabled { p.on_accent } else { p.text };
            let y = rect.center().y;
            if self.label.is_empty() {
                ui.painter()
                    .text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
            } else {
                ui.painter().text(
                    pos2(rect.left() + 6.0, y),
                    Align2::LEFT_CENTER,
                    &self.label,
                    font.clone(),
                    fg.gamma_multiply(0.85),
                );
                ui.painter().text(
                    pos2(rect.right() - 6.0, y),
                    Align2::RIGHT_CENTER,
                    text,
                    font,
                    fg,
                );
            }
        }
        match &editing {
            Some(t) => {
                ui.data_mut(|d| d.insert_temp(edit_id, t.clone()));
            }
            None => ui.data_mut(|d| d.remove::<String>(edit_id)),
        }
        if value != *self.value {
            *self.value = value;
            response.mark_changed();
        }
        let label = self.label.clone();
        let v = *self.value as f64;
        response.widget_info(|| {
            let mut info = WidgetInfo::new(Role::SpinButton);
            info.enabled = enabled;
            info.value = Some(v);
            if !label.is_empty() {
                info.label = Some(label.clone());
            }
            info
        });
        let (min, max) = (*self.clamp.start() as f64, *self.clamp.end() as f64);
        ui.ctx().accesskit_node_builder(id, |b| {
            b.set_min_numeric_value(min);
            b.set_max_numeric_value(max);
            b.add_action(accesskit::Action::SetValue);
        });
        if hi > lo && enabled {
            response = response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        }
        response
    }
}

/// A 0-1 slider with an optional label inside.
pub fn unit_slider(ui: &mut Ui, value: &mut f32, label: impl Into<String>) -> Response {
    Slider::new(value, 0.0..=1.0).label(label).show(ui)
}

/// The off and on values of a toggle's shape key, two 0-1 sliders. Moving one moves the other to its opposite
/// (`key_toggles::opposite_value`) while the other still is the opposite of the old value; a value the user set
/// apart from that stays. Whether either changed.
pub fn off_on_sliders(
    ui: &mut Ui,
    off: &mut f32,
    on: &mut f32,
    off_label: impl Into<String>,
    on_label: impl Into<String>,
) -> bool {
    use avipack_core::config::key_toggles::opposite_value;
    let (old_off, old_on) = (*off, *on);
    let off_changed = unit_slider(ui, off, off_label).changed();
    if off_changed && old_on == opposite_value(old_off) {
        *on = opposite_value(*off);
    }
    let on_changed = unit_slider(ui, on, on_label).changed();
    if on_changed && *off == opposite_value(old_on) {
        *off = opposite_value(*on);
    }
    off_changed || on_changed
}

// ---------------------------------------------------------------- small things

/// ⓘ: the text on hover.
pub fn tip(ui: &mut Ui, text: impl Into<String>) -> Response {
    let text = text.into();
    let p = theme::palette(ui);
    let h = row_height(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(14.0, h), Sense::hover());
    let t = plain_hint(&text);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &t));
    if ui.is_rect_visible(rect) {
        let c = if response.hovered() {
            p.accent
        } else {
            p.muted
        };
        let center = rect.center();
        ui.painter().circle_stroke(center, 6.0, Stroke::new(1.0, c));
        ui.painter().text(
            center + vec2(0.0, 0.5),
            Align2::CENTER_CENTER,
            "i",
            FontId::monospace(9.0),
            c,
        );
    }
    response.on_hover_hint(text)
}

/// A small boxed word (`required`, `optional`); `accent` frames it in the accent colour.
pub fn tag(ui: &mut Ui, text: &str, accent: bool) -> Response {
    let p = theme::palette(ui);
    let c = if accent { p.accent } else { p.muted };
    egui::Frame::NONE
        .stroke(Stroke::new(1.0, if accent { p.accent } else { p.line }))
        .inner_margin(egui::Margin::symmetric(4, 0))
        .show(ui, |ui| ui.label(RichText::new(text).small().color(c)))
        .inner
}

/// `!n` on the warning colour: warnings that can be fixed here; a button named `name`, `hover` says what a click does.
pub fn badge(ui: &mut Ui, count: usize, name: &str, hover: &str) -> Response {
    let p = theme::palette(ui);
    let text = format!("!{count}");
    let galley = ui.painter().layout_no_wrap(
        text.clone(),
        TextStyle::Small.resolve(ui.style()),
        Color32::PLACEHOLDER,
    );
    let size = galley.size() + vec2(8.0, 2.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    ui.ctx()
        .accesskit_node_builder(response.id, |b| b.set_value(count.to_string()));
    ui.painter().rect_filled(rect, 0.0, p.warning);
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, p.text),
            egui::StrokeKind::Outside,
        );
    }
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        Color32::from_rgb(0x11, 0x11, 0x11),
    );
    response.on_hover_hint(hover)
}

/// The warning triangle, `text` (what is wrong) on hover and as its name; as wide as an icon, or `width`.
pub fn warning_mark(ui: &mut Ui, text: &str, width: Option<f32>) -> Response {
    let size = vec2(width.unwrap_or(tree::ICON_WIDTH), row_height(ui));
    let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Image, true, text));
    if ui.is_rect_visible(rect) {
        let p = theme::palette(ui);
        tree::paint_icon(ui.painter(), rect.center(), Icon::Warning, p.warning, p.bg);
    }
    r.on_hover_hint(text)
}

/// The width of a [`removable_chip`].
pub fn removable_chip_width(ui: &Ui, text: &str, max_width: f32) -> f32 {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font(ui), Color32::PLACEHOLDER);
    (galley.size().x.ceil() + CHIP_PAD + row_height(ui) * 0.8).min(max_width)
}

const CHIP_PAD: f32 = 6.0;

/// A name in a thin box with a `✕` to take it away, labelled `remove`; cut at `max_width`, the whole name on hover
/// then. Returns whether the `✕` was clicked.
pub fn removable_chip(ui: &mut Ui, text: &str, remove: &str, max_width: f32) -> bool {
    let p = theme::palette(ui);
    let size = vec2(removable_chip_width(ui, text, max_width), row_height(ui));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let frame = rect.shrink2(vec2(0.5, 2.5));
    ui.painter().rect_stroke(
        frame,
        0.0,
        Stroke::new(1.0, p.line),
        egui::StrokeKind::Inside,
    );
    let cross = Rect::from_min_max(pos2(rect.right() - size.y * 0.8, rect.top()), rect.max);
    let name = Rect::from_min_max(rect.min, cross.left_bottom());
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        name.width() - CHIP_PAD + 1.0,
        font(ui),
    );
    let cut = galley.elided;
    ui.painter().galley(
        pos2(
            name.left() + CHIP_PAD,
            name.center().y - galley.size().y / 2.0,
        ),
        galley,
        p.text,
    );
    let r = ui.interact(name, ui.next_auto_id().with("name"), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    if cut {
        r.on_hover_hint(text);
    }
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(cross));
    close_button(&mut ui, remove).clicked()
}

/// A platform chip: `● name` in the accent colour when on, `○ name` muted when off. Clicking switches it.
pub fn chip(ui: &mut Ui, on: &mut bool, text: &str, enabled: bool, hover: &str) -> Response {
    let p = theme::palette(ui);
    let enabled = enabled && ui.is_enabled();
    let shown = format!("{} {text}", if *on { "●" } else { "○" });
    let galley = ui
        .painter()
        .layout_no_wrap(shown, font(ui), Color32::PLACEHOLDER);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(galley.size().x + 4.0, row_height(ui)), sense);
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let value = *on;
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, value, text));
    let c = match (value, enabled && response.hovered()) {
        (_, true) => p.text,
        (true, false) => p.accent,
        (false, false) => p.muted,
    };
    ui.painter().galley(
        pos2(rect.left() + 2.0, rect.center().y - galley.size().y / 2.0),
        galley,
        c,
    );
    response.on_hover_hint(hover)
}

/// A filter switch for one kind of message: a dot in `color` and the count, the dot filled while the kind is shown,
/// a ring and a muted count while it is hidden. Reported as a checkbox labelled `label`; clicking switches it.
pub fn filter_chip(
    ui: &mut Ui,
    on: &mut bool,
    color: Color32,
    count: usize,
    label: &str,
    hover: &str,
) -> Response {
    let p = theme::palette(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(count.to_string(), font(ui), Color32::PLACEHOLDER);
    let dot = 8.0;
    let size = vec2(dot + 4.0 + galley.size().x + 4.0, row_height(ui));
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let value = *on;
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, value, label));
    if ui.is_rect_visible(rect) {
        let centre = pos2(rect.left() + 2.0 + dot / 2.0, rect.center().y);
        if value {
            ui.painter().circle_filled(centre, dot / 2.0, color);
        } else {
            ui.painter()
                .circle_stroke(centre, dot / 2.0 - 0.5, Stroke::new(1.0, color));
        }
        let c = match (value, response.hovered()) {
            (_, true) => p.accent,
            (true, false) => p.text,
            (false, false) => p.disabled,
        };
        ui.painter().galley(
            pos2(
                rect.left() + 2.0 + dot + 4.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            c,
        );
    }
    response.on_hover_hint(hover)
}

/// The width of a [`chevron`].
const CHEVRON_WIDTH: f32 = 14.0;

/// `▸` closed / `▾` open: shows or hides more of a row. Reported as a button labelled `label`.
pub fn chevron(ui: &mut Ui, open: bool, label: &str) -> Response {
    let p = theme::palette(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(CHEVRON_WIDTH, row_height(ui)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let c = if response.hovered() {
            p.accent
        } else {
            p.muted
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            if open { "▾" } else { "▸" },
            font(ui),
            c,
        );
    }
    response.on_hover_hint(label)
}

/// Where a [`list_item`] of a given width draws its parts (offsets from the row's top left).
pub struct ListRowLayout {
    pub height: f32,
    /// The whole text, never cut: wrapped onto more lines when it is wider than the row.
    pub main: std::sync::Arc<egui::Galley>,
    pub main_pos: Vec2,
    /// The note in the space the text leaves, elided (`…`); `None` when there is no room for it.
    pub note: Option<(std::sync::Arc<egui::Galley>, Vec2)>,
    /// The note is not shown in full (elided or left out); the row then shows it on hover.
    pub note_cut: bool,
}

/// Left padding of a list row.
pub(crate) const ROW_PAD: f32 = 8.0;
const ROW_PAD_RIGHT: f32 = 6.0;
/// Space between the text and the note.
const ROW_GAP: f32 = 10.0;
/// A note gets less room than this many of its characters: it is left out instead of shown as `x…`.
const NOTE_MIN_CHARS: f32 = 4.0;

/// The layout of a [`list_item`] `width` wide. The text takes the space it needs (doc/ui/shell.md, lists); the note
/// gets what is left on the right of the text's last line, elided, or nothing.
pub fn list_row_layout(
    ctx: &egui::Context,
    style: &egui::Style,
    width: f32,
    text: &str,
    note: &str,
) -> ListRowLayout {
    let left = ROW_PAD;
    let main_width = (width - left - ROW_PAD_RIGHT).max(20.0);
    let mut job = LayoutJob::simple(
        text.to_owned(),
        TextStyle::Body.resolve(style),
        Color32::PLACEHOLDER,
        main_width,
    );
    job.wrap.break_anywhere = false;
    let main = ctx.fonts_mut(|f| f.layout_job(job));
    let single_line = main.rows.len() <= 1;
    let min_height = theme::metrics(ctx).row_height + 3.0;
    let height = min_height.max(main.size().y + 6.0);
    let main_pos = vec2(left, (height - main.size().y) / 2.0);

    let small = TextStyle::Small.resolve(style);
    let room = width - ROW_PAD_RIGHT - (left + main.size().x + ROW_GAP);
    let min_room = ctx.fonts_mut(|f| f.glyph_width(&small, 'm')) * NOTE_MIN_CHARS;
    let mut note_cut = false;
    let note = if note.is_empty() {
        None
    } else if !single_line || room < min_room {
        note_cut = true;
        None
    } else {
        let mut job = LayoutJob::simple(note.to_owned(), small, Color32::PLACEHOLDER, room);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        let g = ctx.fonts_mut(|f| f.layout_job(job));
        note_cut = g.elided;
        let pos = vec2(
            width - ROW_PAD_RIGHT - g.size().x,
            (height - g.size().y) / 2.0,
        );
        Some((g, pos))
    };
    ListRowLayout {
        height,
        main,
        main_pos,
        note,
        note_cut,
    }
}

/// A row of a list in a list / detail split: the text, a muted note on the right; the current one in inverse
/// video. Full width. The text is always shown whole (wrapped if it has to be); the note gets the space
/// left and is elided, with the full note on hover and for screen readers.
pub fn list_item(ui: &mut Ui, text: &str, note: &str, current: bool) -> Response {
    list_item_icon(ui, None, text, note, current)
}

/// [`list_item`] with an icon before the text.
pub fn list_item_icon(
    ui: &mut Ui,
    icon: Option<Icon>,
    text: &str,
    note: &str,
    current: bool,
) -> Response {
    let p = theme::palette(ui);
    let width = ui.available_width();
    let icon_w = if icon.is_some() {
        tree::ICON_WIDTH
    } else {
        0.0
    };
    let mut layout = list_row_layout(ui.ctx(), ui.style(), width - icon_w, text, note);
    layout.main_pos.x += icon_w;
    if let Some((_, pos)) = &mut layout.note {
        pos.x += icon_w;
    }
    let (rect, response) = ui.allocate_exact_size(vec2(width, layout.height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, current, text));
    if !note.is_empty() {
        ui.ctx().accesskit_node_builder(response.id, |b| {
            b.set_description(note.to_owned());
        });
    }
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (fg, muted) = if current {
            ui.painter().rect_filled(rect, 0.0, p.accent);
            (p.on_accent, p.on_accent.gamma_multiply(0.75))
        } else {
            (if hovered { p.accent } else { p.text }, p.muted)
        };
        let main_pos = rect.min + layout.main_pos;
        if let Some(icon) = icon {
            let first_row = layout.main.rows.first().map_or(0.0, |r| r.rect().height());
            let bg = if current { p.accent } else { p.bg };
            tree::paint_icon(
                ui.painter(),
                pos2(
                    main_pos.x - icon_w + (tree::ICON_WIDTH - 4.0) / 2.0,
                    main_pos.y + first_row / 2.0,
                ),
                icon,
                fg,
                bg,
            );
        }
        ui.painter().galley(main_pos, layout.main.clone(), fg);
        if let Some((g, pos)) = &layout.note {
            ui.painter().galley(rect.min + *pos, g.clone(), muted);
        }
        if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
    }
    if layout.note_cut {
        response.on_hover_hint(format!("{text} · {note}"))
    } else {
        response
    }
}

/// A row of the setup list: a [`list_item_icon`] that is always one line high; a `name` it has no room for is cut
/// with `…`, whole on hover and for screen readers.
pub fn nav_item(ui: &mut Ui, icon: Icon, name: &str, current: bool) -> Response {
    let p = theme::palette(ui);
    let width = ui.available_width();
    let height = list_row_layout(ui.ctx(), ui.style(), f32::INFINITY, name, "").height;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, current, name));
    let (fg, bg) = if current {
        (p.on_accent, p.accent)
    } else if response.hovered() {
        (p.accent, p.bg)
    } else {
        (p.text, p.bg)
    };
    let left = ROW_PAD + tree::ICON_WIDTH;
    let font = TextStyle::Body.resolve(ui.style());
    let room = (width - left - ROW_PAD_RIGHT).max(0.0);
    let mut job = LayoutJob::simple(name.to_owned(), font, fg, room);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let text = ui.painter().layout_job(job);
    let cut = text.elided;
    if ui.is_rect_visible(rect) {
        if current {
            ui.painter().rect_filled(rect, 0.0, p.accent);
        }
        let x = rect.left() + ROW_PAD + (tree::ICON_WIDTH - 4.0) / 2.0;
        tree::paint_icon(ui.painter(), pos2(x, rect.center().y), icon, fg, bg);
        let at = pos2(rect.left() + left, rect.center().y - text.size().y / 2.0);
        ui.painter().galley(at, text, fg);
        if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
    }
    if cut {
        response.on_hover_hint(name)
    } else {
        response
    }
}

/// A [`nav_item`] of which only the icon shows, `width` wide and as high as a row of one line: `name` on hover
/// and for screen readers; the current one in inverse video. `mark` (a dot in the warning colour on the icon's corner)
/// says what it stands for, on hover too.
pub fn icon_item(
    ui: &mut Ui,
    width: f32,
    icon: Icon,
    name: &str,
    current: bool,
    mark: Option<&str>,
) -> Response {
    let p = theme::palette(ui);
    let height = list_row_layout(ui.ctx(), ui.style(), f32::INFINITY, name, "").height;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, current, name));
    if let Some(mark) = mark {
        ui.ctx().accesskit_node_builder(response.id, |b| {
            b.set_description(mark.to_owned());
        });
    }
    if ui.is_rect_visible(rect) {
        let (fg, bg) = if current {
            ui.painter().rect_filled(rect, 0.0, p.accent);
            (p.on_accent, p.accent)
        } else if response.hovered() {
            (p.accent, p.bg)
        } else {
            (p.text, p.bg)
        };
        tree::paint_icon(ui.painter(), rect.center(), icon, fg, bg);
        if mark.is_some() {
            let at = rect.center() + vec2(7.0, -6.0);
            // set off from the icon's lines
            ui.painter().circle_filled(at, 4.5, bg);
            ui.painter().circle_filled(at, 3.2, p.warning);
        }
        if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
    }
    response.on_hover_hint(match mark {
        Some(mark) => format!("{name}\n{mark}"),
        None => name.to_owned(),
    })
}

/// A small bracketed glyph button `[ ▴ ]`, labelled `label` for screen readers and on hover (`hover`, which
/// can add e.g. the keyboard shortcut).
pub fn icon_button(ui: &mut Ui, enabled: bool, glyph: &str, label: &str, hover: &str) -> Response {
    let enabled = enabled && ui.is_enabled();
    button_labelled(ui, glyph, ButtonKind::Bracketed, enabled, label, None).on_hover_hint(hover)
}

/// The width of an [`icon_button`], for a row that leaves its place free.
pub fn icon_button_width(ui: &Ui, glyph: &str) -> f32 {
    let text = format!("[ {glyph} ]");
    let galley = ui.painter().layout_job(job(ui, &[(&text, Color32::WHITE)]));
    galley.size().x + 4.0
}

/// Text in the disabled colour, struck through (something not part of the current choice).
pub fn struck(text: impl Into<String>, p: &Palette) -> RichText {
    RichText::new(text).color(p.disabled).strikethrough()
}

/// The space between two boxes under each other: [`theme::Metrics::section_gap`], the spacing egui puts between
/// widgets anyway taken off, so it is as wide as the space between boxes side by side.
pub fn gap(ui: &mut Ui) {
    let gap = theme::metrics(ui.ctx()).section_gap;
    ui.add_space((gap - ui.spacing().item_spacing.y).max(0.0));
}

/// Half of [`gap`]'s space: between parts inside a box or a dialog.
pub fn half_gap(ui: &mut Ui) {
    ui.add_space(theme::metrics(ui.ctx()).section_gap / 2.0);
}

/// A thin horizontal line across the available width.
pub fn rule(ui: &mut Ui) {
    let p = theme::palette(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, p.line),
    );
}

// ---------------------------------------------------------------- section box

/// A section: a box whose title sits in its top line (`── Title ⓘ ──────── Delete ─`, or with a red delete button
/// right after the ⓘ: `── Title ⓘ [ Delete ] ────`), or a box with only a title row inside ([`Section::inline`]),
/// or a plain box ([`Section::untitled`]). A [`Section::collapsible`] one has a `▸` / `▾` before its title and,
/// closed, is a one-line box whose body is not drawn.
pub struct Section {
    title: Option<WidgetText>,
    /// The title is only said by screen readers ([`Section::title_unseen`]).
    title_unseen: bool,
    tag: Option<(String, bool)>,
    tip: Option<String>,
    note: Option<RichText>,
    action: Option<String>,
    /// The delete button's text and its label.
    delete: Option<(String, String)>,
    /// Open or not, and the chevron's label.
    collapsible: Option<(bool, String)>,
    /// A checkbox before the title that opens the box while ticked (task 110).
    check: Option<bool>,
    inline: bool,
    fill_width: bool,
    /// Drawn before the title.
    icon: Option<Icon>,
    /// A warning triangle before the title, with what it is about.
    warning: Option<String>,
}

/// What [`Section::show`] returns.
pub struct SectionResponse {
    /// The action on the right of the title line was clicked.
    pub action_clicked: bool,
    /// The delete button after the title's ⓘ was clicked.
    pub delete_clicked: bool,
    /// The `▸` / `▾` of a [`Section::collapsible`] was clicked.
    pub toggled: bool,
    /// The checkbox of a [`Section::check`] was clicked.
    pub checked: bool,
}

impl Section {
    pub fn new(title: impl Into<WidgetText>) -> Self {
        Self {
            title: Some(title.into()),
            title_unseen: false,
            tag: None,
            tip: None,
            note: None,
            action: None,
            delete: None,
            collapsible: None,
            check: None,
            icon: None,
            warning: None,
            inline: false,
            fill_width: true,
        }
    }

    pub fn untitled() -> Self {
        Self {
            title: None,
            title_unseen: false,
            tag: None,
            tip: None,
            note: None,
            action: None,
            delete: None,
            collapsible: None,
            check: None,
            icon: None,
            warning: None,
            inline: false,
            fill_width: true,
        }
    }

    /// A small boxed word after the title (`required`; accent framed when `accent`).
    pub fn tag(mut self, text: impl Into<String>, accent: bool) -> Self {
        self.tag = Some((text.into(), accent));
        self
    }

    /// The title is not drawn, only the box's name for screen readers: a field in the box shows it already. The
    /// top line starts with what comes after the title.
    pub fn title_unseen(mut self) -> Self {
        self.title_unseen = true;
        self
    }

    /// An icon before the title.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A warning triangle before the title: something in the closed box needs a look.
    pub fn warning(mut self, text: Option<String>) -> Self {
        self.warning = text;
        self
    }

    /// An ⓘ after the title.
    pub fn tip(mut self, text: impl Into<String>) -> Self {
        self.tip = Some(text.into());
        self
    }

    /// Muted (or coloured) text after the title.
    pub fn note(mut self, text: impl Into<RichText>) -> Self {
        self.note = Some(text.into());
        self
    }

    /// A quiet button on the right of the title line (e.g. "Delete").
    pub fn action(mut self, text: impl Into<String>) -> Self {
        self.action = Some(text.into());
        self
    }

    /// A red `[ text ]` right after the title and its ⓘ (before the note): deletes what the box shows. `label` says
    /// what that is, for screen readers and on hover.
    pub fn delete(mut self, text: impl Into<String>, label: impl Into<String>) -> Self {
        self.delete = Some((text.into(), label.into()));
        self
    }

    /// A `▸` / `▾` (reported as a button labelled `label`) before the title opens and closes the box; closed, it
    /// is a one-line box with only its title row, and the body is not drawn.
    pub fn collapsible(mut self, open: bool, label: impl Into<String>) -> Self {
        self.collapsible = Some((open, label.into()));
        if !open {
            self.inline = true;
        }
        self
    }

    /// A checkbox before the title (labelled by it): ticked, the box is open; not, it is a one-line box with only
    /// its title row and the body is not drawn. [`SectionResponse::checked`] says when it was clicked.
    pub fn check(mut self, on: bool) -> Self {
        self.check = Some(on);
        if !on {
            self.inline = true;
        }
        self
    }

    /// The title row sits inside the box, followed on the same row by the content (a one-line section).
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self
    }

    /// Draws the chevron, title, tag, ⓘ, delete button and note; whether the delete button and the chevron were
    /// clicked.
    fn header(&self, ui: &mut Ui) -> (bool, bool) {
        let mut toggled = match &self.collapsible {
            Some((open, label)) => chevron(ui, *open, label).clicked(),
            None => false,
        };
        if let Some(on) = self.check {
            let mut v = on;
            let title = self
                .title
                .as_ref()
                .map(|t| t.text().to_owned())
                .unwrap_or_default();
            let r = checkbox(ui, &mut v, "");
            r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, v, &title));
            toggled |= r.clicked();
        }
        if let Some(text) = &self.warning {
            warning_mark(ui, text, None);
        }
        if let Some(icon) = self.icon {
            let p = theme::palette(ui);
            let (rect, _) = ui
                .allocate_exact_size(vec2(tree::ICON_WIDTH - 4.0, row_height(ui)), Sense::hover());
            tree::paint_icon(ui.painter(), rect.center(), icon, p.text, p.bg);
        }
        if let Some(t) = &self.title
            && !self.title_unseen
        {
            ui.label(t.clone().strong());
        }
        if let Some((t, accent)) = &self.tag {
            tag(ui, t, *accent);
        }
        if let Some(t) = &self.tip {
            tip(ui, t.clone());
        }
        let deleted = match &self.delete {
            Some((text, label)) => {
                ui.add_space(2.0);
                danger_labelled(ui, text, label).clicked()
            }
            None => false,
        };
        if let Some(n) = &self.note {
            ui.label(n.clone());
        }
        (deleted, toggled)
    }

    pub fn show(self, ui: &mut Ui, body: impl FnOnce(&mut Ui)) -> SectionResponse {
        let p = theme::palette(ui);
        let m = theme::metrics(ui.ctx());
        let h = m.row_height;
        let titled = self.title.is_some() && !self.inline;
        if titled {
            ui.add_space(h / 2.0);
        }
        let pad = m.section_padding as i8;
        let top = if titled { (h / 2.0) as i8 + 4 } else { pad - 2 };
        let fill = self.fill_width;
        let mut delete_clicked = false;
        let mut toggled = false;
        let closed = matches!(self.collapsible, Some((false, _))) || self.check == Some(false);
        let checkable = self.check.is_some();
        let frame = egui::Frame::NONE
            .stroke(Stroke::new(1.0, p.line))
            .inner_margin(egui::Margin {
                left: pad,
                right: pad,
                top,
                bottom: pad - 2,
            })
            .show(ui, |ui| {
                if let Some(title) = self.title.as_ref().filter(|_| self.title_unseen) {
                    ui.ctx().accesskit_node_builder(ui.unique_id(), |b| {
                        b.set_role(Role::Group);
                        b.set_label(title.text().to_owned());
                    });
                }
                if fill {
                    ui.set_min_width(ui.available_width());
                }
                if self.inline {
                    ui.horizontal(|ui| {
                        (delete_clicked, toggled) = self.header(ui);
                        if !closed {
                            body(ui)
                        }
                    })
                    .inner
                } else {
                    body(ui)
                }
            });
        let rect = frame.response.rect;
        let mut action_clicked = false;
        if titled {
            let header_rect = Rect::from_min_size(
                pos2(rect.left() + 8.0, rect.top() - h / 2.0),
                vec2(rect.width() - 16.0, h),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(header_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let bg = child.painter().add(Shape::Noop);
            child.add_space(4.0);
            (delete_clicked, toggled) = self.header(&mut child);
            let left = child.min_rect().expand2(vec2(4.0, 0.0));
            child.painter().set(bg, Shape::rect_filled(left, 0.0, p.bg));
            if let Some(a) = &self.action {
                let mut right = child.new_child(
                    UiBuilder::new()
                        .max_rect(header_rect)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                let bg = right.painter().add(Shape::Noop);
                right.add_space(4.0);
                action_clicked = ghost(&mut right, a).clicked();
                let r = right.min_rect().expand2(vec2(4.0, 0.0));
                right.painter().set(bg, Shape::rect_filled(r, 0.0, p.bg));
            }
        }
        SectionResponse {
            action_clicked,
            delete_clicked,
            toggled: toggled && !checkable,
            checked: toggled && checkable,
        }
    }
}

// ---------------------------------------------------------------- foldable parts

/// What a checkbox over several switches shows: all off, all on, or some of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Off,
    On,
    Mixed,
}

impl Check {
    /// The state over `parts`: on when all are on, off when none is (or there are none).
    pub fn of(parts: impl IntoIterator<Item = bool>) -> Self {
        let (mut on, mut off) = (false, false);
        for p in parts {
            if p {
                on = true;
            } else {
                off = true;
            }
        }
        match (on, off) {
            (true, true) => Check::Mixed,
            (true, false) => Check::On,
            _ => Check::Off,
        }
    }
}

/// A checkbox without text that can be mixed (a bar instead of the filled square), read out as `label`. A click
/// gives the new value: off and mixed become on, on becomes off.
pub fn check_mixed(ui: &mut Ui, enabled: bool, state: Check, label: &str) -> Option<bool> {
    let p = theme::palette(ui);
    let m = theme::metrics(ui.ctx());
    let enabled = enabled && ui.is_enabled();
    let mut on = state == Check::On;
    let r = checkbox_kind(ui, enabled, &mut on, "", "check-mixed");
    let changed = r.changed();
    let mixed = state == Check::Mixed && !changed;
    r.widget_info(|| WidgetInfo {
        selected: (!mixed).then_some(on),
        ..WidgetInfo::selected(Role::CheckBox, enabled, on, label)
    });
    if mixed {
        let color = if enabled { p.accent } else { p.disabled };
        let b = Rect::from_min_size(
            pos2(
                r.rect.left(),
                r.rect.top() + (m.row_height - m.checkbox_size) / 2.0,
            ),
            Vec2::splat(m.checkbox_size),
        );
        ui.painter()
            .rect_stroke(b, 0.0, Stroke::new(1.0, color), StrokeKind::Inside);
        let bar = Rect::from_center_size(b.center(), vec2(b.width() - 6.0, 2.0));
        ui.painter().rect_filled(bar, 0.0, color);
    }
    focus_frame(ui, &r);
    changed.then_some(on)
}

/// The accent frame around a small control that has the keyboard.
fn focus_frame(ui: &Ui, r: &Response) {
    if r.has_focus() {
        let stroke = Stroke::new(1.0, theme::palette(ui).accent);
        ui.painter()
            .rect_stroke(r.rect.expand(1.0), 0.0, stroke, StrokeKind::Outside);
    }
}

/// A part of a page that folds, for nesting (`▾ ☑ Title ⓘ`, its body indented under it along a thin line); no box
/// of its own, so parts in parts stay compact. The triangle and the title open and close it, the checkbox only
/// switches. The note and the warning mark show only while it is closed.
pub struct Fold {
    id: egui::Id,
    title: String,
    open: bool,
    check: Option<(Check, String)>,
    enabled: bool,
    tip: Option<String>,
    note: Option<String>,
    warning: Option<String>,
    delete: Option<String>,
}

/// What was clicked on a [`Fold`]'s title line.
#[derive(Debug, Clone, Copy, Default)]
pub struct FoldResponse {
    /// The triangle or the title: open it, or close it.
    pub toggled: bool,
    /// The checkbox's new value.
    pub checked: Option<bool>,
    pub delete_clicked: bool,
}

impl Fold {
    pub fn new(
        id: impl std::hash::Hash + std::fmt::Debug,
        title: impl Into<String>,
        open: bool,
    ) -> Self {
        Self {
            id: egui::Id::unique(id),
            title: title.into(),
            open,
            check: None,
            enabled: true,
            tip: None,
            note: None,
            warning: None,
            delete: None,
        }
    }

    /// A checkbox before the title, read out as `label`.
    pub fn check(mut self, state: Check, label: impl Into<String>) -> Self {
        self.check = Some((state, label.into()));
        self
    }

    /// Off: the checkbox and the title are greyed; it still opens and closes.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// An ⓘ after the title.
    pub fn tip(mut self, text: impl Into<String>) -> Self {
        self.tip = Some(text.into());
        self
    }

    /// Muted text at the end of the title line while closed.
    pub fn note(mut self, text: impl Into<String>) -> Self {
        self.note = Some(text.into());
        self
    }

    /// A warning `!` at the end of the title line while closed, `text` on hover.
    pub fn warning(mut self, text: Option<String>) -> Self {
        self.warning = text;
        self
    }

    /// A red `[ text ]` after the title and its ⓘ.
    pub fn delete(mut self, text: impl Into<String>) -> Self {
        self.delete = Some(text.into());
        self
    }

    pub fn show(self, ui: &mut Ui, body: impl FnOnce(&mut Ui)) -> FoldResponse {
        ui.push_id(self.id, |ui| {
            let (out, center) = ui.horizontal(|ui| self.title_line(ui)).inner;
            if self.open {
                let p = theme::palette(ui);
                // the body starts under what follows the triangle
                let indent = CHEVRON_WIDTH + ui.spacing().item_spacing.x;
                let rect = ui
                    .horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(indent);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = theme::metrics(ui.ctx()).item_spacing;
                            body(ui)
                        });
                    })
                    .response
                    .rect;
                ui.painter()
                    .vline(center, rect.y_range(), Stroke::new(1.0, p.line));
            }
            out
        })
        .inner
    }

    /// Draws the title line; what was clicked, and the triangle's centre.
    fn title_line(&self, ui: &mut Ui) -> (FoldResponse, f32) {
        let p = theme::palette(ui);
        let mut out = FoldResponse::default();
        let arrow = chevron(ui, self.open, &self.title);
        ui.ctx()
            .accesskit_node_builder(arrow.id, |b| b.set_expanded(self.open));
        focus_frame(ui, &arrow);
        if let Some((state, label)) = &self.check {
            out.checked = check_mixed(ui, self.enabled, *state, label);
        }
        let color = if self.enabled { p.text } else { p.disabled };
        // clicked with the pointer only: the triangle is the one stop for the keyboard
        let title = ui.add(
            egui::Label::new(RichText::new(&self.title).strong().color(color))
                .selectable(false)
                .sense(Sense::CLICK),
        );
        out.toggled = arrow.clicked() || title.clicked();
        if let Some(t) = &self.tip {
            tip(ui, t.clone());
        }
        if let Some(d) = &self.delete {
            out.delete_clicked = danger(ui, d).clicked();
        }
        if !self.open {
            if let Some(n) = &self.note {
                ui.label(RichText::new(n).color(p.muted));
            }
            if let Some(w) = &self.warning {
                let r = ui
                    .add(
                        egui::Label::new(RichText::new("!").color(p.warning)).sense(Sense::hover()),
                    )
                    .on_hover_hint(w);
                r.widget_info(|| WidgetInfo::labeled(Role::Label, true, w));
            }
        }
        (out, arrow.rect.center().x)
    }
}

/// Bold platform heading inside a section (`VRChat`, `Resonite`).
pub fn heading(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(RichText::new(text).strong())
}

/// Two columns of equal width side by side; `split` draws a line between them.
pub fn columns2<R>(
    ui: &mut Ui,
    split: bool,
    left: impl FnOnce(&mut Ui) -> R,
    right: impl FnOnce(&mut Ui) -> R,
) -> (R, R) {
    let p = theme::palette(ui);
    let gap = theme::metrics(ui.ctx()).section_gap;
    let width = ((ui.available_width() - gap) / 2.0).max(0.0);
    let top = ui.cursor().min;
    let mut out = None;
    let r = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let a = ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(width);
            left(ui)
        });
        let b = ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(width);
            right(ui)
        });
        out = Some((a.inner, b.inner));
    });
    if split {
        let x = top.x + width + gap / 2.0;
        ui.painter().line_segment(
            [
                Pos2::new(x, r.response.rect.top()),
                Pos2::new(x, r.response.rect.bottom()),
            ],
            Stroke::new(1.0, p.line),
        );
    }
    out.expect("both columns drawn")
}
