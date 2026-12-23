//! The rows of a list that can get long (task 154, doc/architecture.md, long lists): only the ones in view are built, the
//! others are blank space of the size they had when last drawn. The page looks and scrolls as if every row was there.
//!
//! In a plain column a row is whatever its closure adds; in an [`egui::Grid`] ([`Rows::grid`]) it is the row's cells,
//! and [`Rows::row`] ends the row.
//!
//! - A row not drawn before is drawn, to know its size, so rows may differ in height (an opened one, a wrapped text).
//! - `version` stands for everything the rows are drawn from (`views::Version`). When it changes, the
//!   rows in view are drawn with the new values at once, and once it rests for a frame every row is measured again. So
//!   dragging a value stays fast, and no size stays old. The same goes for a list with other rows or another order.
//! - The list's width may change too (the setup list or a preview is dragged, the window resized): the rows are measured
//!   for the new one once nothing is dragged, and the page scrolls by what the rows above the view grew or shrank
//!   ([`take_shift`]), so what is in view stays where it is.
//! - Drawn out of view too: the first and the last row and the ones around the row with the keyboard (Tab and the
//!   arrow keys go on from there), a row a drag started on, and while a menu is open every row that was drawn (one of
//!   them may own it).
//! - The ids of the widgets after a skipped row are the ones they would have with it.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Ui, vec2};

use crate::theme;

/// A list with fewer rows is simply drawn.
const FROM: usize = 40;
/// How far outside the view rows are still drawn, in points.
pub const MARGIN: f32 = 120.0;
/// Rows drawn on each side of the one with the keyboard.
const NEIGHBOURS: usize = 4;
/// Rows are measured until two passes agree, at most this often (a grid needs a pass to find its columns).
const MAX_PASSES: u32 = 6;

/// A row as last drawn.
#[derive(Clone, Copy)]
struct Size {
    width: f32,
    height: f32,
    /// How many automatic ids it takes in its parent.
    ids: usize,
    /// Drawn in the last pass.
    drawn: bool,
}

/// What a list remembers between passes.
#[derive(Default)]
struct Memory {
    rows: HashMap<u64, Size>,
    /// What every row was measured for; none: to be measured.
    measured: Option<u64>,
    /// The width of the list then.
    measured_room: f32,
    /// Of the last pass: what it was drawn for, its rows in order, its width, its number.
    version: u64,
    order: u64,
    room: f32,
    pass: u64,
    /// Passes measured in a row without agreeing.
    passes: u32,
    /// The rows with the keyboard and with a drag, by their place.
    focused: Option<usize>,
    dragged: Option<usize>,
}

/// Draws a list's rows; see the module's text. End it with [`Rows::end`].
pub struct Rows {
    id: egui::Id,
    memory: Memory,
    /// Not a list to skip rows in: too short, or egui only asks for its smallest size.
    all: bool,
    grid: Option<usize>,
    /// The grid's columns were kept as wide as they are in this pass.
    pinned: bool,
    measuring: bool,
    /// The width isn't the one the rows were measured for.
    resized: bool,
    /// How much the rows above the view grew, of the lists before this one too.
    shift: f32,
    /// The sizes differ from the last pass.
    changed: bool,
    /// Rows drawn in the last pass are drawn again.
    keep_drawn: bool,
    version: u64,
    order: DefaultHasher,
    old_room: f32,
    room: f32,
    count: usize,
    at: usize,
    #[cfg(test)]
    built: usize,
}

type Shared = Arc<Mutex<Option<Memory>>>;

impl Rows {
    /// The `count` rows of a list in a column. `id` names the list in `ui`.
    pub fn new(ui: &Ui, id: impl egui::AsIdSalt, version: u64, count: usize) -> Self {
        Self::make(ui, id, version, count, None)
    }

    /// The `count` rows of a grid with `columns` columns and the theme's `grid_spacing`; made and used inside
    /// [`egui::Grid::show`]. A header row is drawn before it.
    pub fn grid(
        ui: &Ui,
        id: impl egui::AsIdSalt,
        version: u64,
        count: usize,
        columns: usize,
    ) -> Self {
        Self::make(ui, id, version, count, Some(columns))
    }

    fn make(
        ui: &Ui,
        id: impl egui::AsIdSalt,
        version: u64,
        count: usize,
        grid: Option<usize>,
    ) -> Self {
        let id = ui.make_persistent_id(id).with("rows");
        let ctx = ui.ctx();
        let all = count < FROM || ui.is_sizing_pass() || ctx.memory(|m| m.everything_is_visible());
        let mut memory = Memory::default();
        if !all {
            let shared: Shared = ctx.data_mut(|d| d.get_temp_mut_or_default::<Shared>(id).clone());
            memory = shared
                .lock()
                .expect("not poisoned")
                .take()
                .unwrap_or_default();
        }
        let room = ui.max_rect().width();
        let mut h = DefaultHasher::new();
        (version, room.to_bits(), ctx.pixels_per_point().to_bits()).hash(&mut h);
        let version = h.finish();
        let pass = ctx.cumulative_pass_nr();
        debug_assert!(
            all || memory.rows.is_empty() || memory.pass != pass,
            "two lists share an id"
        );
        // shown again after another page was: nothing is being dragged, so it is measured right away
        let resized = !memory.rows.is_empty() && memory.measured_room != room;
        let rests = (memory.version == version || memory.pass + 1 < pass)
            && !(resized && ctx.dragged_id().is_some());
        if memory.version != version {
            memory.passes = 0;
        }
        let old_room = if memory.rows.is_empty() {
            room
        } else {
            memory.room
        };
        let measuring = !all && rests && memory.measured != Some(version);
        memory.pass = pass;
        Self {
            id,
            all,
            grid,
            pinned: false,
            measuring,
            resized,
            shift: shift(ctx),
            changed: false,
            keep_drawn: egui::Popup::is_any_open(ctx),
            version,
            order: DefaultHasher::new(),
            old_room,
            room,
            count,
            at: 0,
            memory,
            #[cfg(test)]
            built: 0,
        }
    }

    /// Draws the next row, or leaves its place blank (none). `key` tells it from the list's other rows and holds what
    /// only this view knows about its size (that it is open).
    pub fn row<R>(
        &mut self,
        ui: &mut Ui,
        key: impl Hash,
        draw: impl FnOnce(&mut Ui) -> R,
    ) -> Option<R> {
        self.row_kept(ui, key, false, draw)
    }

    /// [`Self::row`], drawn wherever it is when `keep`: a row to scroll to.
    pub fn row_kept<R>(
        &mut self,
        ui: &mut Ui,
        key: impl Hash,
        keep: bool,
        draw: impl FnOnce(&mut Ui) -> R,
    ) -> Option<R> {
        let at = self.at;
        self.at += 1;
        if self.all {
            let r = draw(ui);
            if self.grid.is_some() {
                ui.end_row();
            }
            return Some(r);
        }
        let mut h = DefaultHasher::new();
        key.hash(&mut h);
        let key = h.finish();
        key.hash(&mut self.order);
        let known = self.memory.rows.get(&key).copied();
        if let Some(size) = known
            && !self.measuring
            && !keep
            && !self.drawn_anyway(at, &size)
            && !in_view(ui, size.height)
        {
            self.blank(ui, &size);
            self.memory.rows.insert(
                key,
                Size {
                    drawn: false,
                    ..size
                },
            );
            return None;
        }
        #[cfg(test)]
        {
            self.built += 1;
        }
        let top = ui.cursor().top();
        let (r, width, ids) = if self.grid.is_some() {
            let first = ui.next_auto_id();
            let r = draw(ui);
            let ids = ids_since(ui, first);
            ui.end_row();
            (r, 0.0, ids)
        } else {
            let r = ui.scope(draw);
            (r.inner, r.response.rect.width(), 1)
        };
        let bottom = ui.cursor().top();
        let height = bottom - top - self.gap(ui);
        self.note_place(ui, at, top, bottom);
        let same = known.is_some_and(|s| {
            (s.height - height).abs() < 0.05 && (s.width - width).abs() < 0.05 && s.ids == ids
        });
        self.changed |= !same;
        if self.measuring
            && self.resized
            && let Some(before) = known
            && top - self.shift + before.height <= ui.clip_rect().top()
        {
            self.shift += height - before.height;
        }
        self.memory.rows.insert(
            key,
            Size {
                width,
                height,
                ids,
                drawn: true,
            },
        );
        Some(r)
    }

    /// Remembers the rows for the next pass.
    pub fn end(mut self, ui: &Ui) {
        if self.all {
            return;
        }
        let order = self.order.finish();
        let m = &mut self.memory;
        if m.order != order {
            m.passes = 0;
        }
        if self.measuring {
            m.passes += 1;
            if (!self.changed && m.order == order) || m.passes >= MAX_PASSES {
                m.measured = Some(self.version);
                m.measured_room = self.room;
            }
            if self.resized {
                let shift = (m.pass, self.shift);
                ui.ctx().data_mut(|d| d.insert_temp(shift_id(), shift));
            }
        } else if m.order != order || (self.changed && m.passes < MAX_PASSES) {
            // other rows: the columns may be narrower now; a row in view with another size: others may have one too
            m.measured = None;
        }
        if m.measured != Some(self.version) {
            ui.ctx().request_repaint();
        }
        m.order = order;
        m.version = self.version;
        m.room = self.room;
        if m.rows.len() > 4 * self.at.max(FROM) {
            // rows of long ago (another filter, another project)
            m.rows.clear();
            m.measured = None;
        }
        #[cfg(test)]
        ui.ctx().data_mut(|d| {
            let lists = d.get_temp_mut_or_default::<Built>(egui::Id::unique("rows-built"));
            lists.insert(self.id, (m.pass, self.built, self.at));
        });
        let shared: Shared = ui
            .ctx()
            .data_mut(|d| d.get_temp_mut_or_default::<Shared>(self.id).clone());
        *shared.lock().expect("not poisoned") = Some(self.memory);
    }

    /// The gap after a row.
    fn gap(&self, ui: &Ui) -> f32 {
        if self.grid.is_some() {
            theme::metrics(ui.ctx()).grid_spacing.y
        } else {
            ui.spacing().item_spacing.y
        }
    }

    fn drawn_anyway(&self, at: usize, size: &Size) -> bool {
        let near = |i: Option<usize>, by: usize| i.is_some_and(|i| i.abs_diff(at) <= by);
        at == 0
            || at + 1 == self.count
            || near(self.memory.focused, NEIGHBOURS)
            || near(self.memory.dragged, 0)
            || (self.keep_drawn && size.drawn)
    }

    /// The place of a row that is not drawn.
    fn blank(&mut self, ui: &mut Ui, size: &Size) {
        let Some(columns) = self.grid else {
            // a row that filled the list fills it at its new width too
            let width = size.width.min(if self.room == self.old_room {
                f32::INFINITY
            } else {
                self.room
            });
            ui.allocate_space(vec2(width, size.height));
            return;
        };
        let mut taken = 1;
        if self.pinned {
            ui.allocate_space(vec2(0.0, size.height));
        } else {
            // one blank row keeps the columns as wide as they were in the last pass
            self.pinned = true;
            taken = columns;
            for _ in 0..columns {
                let width = ui.available_width();
                ui.allocate_space(vec2(width, size.height));
            }
        }
        ui.skip_ahead_auto_ids(size.ids.saturating_sub(taken));
        ui.end_row();
    }

    /// Notes whether the row between `top` and `bottom` has the keyboard or a drag.
    fn note_place(&mut self, ui: &Ui, at: usize, top: f32, bottom: f32) {
        let here = |id: Option<egui::Id>| {
            id.and_then(|id| ui.ctx().read_response(id))
                .is_some_and(|r| {
                    r.layer_id == ui.layer_id()
                        && (top..bottom).contains(&r.rect.center().y)
                        && r.rect.intersects(ui.max_rect())
                })
        };
        let note = |place: &mut Option<usize>, here: bool| {
            if here {
                *place = Some(at);
            } else if *place == Some(at) {
                *place = None;
            }
        };
        let focused = here(ui.memory(|m| m.focused()));
        let dragged = here(ui.ctx().dragged_id());
        note(&mut self.memory.focused, focused);
        note(&mut self.memory.dragged, dragged);
    }
}

fn shift_id() -> egui::Id {
    egui::Id::unique("rows-shift")
}

/// How much the rows above the view grew in this pass so far, because their lists have another width.
fn shift(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<(u64, f32)>(shift_id()))
        .filter(|(pass, _)| *pass == ctx.cumulative_pass_nr())
        .map_or(0.0, |(_, shift)| shift)
}

/// For the scroll area around lists, after it was drawn: how far to scroll on so that what was in view stays there.
pub fn take_shift(ctx: &egui::Context) -> f32 {
    let shift = shift(ctx);
    ctx.data_mut(|d| d.remove::<(u64, f32)>(shift_id()));
    shift
}

/// Whether a row of this height would be in view (or close to it) at the cursor.
fn in_view(ui: &Ui, height: f32) -> bool {
    let top = ui.cursor().top();
    let view = ui.clip_rect().y_range().expand(MARGIN);
    top <= view.max && top + height >= view.min
}

/// How many automatic ids `ui` gave since its next one was `first`: egui keeps the count to itself, but goes back
/// when it skips ahead all the way round.
fn ids_since(ui: &mut Ui, first: egui::Id) -> usize {
    const MOST: usize = 10_000;
    let mut n = 0;
    while ui.next_auto_id() != first && n < MOST {
        ui.skip_ahead_auto_ids(usize::MAX);
        n += 1;
    }
    ui.skip_ahead_auto_ids(n);
    n
}

/// Tests: per list the pass it was last drawn in, the rows built then, and all its rows.
#[cfg(test)]
type Built = HashMap<egui::Id, (u64, usize, usize)>;

/// The rows built in the last pass and all the rows, of the long lists it showed.
#[cfg(test)]
pub fn built(ctx: &egui::Context) -> (usize, usize) {
    let lists = ctx.data(|d| d.get_temp::<Built>(egui::Id::unique("rows-built")));
    let lists = lists.unwrap_or_default();
    let last = lists.values().map(|(pass, ..)| *pass).max();
    lists
        .values()
        .filter(|(pass, ..)| Some(*pass) == last)
        .fold((0, 0), |(b, a), (_, built, all)| (b + built, a + all))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Id, RawInput, Rect, ScrollArea, pos2};

    /// How a list of 200 rows of differing height is drawn.
    #[derive(Clone, Copy)]
    struct Way {
        lazy: bool,
        grid: bool,
        /// How much every third row is higher, and what the rows are drawn for.
        extra: f32,
        version: u64,
        offset: f32,
    }

    /// The content's size, the rows drawn with the place and id of the widget in them, and the id of the one after.
    type Drawn = (egui::Vec2, Vec<(usize, Rect, Id)>, Id);

    #[allow(clippy::disallowed_methods)] // no mouse here
    fn pass(ctx: &Context, w: Way) -> Drawn {
        let mut drawn = Vec::new();
        let mut after = Id::NULL;
        let mut size = egui::Vec2::ZERO;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))),
            ..Default::default()
        };
        let mut row = |ui: &mut Ui, i: usize| {
            let height = 20.0 + if i.is_multiple_of(3) { w.extra } else { 0.0 };
            // the widest one in the middle: out of view at the start and at the end
            let width = if i == 100 { 200.0 } else { 50.0 };
            ui.allocate_space(vec2(width, height));
            let r = ui.button(format!("{i}"));
            drawn.push((i, r.rect, r.id));
        };
        let mut out = ctx.run_ui(input, |ui| {
            let out = ScrollArea::vertical()
                .vertical_scroll_offset(w.offset)
                .show(ui, |ui| {
                    if w.grid {
                        egui::Grid::new("grid")
                            .spacing(theme::metrics(ui.ctx()).grid_spacing)
                            .show(ui, |ui| {
                                if w.lazy {
                                    let mut rows = Rows::grid(ui, "rows", w.version, 200, 2);
                                    for i in 0..200 {
                                        rows.row(ui, i, |ui| row(ui, i));
                                    }
                                    rows.end(ui);
                                } else {
                                    for i in 0..200 {
                                        row(ui, i);
                                        ui.end_row();
                                    }
                                }
                            });
                    } else if w.lazy {
                        let mut rows = Rows::new(ui, "rows", w.version, 200);
                        for i in 0..200 {
                            rows.row(ui, i, |ui| row(ui, i));
                        }
                        rows.end(ui);
                    } else {
                        for i in 0..200 {
                            ui.scope(|ui| row(ui, i));
                        }
                    }
                    after = ui.next_auto_id();
                });
            size = out.content_size;
        });
        out.textures_delta.clear();
        (size, drawn, after)
    }

    /// Scrolled anywhere, and after its rows changed their size, a list is laid out as if every row was drawn, with
    /// the same widget ids, but draws only a few.
    #[test]
    fn lays_out_as_if_every_row_was_drawn() {
        for grid in [false, true] {
            let context = || {
                let ctx = Context::default();
                theme::Theme::default().apply(&ctx);
                ctx
            };
            let (lazy, full) = (context(), context());
            for (version, extra, offset) in [
                (1, 7.0, 0.0_f32),
                (1, 7.0, 2500.0),
                (1, 7.0, 1e6),
                (2, 30.0, 1e6),
                (2, 30.0, 1500.0),
                (3, 0.0, 1500.0),
            ] {
                let way = |lazy, length: f32| Way {
                    lazy,
                    grid,
                    extra,
                    version,
                    offset: offset.min((length - 300.0).max(0.0)),
                };
                let mut a = pass(&lazy, way(true, 0.0));
                let mut b = pass(&full, way(false, 0.0));
                for _ in 0..8 {
                    a = pass(&lazy, way(true, a.0.y));
                    b = pass(&full, way(false, b.0.y));
                }
                let at = format!("grid {grid}, version {version}, offset {offset}");
                assert!((a.0 - b.0).length() < 0.5, "{at}: {} {}", a.0, b.0);
                assert_eq!(a.2, b.2, "{at}");
                assert!(a.1.len() < 40, "{at}: {} drawn", a.1.len());
                let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
                assert!(a.1.iter().any(|(_, r, _)| view.intersects(*r)), "{at}");
                for (i, rect, id) in &a.1 {
                    let (_, r, d) = &b.1[*i];
                    assert_eq!(id, d, "{at}, row {i}");
                    assert!((rect.min - r.min).length() < 0.5, "{at}, row {i}");
                }
                // and none in view is missing
                for (i, rect, _) in &b.1 {
                    let there = a.1.iter().any(|(j, ..)| j == i);
                    assert!(there || !view.intersects(*rect), "{at}, row {i}");
                }
            }
        }
    }
}
