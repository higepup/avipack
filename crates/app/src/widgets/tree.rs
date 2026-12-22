//! The rows of a tree (the toggles' menu, doc/ui/toggles.md, task 068) and the hand-drawn icons they and their
//! right-click menu use. The bundled font has no such glyphs, so the icons are lines and shapes, drawn in the row's
//! text colour.

use crate::widgets::HintExt as _;
use eframe::egui::{
    self, Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
    accesskit::Role, pos2, vec2,
};

use super::{font, list_row_layout, row_height};
use crate::theme::{self, Palette};

/// An icon drawn by [`paint_icon`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// A submenu (and the top menu): a folder.
    Folder,
    /// A toggle (one on a single shape key too): a switch.
    Toggle,
    /// A slider: a bar with its knob.
    Slider,
    /// A cycler (task 078): a ring with an arrow head.
    Cycler,
    Copy,
    Paste,
    Duplicate,
    Delete,
    /// New submenu: a folder with a plus.
    AddFolder,
    /// Add toggle: a switch with a plus.
    AddToggle,
    /// Add cycler: a cycler with a plus.
    AddCycler,
    /// A takeover (task 128): a filled switch over an outlined one, on top of it.
    Takeover,
    /// Add takeover: a takeover with a plus.
    AddTakeover,
    // Across the app (added 2026-12-17: "use more icons"): tabs, the setup list, buttons.
    /// A file (a sheet with a folded corner): Inputs, picking files.
    File,
    /// Three sliders: Avatar setup.
    Setup,
    /// A tick: done, checked (the Build tab's results).
    Check,
    /// A bar chart: Statistics.
    Chart,
    /// A box with its lid: Build, the packages.
    Package,
    /// A wire cube: meshes.
    Mesh,
    /// A diamond with a dot (Blender's shape key mark): shape keys.
    ShapeKey,
    /// A bone: PhysBones.
    Bone,
    /// A picture (a frame with a hill and a sun): textures.
    Image,
    /// A ball with a shine: a material (a toggle that swaps one, task 097).
    Material,
    /// A head and shoulders: the avatar setup of a platform (Resonite).
    Avatar,
    /// Two arrows in a circle: read again.
    Refresh,
    /// A globe: a platform (Resonite's heading in the setup list).
    Globe,
    /// Two links of a chain: the live link to the game (In-world avatar).
    Link,
    /// A window's side list with an arrow to the left: collapse the list to its icons (task 142).
    CollapseList,
    /// The same with the arrow to the right: expand it.
    ExpandList,
    /// A gear: settings.
    Gear,
    /// A triangle pointing right: play (the Bones preview's dances, task 117).
    Play,
    /// Two bars: pause.
    Pause,
    /// An arrow coming down into a tray: take something into the app (the live link's Take, task 132).
    Take,
    /// An arrow going up out of a tray: send something out to the game (the live link's Send, task 132).
    Send,
    /// A triangle with an exclamation mark: a warning (the slot picker's bare avatar root, task 145).
    Warning,
    /// Nothing: a menu row without a mark (an unticked check row, task 116).
    Blank,
}

/// Width an icon takes in a row, with the space after it.
pub const ICON_WIDTH: f32 = 18.0;

/// Draws `icon` centred on `c`, about 12 points across.
/// `bg` is what the icon is drawn on (the plus of an "add" icon is set into it).
pub fn paint_icon(painter: &Painter, c: Pos2, icon: Icon, color: Color32, bg: Color32) {
    let s = Stroke::new(1.2, color);
    let plus = |at: Pos2| {
        let r = 2.6;
        painter.line_segment([at - vec2(r, 0.0), at + vec2(r, 0.0)], s);
        painter.line_segment([at - vec2(0.0, r), at + vec2(0.0, r)], s);
    };
    let folder = |c: Pos2| {
        let pts = vec![
            c + vec2(-6.0, -4.5),
            c + vec2(-2.0, -4.5),
            c + vec2(-0.5, -3.0),
            c + vec2(6.0, -3.0),
            c + vec2(6.0, 4.5),
            c + vec2(-6.0, 4.5),
        ];
        painter.add(Shape::closed_line(pts, s));
        painter.line_segment([c + vec2(-6.0, -1.0), c + vec2(6.0, -1.0)], s);
    };
    let switch = |c: Pos2| {
        let r = Rect::from_center_size(c, vec2(12.0, 7.0));
        painter.rect_stroke(r, 3.5, s, StrokeKind::Middle);
        painter.circle_filled(c + vec2(2.5, 0.0), 2.0, color);
    };
    let sheet = |r: Rect| painter.rect_stroke(r, 0.0, s, StrokeKind::Middle);
    // three quarters of a ring, open at the top right, with an arrow head at its end
    let cycle = |c: Pos2| {
        let r = 4.8;
        let pts: Vec<Pos2> = (0..=18)
            .map(|i| {
                let a = std::f32::consts::FRAC_PI_2 * (-0.6 + 3.0 * i as f32 / 18.0);
                c + vec2(a.cos() * r, -a.sin() * r)
            })
            .collect();
        painter.add(Shape::line(pts, s));
        let tip = c + vec2(r * 0.95, -r * 0.3);
        painter.add(Shape::convex_polygon(
            vec![
                tip + vec2(-2.6, -0.6),
                tip + vec2(2.2, -1.4),
                tip + vec2(0.4, 2.6),
            ],
            color,
            Stroke::NONE,
        ));
    };
    // a switch outline behind, a filled switch (its knob cut out) in front of it
    let takeover = |c: Pos2| {
        let back = Rect::from_center_size(c + vec2(-1.5, -2.5), vec2(10.0, 6.0));
        painter.rect_stroke(back, 3.0, s, StrokeKind::Middle);
        let front = Rect::from_center_size(c + vec2(1.5, 2.0), vec2(10.0, 6.0));
        painter.rect_filled(front.expand(1.2), 4.2, bg);
        painter.rect_filled(front, 3.0, color);
        painter.circle_filled(front.center() + vec2(2.2, 0.0), 1.6, bg);
    };
    match icon {
        Icon::Folder => folder(c),
        Icon::Takeover => takeover(c),
        Icon::AddTakeover => {
            takeover(c + vec2(-1.5, -1.5));
            painter.rect_filled(
                Rect::from_center_size(c + vec2(4.0, 3.5), vec2(7.0, 7.0)),
                0.0,
                bg,
            );
            plus(c + vec2(4.0, 3.5));
        }
        Icon::Toggle => switch(c),
        Icon::Slider => {
            painter.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], s);
            painter.rect_filled(
                Rect::from_center_size(c + vec2(-1.5, 0.0), vec2(3.5, 8.0)),
                0.0,
                color,
            );
        }
        Icon::Cycler => cycle(c),
        Icon::Copy => {
            sheet(Rect::from_min_size(c + vec2(-5.5, -5.5), vec2(7.5, 8.5)));
            sheet(Rect::from_min_size(c + vec2(-2.0, -2.5), vec2(7.5, 8.5)));
        }
        Icon::Paste => {
            sheet(Rect::from_min_size(c + vec2(-5.0, -4.0), vec2(10.0, 10.0)));
            painter.rect_filled(
                Rect::from_center_size(c + vec2(0.0, -4.5), vec2(5.0, 2.5)),
                0.0,
                color,
            );
            painter.line_segment([c + vec2(-2.5, 0.5), c + vec2(2.5, 0.5)], s);
            painter.line_segment([c + vec2(-2.5, 3.0), c + vec2(2.5, 3.0)], s);
        }
        Icon::Duplicate => {
            sheet(Rect::from_min_size(c + vec2(-5.5, -5.5), vec2(7.5, 8.5)));
            sheet(Rect::from_min_size(c + vec2(-2.0, -2.5), vec2(7.5, 8.5)));
            plus(c + vec2(1.75, 1.75));
        }
        Icon::Delete => {
            painter.line_segment([c + vec2(-5.5, -3.5), c + vec2(5.5, -3.5)], s);
            painter.line_segment([c + vec2(-1.5, -5.5), c + vec2(1.5, -5.5)], s);
            let pts = vec![
                c + vec2(-4.0, -3.5),
                c + vec2(-3.0, 5.5),
                c + vec2(3.0, 5.5),
                c + vec2(4.0, -3.5),
            ];
            painter.add(Shape::line(pts, s));
            painter.line_segment([c + vec2(0.0, -1.5), c + vec2(0.0, 3.5)], s);
        }
        Icon::AddFolder => {
            folder(c + vec2(-1.0, 0.0));
            painter.rect_filled(
                Rect::from_center_size(c + vec2(4.0, 3.5), vec2(7.0, 7.0)),
                0.0,
                bg,
            );
            plus(c + vec2(4.0, 3.5));
        }
        Icon::AddCycler => {
            cycle(c + vec2(-1.0, -1.5));
            painter.rect_filled(
                Rect::from_center_size(c + vec2(4.0, 3.5), vec2(7.0, 7.0)),
                0.0,
                bg,
            );
            plus(c + vec2(4.0, 3.5));
        }
        Icon::AddToggle => {
            switch(c + vec2(-1.0, -1.5));
            painter.rect_filled(
                Rect::from_center_size(c + vec2(4.0, 3.5), vec2(7.0, 7.0)),
                0.0,
                bg,
            );
            plus(c + vec2(4.0, 3.5));
        }
        Icon::File => {
            let pts = vec![
                c + vec2(-4.5, -6.0),
                c + vec2(1.5, -6.0),
                c + vec2(4.5, -3.0),
                c + vec2(4.5, 6.0),
                c + vec2(-4.5, 6.0),
            ];
            painter.add(Shape::closed_line(pts, s));
            painter.add(Shape::line(
                vec![
                    c + vec2(1.5, -6.0),
                    c + vec2(1.5, -3.0),
                    c + vec2(4.5, -3.0),
                ],
                s,
            ));
            painter.line_segment([c + vec2(-2.5, 0.0), c + vec2(2.5, 0.0)], s);
            painter.line_segment([c + vec2(-2.5, 2.8), c + vec2(2.5, 2.8)], s);
        }
        Icon::Setup => {
            for (y, knob) in [(-4.0, 2.5), (0.0, -2.5), (4.0, 0.5)] {
                painter.line_segment([c + vec2(-6.0, y), c + vec2(6.0, y)], s);
                painter.circle_filled(c + vec2(knob, y), 1.9, color);
            }
        }
        Icon::Chart => {
            // a base line and three bars of different heights
            painter.line_segment([c + vec2(-6.0, 5.5), c + vec2(6.0, 5.5)], s);
            for (x, top) in [(-3.5, 1.0), (0.0, -5.0), (3.5, -2.0)] {
                painter.rect_filled(
                    egui::Rect::from_min_max(c + vec2(x - 1.2, top), c + vec2(x + 1.2, 5.5)),
                    0.0,
                    color,
                );
            }
        }
        Icon::Check => {
            painter.add(Shape::line(
                vec![
                    c + vec2(-5.5, 0.5),
                    c + vec2(-1.8, 4.2),
                    c + vec2(5.5, -4.5),
                ],
                Stroke::new(1.6, color),
            ));
        }
        Icon::Package => {
            let top = [
                c + vec2(-6.0, -2.5),
                c + vec2(0.0, -5.5),
                c + vec2(6.0, -2.5),
                c + vec2(0.0, 0.5),
            ];
            painter.add(Shape::closed_line(top.to_vec(), s));
            painter.add(Shape::line(
                vec![
                    top[0],
                    c + vec2(-6.0, 3.5),
                    c + vec2(0.0, 6.5),
                    c + vec2(6.0, 3.5),
                    top[2],
                ],
                s,
            ));
            painter.line_segment([top[3], c + vec2(0.0, 6.5)], s);
        }
        Icon::Mesh => {
            let front = Rect::from_min_size(c + vec2(-6.0, -3.0), vec2(8.5, 8.5));
            let back = front.translate(vec2(3.5, -3.0));
            sheet(front);
            sheet(back);
            for (a, b) in [
                (front.left_top(), back.left_top()),
                (front.right_top(), back.right_top()),
                (front.right_bottom(), back.right_bottom()),
            ] {
                painter.line_segment([a, b], s);
            }
        }
        Icon::ShapeKey => {
            let pts = vec![
                c + vec2(0.0, -6.0),
                c + vec2(6.0, 0.0),
                c + vec2(0.0, 6.0),
                c + vec2(-6.0, 0.0),
            ];
            painter.add(Shape::closed_line(pts, s));
            painter.circle_filled(c, 1.8, color);
        }
        Icon::Bone => {
            let (a, b) = (c + vec2(-3.5, 3.5), c + vec2(3.5, -3.5));
            painter.line_segment([a, b], Stroke::new(2.0, color));
            for end in [a, b] {
                let side = if end.x < c.x { -1.0 } else { 1.0 };
                painter.circle_stroke(end + vec2(side * 1.6, 0.0), 1.6, s);
                painter.circle_stroke(end + vec2(0.0, -side * 1.6), 1.6, s);
            }
        }
        Icon::Material => {
            painter.circle_stroke(c, 5.5, s);
            painter.circle_filled(c + vec2(-2.0, -2.0), 1.4, color);
            painter.add(Shape::line(
                (0..=6)
                    .map(|i| {
                        let a = std::f32::consts::PI * (0.1 + 0.4 * i as f32 / 6.0);
                        c + vec2(a.cos() * 3.2, a.sin() * 3.2)
                    })
                    .collect(),
                s,
            ));
        }
        Icon::Image => {
            sheet(Rect::from_center_size(c, vec2(12.0, 10.0)));
            painter.add(Shape::line(
                vec![
                    c + vec2(-6.0, 4.0),
                    c + vec2(-2.0, -0.5),
                    c + vec2(1.0, 2.5),
                    c + vec2(3.0, 0.5),
                    c + vec2(6.0, 3.5),
                ],
                s,
            ));
            painter.circle_filled(c + vec2(2.5, -2.5), 1.3, color);
        }
        Icon::Avatar => {
            painter.circle_stroke(c + vec2(0.0, -2.8), 2.8, s);
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI * i as f32 / 12.0;
                    c + vec2(-a.cos() * 5.5, 6.0 - a.sin() * 4.5)
                })
                .collect();
            painter.add(Shape::line(pts, s));
        }
        Icon::Globe => {
            painter.circle_stroke(c, 5.8, s);
            painter.add(egui::epaint::EllipseShape::stroke(c, vec2(2.6, 5.8), s));
            painter.line_segment([c - vec2(5.8, 0.0), c + vec2(5.8, 0.0)], s);
        }
        Icon::Link => {
            // two long rings on the diagonal, each reaching into the other
            for side in [-1.0, 1.0] {
                let mid = c + vec2(2.3, -2.3) * side;
                let (along, across) = (vec2(0.707, -0.707), vec2(0.707, 0.707));
                let pts: Vec<Pos2> = (0..20)
                    .map(|i| {
                        let a = std::f32::consts::TAU * i as f32 / 20.0;
                        let straight = if a.cos() < 0.0 { -1.6 } else { 1.6 };
                        mid + along * (straight + a.cos() * 2.2) + across * (a.sin() * 2.2)
                    })
                    .collect();
                painter.add(Shape::closed_line(pts, s));
            }
        }
        Icon::CollapseList | Icon::ExpandList => {
            sheet(Rect::from_center_size(c, vec2(13.0, 11.0)));
            painter.line_segment([c + vec2(-2.5, -5.5), c + vec2(-2.5, 5.5)], s);
            let way = if icon == Icon::ExpandList { 1.0 } else { -1.0 };
            let mid = c + vec2(2.0, 0.0);
            painter.add(Shape::convex_polygon(
                vec![
                    mid + vec2(1.8 * way, 0.0),
                    mid + vec2(-1.4 * way, -2.8),
                    mid + vec2(-1.4 * way, 2.8),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Refresh => {
            let r = 5.0;
            for half in [0.0, std::f32::consts::PI] {
                let pts: Vec<Pos2> = (0..=10)
                    .map(|i| {
                        let a = half + 0.35 + 2.4 * i as f32 / 10.0;
                        c + vec2(a.cos() * r, a.sin() * r)
                    })
                    .collect();
                let end = *pts.last().unwrap();
                painter.add(Shape::line(pts, s));
                // the arrow head points on round the circle
                let a = half + 0.35 + 2.4;
                let along = vec2(-a.sin(), a.cos());
                let out = vec2(a.cos(), a.sin());
                painter.add(Shape::convex_polygon(
                    vec![end + along * 2.6, end + out * 2.4, end - out * 2.4],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        Icon::Warning => {
            let pts = vec![c + vec2(0.0, -5.5), c + vec2(6.0, 5.0), c + vec2(-6.0, 5.0)];
            painter.add(Shape::closed_line(pts, s));
            painter.line_segment([c + vec2(0.0, -1.8), c + vec2(0.0, 1.6)], s);
            painter.circle_filled(c + vec2(0.0, 3.3), 0.8, color);
        }
        Icon::Play => {
            let pts = vec![
                c + vec2(-3.5, -4.5),
                c + vec2(4.5, 0.0),
                c + vec2(-3.5, 4.5),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pause => {
            for dx in [-2.5, 2.5] {
                painter.rect_filled(
                    egui::Rect::from_center_size(c + vec2(dx, 0.0), vec2(2.4, 9.0)),
                    0.0,
                    color,
                );
            }
        }
        Icon::Gear => {
            painter.circle_stroke(c, 3.6, s);
            painter.circle_filled(c, 1.3, color);
            for i in 0..8 {
                let a = std::f32::consts::FRAC_PI_4 * i as f32;
                let d = vec2(a.cos(), a.sin());
                painter.line_segment([c + d * 3.6, c + d * 6.0], Stroke::new(1.8, color));
            }
        }
        Icon::Take | Icon::Send => {
            // the tray: an open box at the bottom
            let tray = vec![
                c + vec2(-5.5, 1.0),
                c + vec2(-5.5, 5.0),
                c + vec2(5.5, 5.0),
                c + vec2(5.5, 1.0),
            ];
            painter.add(Shape::line(tray, s));
            // the arrow: into the tray (Take) or up out of it (Send)
            let (tail, tip) = if icon == Icon::Take {
                (c + vec2(0.0, -6.0), c + vec2(0.0, 2.5))
            } else {
                (c + vec2(0.0, 2.5), c + vec2(0.0, -6.0))
            };
            painter.line_segment([tail, tip], s);
            let back = if icon == Icon::Take { -3.0 } else { 3.0 };
            painter.add(Shape::convex_polygon(
                vec![tip, tip + vec2(-2.6, back), tip + vec2(2.6, back)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Blank => {}
    }
}

/// The text a tree row shows: the name, and for a submenu what is in it as `(n)`.
pub fn tree_row_text(text: &str, count: Option<usize>) -> String {
    match count {
        Some(n) => format!("{text} ({n})"),
        None => text.to_owned(),
    }
}

/// How a [`tree_row`] looks.
#[derive(Clone, Copy, Default)]
pub struct TreeRowState {
    /// The picked row: inverse video. No `▸` mark: in a tree that is the submenus' open / close arrow.
    pub current: bool,
    /// The row being dragged: muted.
    pub dragged: bool,
    /// One of several rows picked together (task 101): a light background.
    pub selected: bool,
}

/// One detail of a [`tree_row`] (tasks 099, 102): the icon of its type, then a name in grey, e.g. the mesh icon and
/// the mesh a toggle shows. `kind` names the type for screen readers ("mesh").
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    pub name: String,
    pub icon: Icon,
    pub kind: String,
}

/// Width a detail's icon takes, with the space after it.
const DETAIL_ICON: f32 = 17.0;
/// Space between two details.
const DETAIL_GAP: f32 = 10.0;
/// The details get at least this share of a tree's width: a longer name is cut short instead (see
/// [`tree_detail_column`]).
const DETAIL_SHARE: f32 = 0.45;

/// The x a tree's details start at: `left + offset` (the largest [`tree_row_text_end`] with its indent), but no
/// further right than leaves the details [`DETAIL_SHARE`] of the tree's `width`.
pub fn tree_detail_column(left: f32, width: f32, offset: f32) -> f32 {
    left + offset.min(width * (1.0 - DETAIL_SHARE))
}

/// How far from a [`tree_row`]'s left edge its text ends, plus the gap before details: where a column of details
/// can start for this row (task 102). The caller takes the largest over the rows (with their indents).
pub fn tree_row_text_end(ui: &Ui, text: &str) -> f32 {
    let w = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font(ui), Color32::PLACEHOLDER)
        .size()
        .x;
    ICON_WIDTH + super::ROW_PAD + w + super::ROW_GAP
}

/// A row of a tree: icon, the text with the count `(n)` after it, then on the right a muted note, or the `details`
/// (`icon name`, ..., in grey) starting at x `detail_col` (the same for every row, so they form a column, task 102,
/// [`tree_detail_column`]; a text that would run into it is cut with `…`). Details
/// that don't fit are left out with a `+n` after the last one shown, the last name cut with `…`; what was cut shows
/// in full on hover. Senses clicks and drags. Reported as a button labelled `text` (its value is `(n)`, its
/// description the note or the details with their types).
#[allow(clippy::too_many_arguments)]
pub fn tree_row(
    ui: &mut Ui,
    icon: Icon,
    text: &str,
    count: Option<usize>,
    note: &str,
    details: &[Detail],
    detail_col: f32,
    state: TreeRowState,
) -> Response {
    let p = theme::palette(ui);
    let width = ui.available_width();
    let shown = tree_row_text(text, count);
    let mut layout = list_row_layout(ui.ctx(), ui.style(), width - ICON_WIDTH, &shown, note);
    // with details: the column, and the text cut short where it would run into it
    let row_left = ui.cursor().left();
    let col = detail_col;
    let mut name_cut = false;
    if !details.is_empty() {
        let max = col - super::ROW_GAP - (row_left + ICON_WIDTH + layout.main_pos.x);
        if layout.main.rows.len() > 1 || layout.main.size().x > max {
            let mut job = egui::text::LayoutJob::simple(
                shown.clone(),
                font(ui),
                Color32::PLACEHOLDER,
                max.max(10.0),
            );
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            let g = ui.painter().layout_job(job);
            name_cut = g.elided;
            let height = (theme::metrics(ui.ctx()).row_height + 3.0).max(g.size().y + 6.0);
            layout.main_pos.y = (height - g.size().y) / 2.0;
            layout.height = height;
            layout.main = g;
        }
    }
    let height = layout.height.max(row_height(ui));
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, state.current, text));
    let count_text = count.map(|n| format!("({n})"));
    let detail_text = details
        .iter()
        .map(|d| format!("{} ({})", d.name, d.kind))
        .collect::<Vec<_>>()
        .join(", ");
    let description = [note, detail_text.as_str()]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    ui.ctx().accesskit_node_builder(response.id, |b| {
        if !description.is_empty() {
            b.set_description(description.clone());
        }
        if let Some(c) = &count_text {
            b.set_value(c.clone());
        }
        if state.selected {
            b.set_selected(true);
        }
    });
    let mut details_cut = false;
    if ui.is_rect_visible(rect) {
        if state.selected && !state.current {
            ui.painter().rect_filled(rect, 0.0, p.field);
        }
        paint_row(ui, &p, rect, &layout, icon, state, response.hovered());
        if !details.is_empty() {
            details_cut = paint_details(ui, &p, rect, &layout, details, col, state);
        }
        if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
    }
    if layout.note_cut || details_cut || name_cut {
        let all = details
            .iter()
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let more = if details.is_empty() { note } else { &all };
        response.on_hover_hint(format!("{shown} · {more}"))
    } else {
        response
    }
}

/// Draws a row's details from x `col` on, left to right, `icon name` each: as many as fit, `+n` for the rest, the
/// last one shown cut with `…` when it is too long. Returns whether some were left out or cut.
fn paint_details(
    ui: &Ui,
    p: &Palette,
    rect: Rect,
    layout: &super::ListRowLayout,
    details: &[Detail],
    col: f32,
    state: TreeRowState,
) -> bool {
    let (muted, bg) = if state.current {
        (p.on_accent.gamma_multiply(0.75), p.accent)
    } else if state.selected {
        (p.muted, p.field)
    } else {
        (p.muted, p.bg)
    };
    let small = egui::TextStyle::Small.resolve(ui.style());
    let galley = |t: String, max: f32| {
        let mut job = egui::text::LayoutJob::simple(t, small.clone(), Color32::PLACEHOLDER, max);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        ui.painter().layout_job(job)
    };
    let right = rect.right() - super::ROW_PAD_RIGHT;
    let room = right - col;
    let widths: Vec<f32> = details
        .iter()
        .map(|d| DETAIL_ICON + galley(d.name.clone(), f32::INFINITY).size().x)
        .collect();
    let total =
        |n: usize| widths[..n].iter().sum::<f32>() + DETAIL_GAP * n.saturating_sub(1) as f32;
    let plus_w = |n: usize| {
        if n == details.len() {
            0.0
        } else {
            DETAIL_GAP
                + galley(format!("+{}", details.len() - n), f32::INFINITY)
                    .size()
                    .x
        }
    };
    // how many fit, with room for "+n" when not all do; the last one shown may still be cut
    let mut shown = details.len();
    while shown > 1 && total(shown) + plus_w(shown) > room {
        shown -= 1;
    }
    if room <= DETAIL_ICON + 12.0 {
        return true;
    }
    let y = rect.top()
        + layout.main_pos.y
        + layout.main.rows.first().map_or(0.0, |r| r.rect().height()) / 2.0;
    let mut cut = shown < details.len();
    let mut x = col;
    for (i, d) in details[..shown].iter().enumerate() {
        paint_icon(ui.painter(), pos2(x + 6.0, y), d.icon, muted, bg);
        x += DETAIL_ICON;
        let max = if i + 1 == shown {
            (right - plus_w(shown) - x).max(8.0)
        } else {
            f32::INFINITY
        };
        let g = galley(d.name.clone(), max);
        cut |= g.elided;
        let w = g.size().x;
        ui.painter().galley(pos2(x, y - g.size().y / 2.0), g, muted);
        x += w + DETAIL_GAP;
    }
    if shown < details.len() {
        let g = galley(format!("+{}", details.len() - shown), f32::INFINITY);
        ui.painter().galley(pos2(x, y - g.size().y / 2.0), g, muted);
    }
    cut
}

fn paint_row(
    ui: &Ui,
    p: &Palette,
    rect: Rect,
    layout: &super::ListRowLayout,
    icon: Icon,
    state: TreeRowState,
    hovered: bool,
) {
    let (fg, muted) = if state.current {
        ui.painter().rect_filled(rect, 0.0, p.accent);
        (p.on_accent, p.on_accent.gamma_multiply(0.75))
    } else if state.dragged {
        (p.muted, p.disabled)
    } else {
        (if hovered { p.accent } else { p.text }, p.muted)
    };
    let left = rect.min + vec2(ICON_WIDTH, 0.0);
    let main_pos = left + layout.main_pos;
    let first_row = layout.main.rows.first().map_or(0.0, |r| r.rect().height());
    let icon_at = pos2(
        rect.left() + super::ROW_PAD + 1.0,
        main_pos.y + first_row / 2.0,
    );
    let bg = if state.current { p.accent } else { p.bg };
    paint_icon(ui.painter(), icon_at, icon, fg, bg);
    ui.painter().galley(main_pos, layout.main.clone(), fg);
    if let Some((g, pos)) = &layout.note {
        ui.painter().galley(left + *pos, g.clone(), muted);
    }
}

/// A row of a right-click menu: icon, text, the shortcut on the right; greyed with the reason on hover when
/// `disabled`. Reported as a menu item labelled `text`.
pub fn command_row(
    ui: &mut Ui,
    icon: Icon,
    text: &str,
    shortcut: &str,
    disabled: Option<&str>,
) -> Response {
    let p = theme::palette(ui);
    let enabled = disabled.is_none();
    let f = font(ui);
    let main = ui
        .painter()
        .layout_no_wrap(text.to_owned(), f.clone(), Color32::PLACEHOLDER);
    let keys = ui
        .painter()
        .layout_no_wrap(shortcut.to_owned(), f, Color32::PLACEHOLDER);
    let width =
        (ICON_WIDTH + 6.0 + main.size().x + 24.0 + keys.size().x + 8.0).max(ui.available_width());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, row_height(ui)), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::MenuItem, enabled, text));
    if !shortcut.is_empty() {
        ui.ctx().accesskit_node_builder(response.id, |b| {
            b.set_keyboard_shortcut(shortcut.to_owned());
        });
    }
    if ui.is_rect_visible(rect) {
        let hovered = enabled && (response.hovered() || response.has_focus());
        if hovered {
            ui.painter().rect_filled(rect, 0.0, p.field);
        }
        let (fg, muted) = if enabled {
            (if hovered { p.accent } else { p.text }, p.muted)
        } else {
            (p.disabled, p.disabled)
        };
        let y = rect.center().y;
        paint_icon(
            ui.painter(),
            pos2(rect.left() + 3.0 + ICON_WIDTH / 2.0, y),
            icon,
            fg,
            if hovered { p.field } else { p.bg },
        );
        ui.painter().galley(
            pos2(rect.left() + ICON_WIDTH + 6.0, y - main.size().y / 2.0),
            main,
            fg,
        );
        ui.painter().galley(
            pos2(rect.right() - 6.0 - keys.size().x, y - keys.size().y / 2.0),
            keys,
            muted,
        );
        if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
    }
    match disabled {
        Some(why) => response.on_hover_hint(why),
        None => response,
    }
}

/// An icon on its own that is clicked, as a link is (a mesh's toggle, task 096): muted, the accent colour while
/// hovered or focused, a frame while focused. Reported as a button labelled `label`.
pub fn icon_link(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let p = theme::palette(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(ICON_WIDTH, row_height(ui)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let hot = response.hovered() || response.has_focus();
        let fg = if !ui.is_enabled() {
            p.disabled
        } else if hot {
            p.accent
        } else {
            p.muted
        };
        paint_icon(ui.painter(), rect.center(), icon, fg, p.bg);
        if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
    }
    response
}

/// Where a dragged row would land, drawn over the tree: a line between rows, or an outline round the submenu it
/// goes into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropMark {
    /// A line at this y, from x to the right edge.
    Line { y: f32, left: f32, right: f32 },
    /// An outline round this row.
    Into(Rect),
}

/// Draws a [`DropMark`] in the accent colour, and the dragged row's text next to the pointer.
pub fn paint_drop(ui: &Ui, mark: Option<DropMark>, dragged: &str) {
    let p = theme::palette(ui);
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("tree-drop"),
    ));
    match mark {
        Some(DropMark::Line { y, left, right }) => {
            let s = Stroke::new(2.0, p.accent);
            painter.line_segment([pos2(left, y), pos2(right, y)], s);
            painter.circle_stroke(pos2(left, y), 2.5, Stroke::new(1.5, p.accent));
        }
        Some(DropMark::Into(r)) => {
            painter.rect_stroke(r, 0.0, Stroke::new(2.0, p.accent), StrokeKind::Inside);
        }
        None => {}
    }
    if let Some(at) = ui.ctx().pointer_latest_pos() {
        let g = painter.layout_no_wrap(dragged.to_owned(), font(ui), p.on_accent);
        let r = Rect::from_min_size(at + vec2(14.0, 6.0), g.size() + vec2(8.0, 4.0));
        painter.rect_filled(r, 0.0, p.accent);
        painter.galley(r.min + vec2(4.0, 2.0), g, p.on_accent);
    }
}
