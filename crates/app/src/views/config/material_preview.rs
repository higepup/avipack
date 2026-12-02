//! The material preview (task 049, doc/ui.md, material preview): the part of the model a material is on, as a
//! purple wireframe in a small 3D view, so a material without a telling name can still be recognised.
//!
//! The edges come from the derive step ([`avipack_core::model::wireframe`]); the rest of the model is drawn faintly
//! behind them. Drawn with egui's painter (no GPU callback): every edge is a thin quad of one mesh, its brightness
//! falling off with depth. The projection is orthographic ([`View`]); drag turns it, Shift+drag or a middle drag
//! moves it, scroll zooms, a double-click frames the material again; with the keyboard focus the arrow keys turn,
//! `+` / `-` zoom and Home frames again. The built mesh is kept while nothing changes, so a still view costs nothing.

use std::sync::Arc;

use avipack_core::model::wireframe::{MaterialWire, ModelWireframe, Projector, View};
use eframe::egui::{
    self, Color32, Key, Mesh, PointerButton, Pos2, Rect, Sense, Shape, Vec2, WidgetInfo, pos2, vec2,
};

use super::Ctx;
use crate::widgets::Section;

/// How much darker the farthest edges are than the nearest (share of the colour).
const DEPTH_FADE: f32 = 0.6;
/// The context's strength (share of the muted colour).
const CONTEXT_ALPHA: f32 = 0.22;
/// A key press turns the view like a drag of this many pixels.
const KEY_STEP: f32 = 12.0;
/// The smallest view, whatever the window leaves.
const MIN_WIDTH: f32 = 200.0;
const MIN_HEIGHT: f32 = 200.0;
/// The preview column's share of the page's width beside the materials, and its limits.
const COLUMN_SHARE: f32 = 0.4;
const COLUMN_MIN: f32 = 320.0;
const COLUMN_MAX: f32 = 1200.0;
/// The materials need this much width beside the preview column, else the preview goes under the table.
const MATERIALS_MIN: f32 = 760.0;

/// The preview's state: the material's view and the mesh built for it.
#[derive(Default)]
pub struct Preview {
    view: Option<(String, View)>,
    cache: Option<Cached>,
}

#[derive(PartialEq)]
struct CacheKey {
    material: String,
    view: View,
    rect: Rect,
    revision: u64,
    colors: [Color32; 2],
    width: f32,
}

struct Cached {
    key: CacheKey,
    mesh: Arc<Mesh>,
}

impl Preview {
    /// The preview of `material`, in a box of its own `outer` size (the box's title and border included); the
    /// view fills what the box leaves.
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, material: &str, outer: Vec2) {
        let bottom = ui.cursor().top() + outer.y;
        ui.allocate_ui_with_layout(
            vec2(outer.x, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(outer.x);
                Section::new(c.tr_args("config-preview", &[("material", material.to_owned())]))
                    .tip(c.tr("config-preview-hint"))
                    .show(ui, |ui| {
                        let height = (bottom - ui.cursor().top() - c.metrics.section_padding - 2.0)
                            .max(MIN_HEIGHT);
                        let size = vec2(ui.available_width().max(MIN_WIDTH), height);
                        self.body(ui, c, material, size)
                    });
            },
        );
    }

    fn body(&mut self, ui: &mut egui::Ui, c: &Ctx, material: &str, size: Vec2) {
        let Some(model) = c.wireframe.as_deref() else {
            self.placeholder(ui, c, size, c.tr("config-preview-missing"));
            return;
        };
        let Some(wire) = model.material(material).filter(|w| !w.edges.is_empty()) else {
            self.placeholder(ui, c, size, c.tr("config-preview-no-faces"));
            return;
        };
        let Some(bounds) = wire.bounds() else {
            self.placeholder(ui, c, size, c.tr("config-preview-no-faces"));
            return;
        };
        // A new material gets a fresh view, framed on it.
        if self.view.as_ref().is_none_or(|(m, _)| m != material) {
            self.view = Some((material.to_owned(), View::framed(bounds)));
        }
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let label = c.tr_args("config-preview-label", &[("material", material.to_owned())]);
        response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Canvas, true, &label));
        let view = &mut self.view.as_mut().expect("set above").1;
        interact(ui, &response, view, rect, bounds);
        // Screen readers hear how the view is turned (and the tests read it).
        let hint = c.tr("config-preview-hint");
        let degrees = |a: f32| (a.to_degrees().round() as i32).to_string();
        let value = c.tr_args(
            "config-preview-value",
            &[
                ("yaw", degrees(view.yaw)),
                ("pitch", degrees(view.pitch)),
                ("zoom", ((view.zoom * 100.0).round() as i32).to_string()),
            ],
        );
        ui.ctx().accesskit_node_builder(response.id, |b| {
            b.set_description(hint.clone());
            b.set_value(value.clone());
        });
        let p = &c.palette;
        ui.painter_at(rect)
            .rect_filled(rect, 0.0, p.field.gamma_multiply(0.35));
        let key = CacheKey {
            material: material.to_owned(),
            view: *view,
            rect,
            revision: c.revision,
            colors: [p.accent, p.muted],
            width: c.metrics.preview_line_width,
        };
        let fresh = self.cache.as_ref().is_some_and(|k| k.key == key);
        if !fresh {
            let mesh = build(model, wire, view, rect, [p.accent, p.muted], key.width);
            self.cache = Some(Cached {
                key,
                mesh: Arc::new(mesh),
            });
        }
        let mesh = self.cache.as_ref().expect("built above").mesh.clone();
        ui.painter_at(rect).add(Shape::Mesh(mesh));
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, p.accent),
                egui::StrokeKind::Inside,
            );
        }
    }

    fn placeholder(&mut self, ui: &mut egui::Ui, c: &Ctx, size: Vec2, text: String) {
        self.cache = None;
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter()
            .rect_filled(rect, 0.0, c.palette.field.gamma_multiply(0.35));
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink(c.metrics.section_padding))
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::TopDown,
                )),
        );
        inner.add(egui::Label::new(egui::RichText::new(text).color(c.palette.muted)).wrap());
    }
}

/// Turns, moves and zooms `view` from the pointer and the keyboard.
fn interact(
    ui: &egui::Ui,
    r: &egui::Response,
    view: &mut View,
    rect: Rect,
    bounds: avipack_core::model::wireframe::Bounds,
) {
    let size = [rect.width(), rect.height()];
    let shift = ui.input(|i| i.modifiers.shift);
    let delta = r.drag_delta();
    if r.dragged_by(PointerButton::Middle) || (r.dragged_by(PointerButton::Primary) && shift) {
        view.pan_by(delta.x, delta.y, size);
    } else if r.dragged_by(PointerButton::Primary) {
        view.orbit(delta.x, delta.y);
    }
    if r.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            view.zoom_by(scroll);
            // The page under the preview does not scroll with it.
            ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }
    if r.double_clicked() {
        *view = View::framed(bounds);
    }
    if r.gained_focus() {
        // egui takes the lock below only from the focus's second frame: draw it now, before the next key.
        ui.ctx().request_repaint();
    }
    if r.has_focus() {
        // The arrow keys turn the view instead of moving the focus.
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                r.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        ui.input(|i| {
            let k = |key| if i.key_pressed(key) { 1.0 } else { 0.0 };
            let dx = k(Key::ArrowRight) - k(Key::ArrowLeft);
            let dy = k(Key::ArrowDown) - k(Key::ArrowUp);
            if dx != 0.0 || dy != 0.0 {
                view.orbit(dx * KEY_STEP, dy * KEY_STEP);
            }
            let zoom = k(Key::Plus) + k(Key::Equals) - k(Key::Minus);
            if zoom != 0.0 {
                view.zoom_by(zoom * 100.0);
            }
            if i.key_pressed(Key::Home) {
                *view = View::framed(bounds);
            }
        });
    }
}

/// The mesh of the preview: the model's context faintly, then the material's edges in `colors[0]`, both darker
/// with depth. `colors[1]` is the context's colour.
pub(super) fn build(
    model: &ModelWireframe,
    wire: &MaterialWire,
    view: &View,
    rect: Rect,
    colors: [Color32; 2],
    width: f32,
) -> Mesh {
    let pr = view.projector([rect.width(), rect.height()]);
    let mut mesh = Mesh::default();
    let edges = model.context.edges.len() + wire.edges.len();
    mesh.reserve_vertices(edges * 4);
    mesh.reserve_triangles(edges * 2);
    add_edges(
        &mut mesh,
        &model.context,
        &pr,
        rect.min,
        colors[1].gamma_multiply(CONTEXT_ALPHA),
        width,
    );
    add_edges(&mut mesh, wire, &pr, rect.min, colors[0], width);
    mesh
}

/// Adds each edge as a quad of `width` points.
fn add_edges(
    mesh: &mut Mesh,
    wire: &MaterialWire,
    pr: &Projector,
    origin: Pos2,
    color: Color32,
    width: f32,
) {
    let points: Vec<(Pos2, f32)> = wire
        .positions
        .iter()
        .map(|p| {
            let q = pr.project(*p);
            (pos2(origin.x + q.x, origin.y + q.y), q.depth)
        })
        .collect();
    let half = width / 2.0;
    for [a, b] in &wire.edges {
        let (Some(&(pa, da)), Some(&(pb, db))) = (points.get(*a as usize), points.get(*b as usize))
        else {
            continue;
        };
        let d = pb - pa;
        let len = d.length();
        // A point-sized edge still shows as a dot.
        let n = if len > 1e-4 {
            vec2(-d.y, d.x) * (half / len)
        } else {
            vec2(half, 0.0)
        };
        let along = if len > 1e-4 {
            d * (half / len)
        } else {
            vec2(0.0, half)
        };
        // nearest (-1) full colour, farthest (1) faded
        let shade = 1.0 - DEPTH_FADE * ((da + db) / 2.0 + 1.0) / 2.0;
        let c = color.gamma_multiply(shade);
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(pa + n - along * 0.5, c);
        mesh.colored_vertex(pa - n - along * 0.5, c);
        mesh.colored_vertex(pb - n + along * 0.5, c);
        mesh.colored_vertex(pb + n + along * 0.5, c);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
}

/// The width of the preview column on the right of the page (task 049 follow-up), or none when the page is too
/// narrow for it beside the materials (the preview then goes under the materials table).
pub(super) fn column_width(available: f32) -> Option<f32> {
    if available < COLUMN_MIN + MATERIALS_MIN {
        return None;
    }
    Some(
        (available * COLUMN_SHARE)
            .clamp(COLUMN_MIN, COLUMN_MAX)
            .min(available - MATERIALS_MIN),
    )
}

/// The box size of the preview under the materials table: the theme's preview size plus the box around it.
pub(super) fn under_table_size(ui: &egui::Ui, c: &Ctx) -> Vec2 {
    let chrome = 2.0 * c.metrics.section_padding + 2.0;
    let title = ui.text_style_height(&egui::TextStyle::Body);
    c.metrics.preview_size + vec2(chrome, chrome + title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use avipack_core::model::wireframe::Wireframe;
    use std::collections::BTreeMap;

    fn square(name: &str) -> MaterialWire {
        MaterialWire {
            name: name.into(),
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
            ],
            edges: vec![[0, 1], [1, 2], [2, 3], [3, 0]],
        }
    }

    fn model() -> ModelWireframe {
        ModelWireframe::from_files(vec![(
            Wireframe {
                materials: vec![square("A"), square("B")],
            },
            BTreeMap::new(),
        )])
    }

    #[test]
    fn every_edge_is_a_quad_inside_the_view() {
        let m = model();
        let wire = m.material("A").unwrap();
        let view = View::framed(wire.bounds().unwrap());
        let rect = Rect::from_min_size(pos2(50.0, 20.0), vec2(200.0, 160.0));
        let mesh = build(&m, wire, &view, rect, [Color32::RED, Color32::GRAY], 1.0);
        // 8 context edges, 4 of the material
        assert_eq!(mesh.vertices.len(), 12 * 4);
        assert_eq!(mesh.indices.len(), 12 * 6);
        let bounds = rect.expand(1.0);
        assert!(mesh.vertices.iter().all(|v| bounds.contains(v.pos)));
        // the material's edges come last and are drawn in its colour (darker with depth), the context faint
        let last = mesh.vertices.last().unwrap().color;
        assert!(last.r() > 0 && last.g() == 0 && last.a() > 128, "{last:?}");
        let first = mesh.vertices[0].color;
        assert!(first.a() < 80, "{first:?}");
    }

    #[test]
    fn nearer_edges_are_brighter() {
        let wire = MaterialWire {
            name: "A".into(),
            positions: vec![
                [0.0, -1.0, 0.0],
                [0.0, -1.0, 1.0],
                [0.0, 1.0, 0.0],
                [0.0, 1.0, 1.0],
            ],
            edges: vec![[0, 1], [2, 3]],
        };
        let m = ModelWireframe::default();
        let mut view = View::framed(wire.bounds().unwrap());
        view.yaw = 0.0;
        view.pitch = 0.0;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        let mesh = build(&m, &wire, &view, rect, [Color32::WHITE, Color32::GRAY], 1.0);
        let near = mesh.vertices[0].color;
        let far = mesh.vertices[4].color;
        assert!(near.r() > far.r(), "{near:?} {far:?}");
    }

    #[test]
    fn the_column_takes_the_right_side_only_when_the_materials_keep_room() {
        assert_eq!(column_width(900.0), None);
        // 40 % of a wide page, the materials keeping at least their minimum
        assert_eq!(column_width(1700.0), Some(680.0));
        assert_eq!(column_width(COLUMN_MIN + MATERIALS_MIN), Some(COLUMN_MIN));
        assert_eq!(column_width(5000.0), Some(COLUMN_MAX));
    }

    #[test]
    fn a_still_view_keeps_its_mesh() {
        let ctx = egui::Context::default();
        crate::theme::Theme::default().apply(&ctx);
        let i18n = avipack_i18n::Localizer::new("en");
        let thumbs = crate::thumbnails::Thumbnails::default();
        let wire = Arc::new(model());
        let mut preview = Preview::default();
        let mut meshes = Vec::new();
        for _ in 0..3 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let c = Ctx {
                    i18n: &i18n,
                    palette: crate::theme::palette(ui),
                    metrics: crate::theme::metrics(ui.ctx()),
                    derived: None,
                    thumbs: &thumbs,
                    targets: Default::default(),
                    own_toggles: Default::default(),
                    revision: 0,
                    project_name: String::new(),
                    wireframe: Some(wire.clone()),
                };
                let size = under_table_size(ui, &c);
                preview.ui(ui, &c, "B", size);
            });
            out.textures_delta.clear();
            meshes.push(preview.cache.as_ref().map(|c| Arc::as_ptr(&c.mesh)));
        }
        assert!(meshes[0].is_some());
        assert_eq!(meshes[1], meshes[2]);
        assert_eq!(preview.view.as_ref().unwrap().0, "B");
    }
}
