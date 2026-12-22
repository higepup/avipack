//! Hover hints (doc/ui/shell.md, hints): the one way text is shown on hover, so every hint looks the same.
//!
//! The text's own lines are kept. The whole markup:
//! - a blank line starts a new paragraph;
//! - a line starting with `- ` is a list item: drawn with a bullet, its wrapped lines under its text;
//! - `Name: ` at the start of an item (up to [`NAME_MAX`] letters) is set apart, for the name of an option.

use std::sync::Arc;

use eframe::egui::{
    Color32, FontId, Frame, Galley, Label, Margin, Rect, Response, TextFormat, TextStyle, Ui,
    accesskit::Role, pos2, text::LayoutJob, vec2,
};

use crate::theme;

/// The longest `Name:` of a list item, so a sentence with a colon in it isn't taken for one.
const NAME_MAX: usize = 40;
/// Where an item's text starts; its bullet is in the space before it.
const INDENT: f32 = 14.0;
/// Padding inside the tooltip's own frame.
const MARGIN: Margin = Margin::symmetric(5, 4);
/// What a hint keeps free of the window's width and height (frames, paddings, a little space around it).
const KEEP_FREE: f32 = 32.0;

/// One line of a hint.
#[derive(Debug, PartialEq)]
struct Line<'a> {
    /// After a blank line: a new paragraph.
    apart: bool,
    /// A list item, with the option's name (its colon included) if it starts with one.
    item: Option<&'a str>,
    /// The text, for an item without the name.
    text: &'a str,
}

fn parse(text: &str) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    let mut apart = false;
    for l in text.lines() {
        let l = l.trim_end();
        if l.is_empty() {
            apart = !lines.is_empty();
            continue;
        }
        let (item, text) = match l.strip_prefix("- ") {
            Some(t) => {
                let name = t
                    .find(": ")
                    .filter(|&i| t[..i].chars().count() <= NAME_MAX && !t[..i].contains(". "))
                    .map_or(0, |i| i + 1);
                (Some(&t[..name]), &t[name..])
            }
            None => (None, l),
        };
        lines.push(Line { apart, item, text });
        apart = false;
    }
    lines
}

/// A hint's text without the markup, one line per paragraph or item: for screen readers.
pub fn plain(text: &str) -> String {
    parse(text)
        .iter()
        .map(|l| format!("{}{}", l.item.unwrap_or_default(), l.text))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A hint with a list made in code: `intro` and one item per entry.
pub fn with_list<S: AsRef<str>>(intro: &str, items: impl IntoIterator<Item = S>) -> String {
    let mut out = intro.to_owned();
    for i in items {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("- ");
        out.push_str(i.as_ref());
    }
    out
}

/// A laid out hint: the space above each line, whether it is an item, and its text.
struct Laid {
    rows: Vec<(f32, bool, Arc<Galley>)>,
    height: f32,
}

fn lay_out(ui: &Ui, lines: &[Line<'_>], font: &FontId, width: f32) -> Laid {
    let (text, name) = {
        let p = theme::palette(ui);
        (p.text, p.accent)
    };
    let mut height = 0.0;
    let mut rows = Vec::with_capacity(lines.len());
    for (i, l) in lines.iter().enumerate() {
        let above = match (i, l.apart) {
            (0, _) => 0.0,
            (_, true) => 9.0,
            (_, false) => 3.0,
        };
        let mut job = LayoutJob::default();
        job.wrap.max_width = width - if l.item.is_some() { INDENT } else { 0.0 };
        let mut add = |t: &str, c: Color32| {
            if !t.is_empty() {
                job.append(t, 0.0, TextFormat::simple(font.clone(), c));
            }
        };
        add(l.item.unwrap_or_default(), name);
        add(l.text, text);
        let galley = ui.painter().layout_job(job);
        height += above + galley.size().y;
        rows.push((above, l.item.is_some(), galley));
    }
    Laid { rows, height }
}

/// The smallest text a hint is drawn with, when the window has no room for it otherwise.
const SMALLEST: f32 = 8.0;

/// Lays the hint out at the usual width; one too tall for the window gets wider, then smaller text.
fn fit(ui: &Ui, lines: &[Line<'_>]) -> Laid {
    let window = ui.ctx().content_rect().size() - vec2(KEEP_FREE, KEEP_FREE);
    let mut font = TextStyle::Body.resolve(ui.style());
    let mut width = theme::metrics(ui.ctx()).hint_width.min(window.x);
    loop {
        let laid = lay_out(ui, lines, &font, width);
        if laid.height <= window.y || (width >= window.x && font.size <= SMALLEST) {
            return laid;
        }
        if width < window.x {
            width = (width * 1.15).min(window.x);
        } else {
            font.size -= 1.0;
        }
    }
}

fn show(ui: &mut Ui, text: &str) {
    let lines = parse(text);
    let laid = fit(ui, &lines);
    let bullet = theme::palette(ui).muted;
    Frame::NONE.inner_margin(MARGIN).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.spacing_mut().interact_size.y = 0.0;
        for (above, item, galley) in laid.rows {
            ui.add_space(above);
            if !item {
                ui.add(Label::new(galley));
                continue;
            }
            let first = galley.rows.first().map_or(0.0, |r| r.height());
            ui.horizontal_top(|ui| {
                ui.add_space(INDENT);
                let r = ui.add(Label::new(galley)).rect;
                // drawn, so it needs no glyph of the font
                let at = pos2(r.left() - INDENT + 5.0, r.top() + first / 2.0);
                ui.painter()
                    .rect_filled(Rect::from_center_size(at, vec2(3.0, 3.0)), 0.0, bullet);
            });
        }
    });
}

/// Reports the hint as the widget's description, and as its name if it has none, as egui's `on_hover_text` does.
fn describe(r: &Response, text: &str) {
    // only widgets that report themselves; no new nodes for hover-only areas
    if !r.ctx.has_accesskit_node(r.id) {
        return;
    }
    let text = plain(text);
    r.ctx.accesskit_node_builder(r.id, |node| {
        if node.description().is_none() {
            node.set_description(text.clone());
        }
        // a label is named by its value
        if node.role() != Role::Label
            && node.labelled_by().is_empty()
            && node.label().is_none_or(str::is_empty)
        {
            node.set_label(text);
        }
    });
}

/// Hints on a widget, used instead of egui's `on_hover_text`.
pub trait HintExt {
    /// Shows `text` as a hint while the widget is hovered.
    fn on_hover_hint(self, text: impl AsRef<str>) -> Self;
    /// The same for a widget that is greyed out.
    fn on_disabled_hover_hint(self, text: impl AsRef<str>) -> Self;
}

impl HintExt for Response {
    fn on_hover_hint(self, text: impl AsRef<str>) -> Self {
        describe(&self, text.as_ref());
        self.on_hover_ui(|ui| show(ui, text.as_ref()))
    }

    fn on_disabled_hover_hint(self, text: impl AsRef<str>) -> Self {
        self.on_disabled_hover_ui(|ui| show(ui, text.as_ref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_items_and_names() {
        let text = "What it does.\n\nModes:\n- Off: not used: at all.\n- a sentence. With a colon: here\n- plain\n\n";
        let line = |apart, item, text| Line { apart, item, text };
        assert_eq!(
            parse(text),
            [
                line(false, None, "What it does."),
                line(true, None, "Modes:"),
                line(false, Some("Off:"), " not used: at all."),
                line(false, Some(""), "a sentence. With a colon: here"),
                line(false, Some(""), "plain"),
            ]
        );
        assert_eq!(
            plain(text),
            "What it does.\nModes:\nOff: not used: at all.\na sentence. With a colon: here\nplain"
        );
        assert_eq!(with_list("Bones:", ["a", "b"]), "Bones:\n- a\n- b");
        assert_eq!(with_list("", ["a", "b"]), "- a\n- b");
    }
}
