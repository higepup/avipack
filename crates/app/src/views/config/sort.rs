//! Tables sorted by a click on a column's header (task 098): a click sorts by that column ascending, the next
//! descending, the next puts the rows back in their own order (the model's, or the order the user moved them into).
//! Another column's header starts again at ascending. Per table, kept while the app runs, not saved.
//!
//! Only columns the table doesn't edit are sortable (names, triangle counts, sizes read from the files, the memory a
//! texture takes): rows don't move under the pointer while the user drags a slider or paints switches. A value one
//! of them follows (a texture's memory after its size is picked) moves its row once, after the pick.

use std::cmp::Ordering;

use eframe::egui::{self, Id, RichText, Sense};

use super::Ctx;

/// How a table is sorted: the column (its index in the header) and the direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sort {
    pub column: usize,
    pub descending: bool,
}

/// A value rows are sorted by.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Key {
    /// Compared without case, numbers in it by value (`Hair 2` before `Hair 10`).
    Text(String),
    Num(f64),
}

impl Key {
    fn cmp(&self, other: &Key) -> Ordering {
        match (self, other) {
            (Key::Num(a), Key::Num(b)) => a.total_cmp(b),
            (Key::Text(a), Key::Text(b)) => natural(a, b),
            (Key::Num(_), Key::Text(_)) => Ordering::Less,
            (Key::Text(_), Key::Num(_)) => Ordering::Greater,
        }
    }
}

/// Text compared without case, runs of digits by their value.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let num = |it: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut s = String::new();
                    while let Some(d) = it.next_if(char::is_ascii_digit) {
                        s.push(d);
                    }
                    s
                };
                let (x, y) = (num(&mut a), num(&mut b));
                let (xt, yt) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let o = xt.len().cmp(&yt.len()).then_with(|| xt.cmp(yt));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// The table `table`'s sort, if it is sorted.
pub(super) fn get(ctx: &egui::Context, table: &str) -> Option<Sort> {
    ctx.data(|d| d.get_temp::<Option<Sort>>(id(table)))
        .flatten()
}

fn id(table: &str) -> Id {
    Id::unique(("table-sort", table))
}

/// What a click on `column`'s header makes of `now`: ascending, descending, unsorted.
fn next(now: Option<Sort>, column: usize) -> Option<Sort> {
    match now {
        Some(s) if s.column == column && !s.descending => Some(Sort {
            column,
            descending: true,
        }),
        Some(s) if s.column == column => None,
        _ => Some(Sort {
            column,
            descending: false,
        }),
    }
}

/// A sortable column's header: its name (muted, as `Ctx::label`; in the text colour while the table is sorted by
/// it, with a `▴` / `▾` triangle after it).
/// A click changes the sort ([`next`]). Reported as a column header with its sort direction.
pub(super) fn header(
    ui: &mut egui::Ui,
    c: &Ctx,
    table: &str,
    column: usize,
    key: &str,
) -> egui::Response {
    let now = get(ui.ctx(), table);
    let name = c.tr(key);
    let sorted = now.filter(|s| s.column == column);
    // the sorted column's name in the text colour, the others muted
    let colour = if sorted.is_some() {
        c.palette.text
    } else {
        c.palette.muted
    };
    let r = ui.add(egui::Label::new(RichText::new(&name).color(colour)).sense(Sense::click()));
    // `▴` / `▾` as a small triangle in the gap after the name: the column keeps its width, sorted or not
    if let Some(s) = sorted {
        let at = egui::pos2(r.rect.right() + 6.0, r.rect.center().y);
        let (w, h) = (3.5, 3.0);
        let pts = if s.descending {
            vec![
                at + egui::vec2(-w, -h),
                at + egui::vec2(w, -h),
                at + egui::vec2(0.0, h),
            ]
        } else {
            vec![
                at + egui::vec2(-w, h),
                at + egui::vec2(w, h),
                at + egui::vec2(0.0, -h),
            ]
        };
        ui.painter().add(egui::Shape::convex_polygon(
            pts,
            c.palette.accent,
            egui::Stroke::NONE,
        ));
    }
    let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::ColumnHeader, true, &name));
    ui.ctx().accesskit_node_builder(r.id, |b| {
        b.add_action(egui::accesskit::Action::Click);
        match now {
            Some(s) if s.column == column => b.set_sort_direction(if s.descending {
                egui::accesskit::SortDirection::Descending
            } else {
                egui::accesskit::SortDirection::Ascending
            }),
            _ => b.set_sort_direction(egui::accesskit::SortDirection::Other),
        }
    });
    if r.clicked() {
        let new = next(now, column);
        ui.ctx().data_mut(|d| d.insert_temp(id(table), new));
    }
    r
}

/// Sorts `rows` by the table's sort, `key` giving a row's value in a column; unsorted, they stay as they are. Rows
/// with equal values keep their own order.
pub(super) fn apply<T>(sort: Option<Sort>, rows: &mut [T], key: impl Fn(&T, usize) -> Key) {
    let Some(s) = sort else {
        return;
    };
    rows.sort_by(|a, b| {
        let o = key(a, s.column).cmp(&key(b, s.column));
        if s.descending { o.reverse() } else { o }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_cycles_ascending_descending_unsorted() {
        let asc = Some(Sort {
            column: 1,
            descending: false,
        });
        let desc = Some(Sort {
            column: 1,
            descending: true,
        });
        assert_eq!(next(None, 1), asc);
        assert_eq!(next(asc, 1), desc);
        assert_eq!(next(desc, 1), None);
        // another column starts again at ascending
        assert_eq!(
            next(desc, 2),
            Some(Sort {
                column: 2,
                descending: false
            })
        );
    }

    #[test]
    fn text_sorts_without_case_and_numbers_by_value() {
        let mut rows = vec!["hair 10", "Body", "Hair 2", "arm"];
        let sort = Some(Sort {
            column: 0,
            descending: false,
        });
        apply(sort, &mut rows, |r, _| Key::Text((*r).to_owned()));
        assert_eq!(rows, ["arm", "Body", "Hair 2", "hair 10"]);
        apply(
            Some(Sort {
                column: 0,
                descending: true,
            }),
            &mut rows,
            |r, _| Key::Text((*r).to_owned()),
        );
        assert_eq!(rows, ["hair 10", "Hair 2", "Body", "arm"]);
    }

    #[test]
    fn equal_values_keep_their_order() {
        let mut rows = vec![("b", 1.0), ("a", 2.0), ("c", 1.0)];
        apply(
            Some(Sort {
                column: 1,
                descending: false,
            }),
            &mut rows,
            |r, _| Key::Num(r.1),
        );
        assert_eq!(rows, [("b", 1.0), ("c", 1.0), ("a", 2.0)]);
    }
}
