//! A wireframe in a small 3D view, shared by the material preview (task 049, Avatar setup › Textures) and the
//! placement preview of additional models (task 050, Inputs); doc/ui/previews.md, doc/ui/inputs.md.
//!
//! The edges come from the derive step ([`avipack_core::model::wireframe`]) as layers, each in its colour and moved
//! by its offset. Drawn with egui's painter (no GPU callback): every edge is a thin quad of one mesh, its
//! brightness falling off with depth. The projection is orthographic ([`View`]); drag turns it, Shift+drag or a
//! middle drag moves it, scroll (or a pinch, Ctrl+scroll) zooms toward the pointer, a double-click frames the focused
//! part again; with the keyboard focus the arrow keys turn, `+` / `-` zoom and F or Home frame again. The view always
//! turns about the centre of the scene's focus (task 118), and a new focus moves the pivot there in a short glide.
//! The built mesh is kept while nothing changes, so a still view costs nothing.
//!
//! A scene can also have a [`SurfaceLayer`] (task 051): a material's faces filled, with its texture, drawn over the
//! edges. egui has no depth buffer, so the triangles are sorted back to front (the painter's algorithm) and shaded by
//! how much they face the viewer.
//!
//! Both previews have the same `[ Wireframe | Solid | Texture ]` switch ([`Look`], task 054) in a row of switches
//! over the view ([`switch_row`]), with a one-line note beside them ([`textures_note`]).

use std::sync::Arc;

use avipack_core::config::AvatarConfig;
use avipack_core::derived::DerivedData;
use avipack_core::model::wireframe::{Bounds, Glide, MaterialWire, Projector, Surface, View};
use eframe::egui::{
    self, Color32, Key, Mesh, PointerButton, Pos2, Rect, Sense, Shape, Vec2, WidgetInfo, pos2, vec2,
};

use avipack_i18n::{FluentArgs, Localizer};

use crate::theme::{Metrics, Palette};
use crate::thumbnails::{Thumb, Thumbnails};
use crate::widgets::{self, Section, SegItem};

/// How much darker the farthest edges are than the nearest (share of the colour).
const DEPTH_FADE: f32 = 0.6;
/// The strength of a faint context layer (share of the muted colour).
pub const CONTEXT_ALPHA: f32 = 0.22;
/// A key press turns the view like a drag of this many pixels.
const KEY_STEP: f32 = 12.0;
/// A point of scrolling zooms by this share (as a power of e).
const ZOOM_PER_POINT: f32 = 0.003;
/// A `+` / `-` press zooms by this (as a power of e).
const KEY_ZOOM: f32 = 0.3;
/// The smallest view, whatever the window leaves.
pub const MIN_WIDTH: f32 = 200.0;
pub const MIN_HEIGHT: f32 = 200.0;
/// The preview column's share of the page's width beside the page's other content, and its limits.
const COLUMN_SHARE: f32 = 0.4;
const COLUMN_MIN: f32 = 320.0;
const COLUMN_MAX: f32 = 1200.0;
/// The page's other content needs this much width beside the preview column, else the preview goes under it.
const CONTENT_MIN: f32 = 760.0;

/// One set of edges to draw: in `color`, moved by `offset` (world units).
#[derive(Clone, Copy)]
pub struct Layer<'a> {
    pub wire: &'a MaterialWire,
    pub color: Color32,
    pub offset: [f32; 3],
}

/// Faces filled: `texture` (none = plain) tinted by `tint`, moved by `offset`.
#[derive(Clone, Copy)]
pub struct SurfaceLayer<'a> {
    pub surface: &'a Surface,
    pub texture: Option<egui::TextureId>,
    pub tint: Color32,
    pub offset: [f32; 3],
}

/// The darkest a face turned away from the viewer gets (share of its colour).
const SURFACE_AMBIENT: f32 = 0.45;

/// What a view shows and says: `subject` names what is framed (a new subject gets a fresh view framed on
/// `frame`), `content` changes whenever the layers' data does (with the subject, it decides when the mesh is built
/// again; colours and offsets are compared too).
pub struct Scene<'a> {
    pub subject: &'a str,
    pub content: u64,
    /// What a fresh view of the subject shows. Also the focus when there is no `focus`.
    pub frame: Bounds,
    /// What the view turns about and frames again (task 118: the picked bones, the material, the mesh), when not
    /// the whole `frame`. A new focus of the same subject moves the pivot there in a glide; zoom and angles stay.
    pub focus: Option<Bounds>,
    pub layers: &'a [Layer<'a>],
    /// Faces drawn over the layers (task 051), all sorted together back to front (task 053: the whole avatar).
    pub surfaces: &'a [SurfaceLayer<'a>],
    /// The accessible name.
    pub label: &'a str,
    /// The accessible description (how to use it).
    pub hint: &'a str,
}

/// Something drawn over a view that can take the pointer (task 094: the move / rotate handles of a new slot).
pub trait Overlay {
    /// Called before the view turns, with the view's response; returns whether it holds the pointer now (a drag
    /// on a handle), so the drag doesn't turn the view.
    fn input(&mut self, ui: &egui::Ui, r: &egui::Response, view: &View, rect: Rect) -> bool;
    /// Draws it over the model.
    fn paint(&mut self, painter: &egui::Painter, view: &View, rect: Rect);
}

/// The view's state: the subject's camera and the mesh built for it.
#[derive(Default)]
pub struct WireView {
    view: Option<Camera>,
    cache: Option<Cached>,
}

/// The camera of one subject: the view shown, the focus it turns about and a glide under way.
struct Camera {
    subject: String,
    focus: Bounds,
    view: View,
    glide: Option<Glide>,
}

impl Camera {
    /// Where the camera is going: the glide's end, else the view.
    fn target(&self) -> View {
        self.glide.map_or(self.view, |g| g.to)
    }

    /// Glides from the view shown to `to`.
    fn glide_to(&mut self, to: View, now: f64) {
        self.glide = Some(Glide {
            from: self.view,
            to,
            start: now,
        });
    }

    /// The view for the user's own drag or scroll: a glide under way stops where it is, turning about the focus
    /// (nothing jumps).
    fn take(&mut self) -> &mut View {
        if self.glide.take().is_some() {
            self.view = self.view.with_pivot(self.focus.center());
        }
        &mut self.view
    }

    /// Frames the focus again (default angles, zoom 1) in a glide.
    fn frame_again(&mut self, now: f64) {
        self.glide_to(View::framed(self.focus), now);
    }
}

#[derive(PartialEq)]
struct CacheKey {
    subject: String,
    content: u64,
    view: View,
    rect: Rect,
    looks: Vec<(Color32, [f32; 3])>,
    surfaces: Vec<(Option<egui::TextureId>, Color32, [f32; 3])>,
    width: f32,
}

struct Cached {
    key: CacheKey,
    mesh: Arc<Mesh>,
    surfaces: Vec<Arc<Mesh>>,
}

impl WireView {
    /// The camera of the shown subject, if any.
    #[cfg(test)]
    pub fn view(&self) -> Option<(&str, &View)> {
        self.view.as_ref().map(|c| (c.subject.as_str(), &c.view))
    }

    /// The mesh drawn last (tests compare it across frames).
    #[cfg(test)]
    pub fn mesh(&self) -> Option<&Arc<Mesh>> {
        self.cache.as_ref().map(|c| &c.mesh)
    }

    /// Draws `scene` in a view of `size`; `describe` tells screen readers how the view is turned.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        m: &Metrics,
        size: Vec2,
        scene: &Scene<'_>,
        describe: impl FnOnce(&View) -> String,
    ) -> egui::Response {
        self.show_with(ui, p, m, size, scene, describe, None)
    }

    /// [`Self::show`] with an [`Overlay`] over the model, which gets the pointer first.
    #[allow(clippy::too_many_arguments)]
    pub fn show_with(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        m: &Metrics,
        size: Vec2,
        scene: &Scene<'_>,
        describe: impl FnOnce(&View) -> String,
        mut overlay: Option<&mut dyn Overlay>,
    ) -> egui::Response {
        let now = ui.input(|i| i.time);
        let focus = scene.focus.unwrap_or(scene.frame);
        match self.view.as_mut() {
            Some(cam) if cam.subject == scene.subject => {
                if cam.focus != focus {
                    // the same subject, another focus: the pivot glides there, the rest of the view stays
                    cam.focus = focus;
                    let to = View {
                        center: focus.center(),
                        ..cam.target()
                    };
                    cam.glide_to(to, now);
                }
            }
            _ => {
                self.view = Some(Camera {
                    subject: scene.subject.to_owned(),
                    focus,
                    view: View::framed(scene.frame).with_pivot(focus.center()),
                    glide: None,
                });
            }
        }
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let label = scene.label.to_owned();
        response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Canvas, true, &label));
        let cam = self.view.as_mut().expect("set above");
        if let Some(g) = cam.glide {
            cam.view = g.at(now);
            if g.done(now) {
                cam.glide = None;
            }
        }
        let held = overlay
            .as_deref_mut()
            .is_some_and(|o| o.input(ui, &response, &cam.view, rect));
        interact(ui, &response, cam, rect, held, now);
        if cam.glide.is_some() {
            ui.ctx().request_repaint();
        }
        let view = &cam.view;
        let value = describe(view);
        let hint = scene.hint.to_owned();
        ui.ctx().accesskit_node_builder(response.id, |b| {
            b.set_description(hint);
            b.set_value(value);
        });
        ui.painter_at(rect)
            .rect_filled(rect, 0.0, p.field.gamma_multiply(0.35));
        let key = CacheKey {
            subject: scene.subject.to_owned(),
            content: scene.content,
            view: *view,
            rect,
            looks: scene.layers.iter().map(|l| (l.color, l.offset)).collect(),
            surfaces: scene
                .surfaces
                .iter()
                .map(|s| (s.texture, s.tint, s.offset))
                .collect(),
            width: m.preview_line_width,
        };
        if self.cache.as_ref().is_none_or(|c| c.key != key) {
            let mesh = build(scene.layers, view, rect, key.width);
            let surfaces = build_surfaces(scene.surfaces, view, rect)
                .into_iter()
                .map(Arc::new)
                .collect();
            self.cache = Some(Cached {
                key,
                mesh: Arc::new(mesh),
                surfaces,
            });
        }
        let cached = self.cache.as_ref().expect("built above");
        let painter = ui.painter_at(rect);
        painter.add(Shape::Mesh(cached.mesh.clone()));
        for surface in &cached.surfaces {
            painter.add(Shape::Mesh(surface.clone()));
        }
        if let Some(o) = overlay {
            let view = self.view.as_ref().expect("set above").view;
            o.paint(&painter, &view, rect);
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, p.accent),
                egui::StrokeKind::Inside,
            );
        }
        response
    }

    /// A box of `size` with `text` instead of the view, and under it `button` (e.g. "Read files again") when the
    /// text asks for it. Returns whether the button was clicked.
    pub fn placeholder(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        m: &Metrics,
        size: Vec2,
        text: &str,
        button: Option<&mut dyn FnMut(&mut egui::Ui) -> bool>,
    ) -> bool {
        self.cache = None;
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter()
            .rect_filled(rect, 0.0, p.field.gamma_multiply(0.35));
        let inside = rect.shrink(m.section_padding);
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inside)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        // the text (and button) in the middle of the box
        let lines = if button.is_some() { 3.0 } else { 1.0 };
        inner.add_space(((inside.height() - lines * m.row_height) / 2.0).max(0.0));
        inner.add(egui::Label::new(egui::RichText::new(text).color(p.muted)).wrap());
        match button {
            Some(b) => {
                inner.add_space(m.item_spacing.y);
                b(&mut inner)
            }
            None => false,
        }
    }
}

/// A preview box (a [`Section`] titled `title`, ⓘ `tip`) of its own `outer` size, title and border included; `body`
/// gets the size the box leaves for the view.
pub fn boxed(
    ui: &mut egui::Ui,
    m: &Metrics,
    title: String,
    tip: String,
    outer: Vec2,
    body: impl FnOnce(&mut egui::Ui, Vec2),
) {
    let bottom = ui.cursor().top() + outer.y;
    ui.allocate_ui_with_layout(
        vec2(outer.x, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(outer.x);
            Section::new(title).tip(tip).show(ui, |ui| {
                let height = (bottom - ui.cursor().top() - m.section_padding - 2.0).max(MIN_HEIGHT);
                body(ui, vec2(ui.available_width().max(MIN_WIDTH), height));
            });
        },
    );
}

/// The width of a preview column on the right of a page, or none when the page is too narrow for it beside its
/// other content (the preview then goes under that content).
pub fn column_width(available: f32) -> Option<f32> {
    if available < COLUMN_MIN + CONTENT_MIN {
        return None;
    }
    Some(
        (available * COLUMN_SHARE)
            .clamp(COLUMN_MIN, COLUMN_MAX)
            .min(available - CONTENT_MIN),
    )
}

/// The box size of a preview inside the page: the theme's preview size plus the box around it.
pub fn inline_size(ui: &egui::Ui, m: &Metrics) -> Vec2 {
    let chrome = 2.0 * m.section_padding + 2.0;
    let title = ui.text_style_height(&egui::TextStyle::Body);
    m.preview_size + vec2(chrome, chrome + title)
}

/// Lays a page out with a preview column on its right when it is wide enough (the column as tall as the visible
/// page): `content(state, ui, false)` on the left, then `preview(state, ui, outer size)`. A narrow page gets
/// `content(state, ui, true)` alone, which then draws the preview itself, under its content. `wanted` false draws
/// the content alone, with `false`.
pub fn with_column<S>(
    ui: &mut egui::Ui,
    gap: f32,
    wanted: bool,
    state: &mut S,
    content: impl FnOnce(&mut S, &mut egui::Ui, bool),
    preview: impl FnOnce(&mut S, &mut egui::Ui, Vec2),
) {
    let column = wanted.then(|| column_width(ui.available_width())).flatten();
    let Some(column) = column else {
        content(state, ui, wanted);
        return;
    };
    let top = ui.cursor().top();
    let visible = ui.clip_rect().bottom() - top - gap;
    ui.horizontal_top(|ui| {
        let left = ui.available_width() - column - ui.spacing().item_spacing.x;
        ui.allocate_ui_with_layout(
            vec2(left, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(left);
                content(state, ui, false);
            },
        );
        preview(state, ui, vec2(column, visible.max(0.0)));
    });
}

/// How a preview draws the model (task 054; each preview keeps its own while the app runs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// The edges (tasks 049, 050).
    #[default]
    Wireframe,
    /// The faces filled in a plain colour, shaded by how much they face the viewer.
    Solid,
    /// The faces with their material's base colour texture (task 051), plain where there is none.
    Texture,
}

impl Look {
    /// Faces are filled (Solid or Texture).
    pub fn filled(self) -> bool {
        self != Look::Wireframe
    }
}

/// The `[ Wireframe | Solid | Texture ]` switch. Returns whether it changed.
pub fn look_switch(ui: &mut egui::Ui, i18n: &Localizer, look: &mut Look) -> bool {
    let items = [
        SegItem::new(Look::Wireframe, i18n.tr("preview-wireframe")),
        SegItem::new(Look::Solid, i18n.tr("preview-solid")),
        SegItem::new(Look::Texture, i18n.tr("preview-texture")),
    ];
    widgets::seg(ui, look, &items)
}

/// The row of switches over a view of `size`: `switches` draws them and returns the note beside them, shown on
/// one line cut short (the whole note on hover), so the view never jumps when a note comes or goes. Returns the
/// size left for the view under the row.
pub fn switch_row(
    ui: &mut egui::Ui,
    p: &Palette,
    size: Vec2,
    switches: impl FnOnce(&mut egui::Ui) -> Option<String>,
) -> Vec2 {
    let top = ui.cursor().top();
    let row = ui
        .horizontal(|ui| {
            if let Some(note) = switches(ui) {
                ui.add(egui::Label::new(egui::RichText::new(note).color(p.muted)).truncate());
            }
        })
        .response;
    let used = row.rect.bottom() - top + ui.spacing().item_spacing.y;
    vec2(size.x, (size.y - used).max(MIN_HEIGHT / 2.0))
}

/// The base colour texture a material uses now: its path and the size it is loaded at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseColor {
    pub path: String,
    /// At most this many pixels wide and high: [`TEXTURE_EDGE`], or less when the texture is written smaller
    /// (its max size, task 080), so the preview shows what the output looks like.
    pub edge: u32,
}

/// The base colour texture each material uses now, by material name.
pub type BaseColors = std::collections::BTreeMap<String, BaseColor>;

/// A texture of a filled preview is loaded at most this many pixels wide and high.
pub const TEXTURE_EDGE: u32 = 1024;

/// The base colour of each material: the texture assignment with the user's choices (as the Textures page shows
/// it) when there is a `config`, else the derive's automatic one. A material whose base colour is written smaller
/// than [`TEXTURE_EDGE`] (the max size of its base colour file, Unity's when both targets have one) is loaded at
/// that size.
pub fn base_colors(derived: &DerivedData, config: Option<&AvatarConfig>) -> BaseColors {
    use avipack_core::derived::TextureRole;
    use avipack_core::textures::repack::Slot;
    let assignments = match config {
        Some(c) => avipack_core::textures::assign::assign(derived, &c.textures).assignments,
        None => derived.assignments.clone(),
    };
    let plan = config.map(|c| (c, avipack_core::textures::repack::plan(derived, c)));
    assignments
        .into_iter()
        .filter_map(|mut a| {
            let path = a.maps.remove(&TextureRole::BaseColor)?;
            let max = plan.as_ref().and_then(|(c, p)| {
                let file = p
                    .materials
                    .iter()
                    .filter(|m| m.material == a.material)
                    .find_map(|m| m.slots.get(&Slot::BaseColor))?;
                Some(avipack_core::textures::size::max_size(
                    &c.textures.output,
                    file,
                ))
            });
            let edge = max.map_or(TEXTURE_EDGE, |m| m.min(TEXTURE_EDGE));
            Some((a.material, BaseColor { path, edge }))
        })
        .collect()
}

/// [`base_colors`] made again only when the derived data (its revision) or the config change.
#[derive(Default)]
pub struct BaseColorCache {
    made: Option<(u64, Option<AvatarConfig>, Arc<BaseColors>)>,
}

impl BaseColorCache {
    pub fn get(
        &mut self,
        revision: u64,
        derived: Option<&DerivedData>,
        config: Option<&AvatarConfig>,
    ) -> Arc<BaseColors> {
        if let Some((r, c, bases)) = &self.made
            && *r == revision
            && c.as_ref() == config
        {
            return bases.clone();
        }
        let bases = Arc::new(derived.map_or_else(BaseColors::new, |d| base_colors(d, config)));
        self.made = Some((revision, config.cloned(), bases.clone()));
        bases
    }
}

/// The base colour texture for filled faces when it is loaded (else it is asked for, and the faces stay plain).
pub fn texture(ui: &egui::Ui, thumbs: &Thumbnails, base: &BaseColor) -> Option<egui::TextureId> {
    match thumbs.get(ui.ctx(), base.path.as_ref(), base.edge) {
        Thumb::Ready(t) => Some(t.id()),
        _ => None,
    }
}

/// The note beside the switches while several textures are shown: still loading, else how many could not be read.
pub fn textures_note<'a>(
    ui: &egui::Ui,
    i18n: &Localizer,
    thumbs: &Thumbnails,
    bases: impl IntoIterator<Item = &'a BaseColor>,
) -> Option<String> {
    let mut loading = false;
    let mut failed = 0usize;
    for base in bases {
        match thumbs.get(ui.ctx(), base.path.as_ref(), base.edge) {
            Thumb::Ready(_) => {}
            Thumb::Loading => loading = true,
            Thumb::Failed(_) => failed += 1,
        }
    }
    if loading {
        Some(i18n.tr("preview-textures-loading"))
    } else if failed > 0 {
        let mut args = FluentArgs::new();
        args.set("count", failed);
        Some(i18n.tr_args("preview-textures-failed", &args))
    } else {
        None
    }
}

/// Turns, moves and zooms the camera from the pointer and the keyboard (task 118: always about the focus, zoom
/// toward the pointer); `held`: an overlay has the drag.
fn interact(ui: &egui::Ui, r: &egui::Response, cam: &mut Camera, rect: Rect, held: bool, now: f64) {
    let size = [rect.width(), rect.height()];
    let shift = ui.input(|i| i.modifiers.shift);
    let delta = r.drag_delta();
    if held {
        // an overlay's handle has the drag: the view stays
    } else if r.dragged_by(PointerButton::Middle) || (r.dragged_by(PointerButton::Primary) && shift)
    {
        if delta != Vec2::ZERO {
            cam.take().pan_by(delta.x, delta.y, size);
        }
    } else if r.dragged_by(PointerButton::Primary) && delta != Vec2::ZERO {
        cam.take().orbit(delta.x, delta.y);
    }
    if r.hovered() {
        // a wheel (eased by egui over a few frames), a pinch or Ctrl+scroll
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = (scroll * ZOOM_PER_POINT).exp() * pinch;
        if factor != 1.0 {
            let at = r.hover_pos().unwrap_or(rect.center()) - rect.min;
            cam.take().zoom_at(factor, [at.x, at.y], size);
            // The page under the preview does not scroll with it.
            ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }
    if r.double_clicked() {
        cam.frame_again(now);
    }
    // F also frames without the preview having the keyboard: while the pointer is over it, or whenever no text field
    // takes the keys, so picking a row in a list and pressing F frames what was picked (with the focus, F is read
    // below with the other keys).
    if !r.has_focus()
        && ui.input(|i| i.modifiers.is_none() && i.key_pressed(Key::F))
        && (r.hovered() || !ui.ctx().egui_wants_keyboard_input())
    {
        cam.frame_again(now);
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
        let (dx, dy, zoom, frame) = ui.input(|i| {
            let k = |key| if i.key_pressed(key) { 1.0 } else { 0.0 };
            (
                k(Key::ArrowRight) - k(Key::ArrowLeft),
                k(Key::ArrowDown) - k(Key::ArrowUp),
                k(Key::Plus) + k(Key::Equals) - k(Key::Minus),
                i.key_pressed(Key::Home) || i.key_pressed(Key::F),
            )
        });
        if dx != 0.0 || dy != 0.0 {
            cam.take().orbit(dx * KEY_STEP, dy * KEY_STEP);
        }
        if zoom != 0.0 {
            // toward the middle of the view, in a glide
            let mut to = cam.target();
            to.zoom_at(
                (zoom * KEY_ZOOM).exp(),
                [size[0] / 2.0, size[1] / 2.0],
                size,
            );
            cam.glide_to(to, now);
        }
        if frame {
            cam.frame_again(now);
        }
    }
}

/// The mesh of the view: each layer's edges in its colour, darker with depth, later layers on top.
pub fn build(layers: &[Layer<'_>], view: &View, rect: Rect, width: f32) -> Mesh {
    let pr = view.projector([rect.width(), rect.height()]);
    let mut mesh = Mesh::default();
    let edges: usize = layers.iter().map(|l| l.wire.edges.len()).sum();
    mesh.reserve_vertices(edges * 4);
    mesh.reserve_triangles(edges * 2);
    for l in layers {
        add_edges(&mut mesh, l, &pr, rect.min, width);
    }
    mesh
}

/// The mesh of one surface (see [`build_surfaces`]).
#[cfg(test)]
pub fn build_surface(layer: &SurfaceLayer<'_>, view: &View, rect: Rect) -> Mesh {
    build_surfaces(std::slice::from_ref(layer), view, rect)
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// The meshes of the surfaces: every triangle of every layer sorted together back to front (so faces of different
/// materials overlap rightly), each shaded flat by how much it faces the viewer, with the UVs flipped to egui's
/// convention (v down). A mesh has one texture: a new one starts wherever the next triangle's texture differs.
pub fn build_surfaces(layers: &[SurfaceLayer<'_>], view: &View, rect: Rect) -> Vec<Mesh> {
    let size = [rect.width(), rect.height()];
    let pr = view.projector(size);
    // depth in pixels, so the normal is worked out in one unit
    let depth_px = view.radius * view.scale(size);
    let points: Vec<Vec<[f32; 3]>> = layers
        .iter()
        .map(|layer| {
            let o = layer.offset;
            layer
                .surface
                .positions
                .iter()
                .map(|p| {
                    let q = pr.project([p[0] + o[0], p[1] + o[1], p[2] + o[2]]);
                    [rect.min.x + q.x, rect.min.y + q.y, q.depth * depth_px]
                })
                .collect()
        })
        .collect();
    let mut order: Vec<(f32, usize, usize)> = Vec::new();
    for (l, layer) in layers.iter().enumerate() {
        let pts = &points[l];
        order.extend(
            layer
                .surface
                .triangles
                .iter()
                .enumerate()
                .filter(|(_, t)| t.iter().all(|&i| (i as usize) < pts.len()))
                .map(|(n, t)| (t.iter().map(|&i| pts[i as usize][2]).sum::<f32>(), l, n)),
        );
    }
    // farthest first (larger depth is farther)
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut meshes: Vec<Mesh> = Vec::new();
    for (_, l, n) in order {
        let layer = &layers[l];
        let texture = layer.texture.unwrap_or_default();
        if meshes.last().is_none_or(|m| m.texture_id != texture) {
            meshes.push(Mesh::with_texture(texture));
        }
        let mesh = meshes.last_mut().expect("pushed above");
        let sf = layer.surface;
        let t = sf.triangles[n];
        let [a, b, c] = t.map(|i| points[l][i as usize]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (normal[0].powi(2) + normal[1].powi(2) + normal[2].powi(2)).sqrt();
        let facing = if len > 1e-9 {
            normal[2].abs() / len
        } else {
            0.0
        };
        let shade = SURFACE_AMBIENT + (1.0 - SURFACE_AMBIENT) * facing;
        // opaque: only the colour darkens (gamma_multiply would make the face see-through)
        let k = |c: u8| (c as f32 * shade).round() as u8;
        let tint = layer.tint;
        let color = Color32::from_rgb(k(tint.r()), k(tint.g()), k(tint.b()));
        let i = mesh.vertices.len() as u32;
        for (k, corner) in t.iter().enumerate() {
            let p = [a, b, c][k];
            // without a texture: the default texture's white pixel (anywhere else is the font atlas)
            let uv = match layer.texture {
                Some(_) => {
                    let uv = sf.uvs.get(*corner as usize).copied().unwrap_or_default();
                    pos2(uv[0], 1.0 - uv[1])
                }
                None => egui::epaint::WHITE_UV,
            };
            mesh.vertices.push(egui::epaint::Vertex {
                pos: pos2(p[0], p[1]),
                uv,
                color,
            });
        }
        mesh.add_triangle(i, i + 1, i + 2);
    }
    meshes
}

/// Adds each edge of `layer` as a quad of `width` points.
fn add_edges(mesh: &mut Mesh, layer: &Layer<'_>, pr: &Projector, origin: Pos2, width: f32) {
    let o = layer.offset;
    let points: Vec<(Pos2, f32)> = layer
        .wire
        .positions
        .iter()
        .map(|p| {
            let q = pr.project([p[0] + o[0], p[1] + o[1], p[2] + o[2]]);
            (pos2(origin.x + q.x, origin.y + q.y), q.depth)
        })
        .collect();
    let half = width / 2.0;
    for [a, b] in &layer.wire.edges {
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
        let c = layer.color.gamma_multiply(shade);
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(pa + n - along * 0.5, c);
        mesh.colored_vertex(pa - n - along * 0.5, c);
        mesh.colored_vertex(pb - n + along * 0.5, c);
        mesh.colored_vertex(pb + n + along * 0.5, c);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
}

/// How the view is turned, for screen readers (and the tests): `config-preview-value` through `tr`.
pub fn describe(tr: impl Fn(&str, &[(&str, String)]) -> String, view: &View) -> String {
    let degrees = |a: f32| (a.to_degrees().round() as i32).to_string();
    tr(
        "config-preview-value",
        &[
            ("yaw", degrees(view.yaw)),
            ("pitch", degrees(view.pitch)),
            ("zoom", ((view.zoom * 100.0).round() as i32).to_string()),
        ],
    )
}

/// `b` moved by `offset`.
pub fn moved(b: Bounds, offset: [f32; 3]) -> Bounds {
    Bounds {
        min: [0, 1, 2].map(|i| b.min[i] + offset[i]),
        max: [0, 1, 2].map(|i| b.max[i] + offset[i]),
    }
}

/// The union of two boxes.
pub fn union(a: Bounds, b: Bounds) -> Bounds {
    Bounds {
        min: [0, 1, 2].map(|i| a.min[i].min(b.min[i])),
        max: [0, 1, 2].map(|i| a.max[i].max(b.max[i])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> MaterialWire {
        MaterialWire {
            name: "A".into(),
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
            ],
            edges: vec![[0, 1], [1, 2], [2, 3], [3, 0]],
            ..Default::default()
        }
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
            ..Default::default()
        };
        let mut view = View::framed(wire.bounds().unwrap());
        view.yaw = 0.0;
        view.pitch = 0.0;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        let layers = [Layer {
            wire: &wire,
            color: Color32::WHITE,
            offset: [0.0; 3],
        }];
        let mesh = build(&layers, &view, rect, 1.0);
        let near = mesh.vertices[0].color;
        let far = mesh.vertices[4].color;
        assert!(near.r() > far.r(), "{near:?} {far:?}");
    }

    #[test]
    fn a_layer_is_drawn_where_its_offset_puts_it() {
        let wire = square();
        let mut view = View::framed(Bounds {
            min: [-2.0; 3],
            max: [2.0; 3],
        });
        view.yaw = 0.0;
        view.pitch = 0.0;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
        let at = |offset| {
            let layers = [Layer {
                wire: &wire,
                color: Color32::WHITE,
                offset,
            }];
            let mesh = build(&layers, &view, rect, 1.0);
            let x: f32 =
                mesh.vertices.iter().map(|v| v.pos.x).sum::<f32>() / mesh.vertices.len() as f32;
            let y: f32 =
                mesh.vertices.iter().map(|v| v.pos.y).sum::<f32>() / mesh.vertices.len() as f32;
            (x, y)
        };
        let (x0, y0) = at([0.0; 3]);
        // up (Z) is up on the screen; X goes right from the front
        let (x1, y1) = at([0.0, 0.0, 1.0]);
        assert!(
            (x1 - x0).abs() < 0.01 && y1 < y0 - 10.0,
            "{x0} {y0} {x1} {y1}"
        );
        let (x2, _) = at([1.0, 0.0, 0.0]);
        assert!(x2 > x0 + 10.0, "{x0} {x2}");
    }

    #[test]
    fn surfaces_are_drawn_back_to_front_and_shaded() {
        // two squares facing the viewer, one behind the other, and one seen edge-on
        let sf = Surface {
            positions: vec![
                // near (y -1)
                [0.0, -1.0, 0.0],
                [1.0, -1.0, 0.0],
                [1.0, -1.0, 1.0],
                // far (y 1)
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
                [1.0, 1.0, 1.0],
                // edge-on (in the x = 0 plane)
                [0.0, -1.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 1.0, 1.0],
            ],
            uvs: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]].repeat(3),
            triangles: vec![[0, 1, 2], [3, 4, 5], [6, 7, 8]],
        };
        let mut view = View::framed(Bounds {
            min: [-1.0; 3],
            max: [1.0; 3],
        });
        view.yaw = 0.0;
        view.pitch = 0.0;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
        let layer = SurfaceLayer {
            surface: &sf,
            texture: None,
            tint: Color32::WHITE,
            offset: [0.0; 3],
        };
        let mesh = build_surface(&layer, &view, rect);
        assert_eq!(mesh.vertices.len(), 9);
        assert_eq!(mesh.indices.len(), 9);
        // the far square first, the near one last
        let tri_y = |k: usize| mesh.vertices[k * 3].pos;
        let far = sf.positions[3];
        assert_eq!(tri_y(0), {
            let q = view.project(far, [200.0, 200.0]);
            pos2(q.x, q.y)
        });
        // facing the viewer: full colour; edge-on: the ambient share
        let facing = mesh.vertices[8].color;
        let edge_on = mesh.vertices[mesh.vertices.len() / 2].color;
        assert_eq!(facing.r(), 255, "{facing:?}");
        assert!(edge_on.r() < 200, "{edge_on:?}");
        // without a texture every corner samples the white pixel (not the font atlas)
        assert!(mesh.vertices.iter().all(|v| v.uv == egui::epaint::WHITE_UV));
        // with one: the UVs, flipped to v down
        let textured = SurfaceLayer {
            texture: Some(egui::TextureId::User(1)),
            ..layer
        };
        let mesh = build_surface(&textured, &view, rect);
        assert_eq!(mesh.texture_id, egui::TextureId::User(1));
        assert_eq!(mesh.vertices[8].uv, pos2(1.0, 0.0));
    }

    #[test]
    fn surfaces_of_several_textures_are_sorted_together() {
        // three squares one behind the other: textures 1, 2, 1 from far to near, so three meshes in that order
        let square = |y: f32| Surface {
            positions: vec![[0.0, y, 0.0], [1.0, y, 0.0], [1.0, y, 1.0]],
            uvs: vec![[0.0, 0.0]; 3],
            triangles: vec![[0, 1, 2]],
        };
        let mut one = square(1.0);
        let near = square(-1.0);
        one.positions.extend(near.positions);
        one.uvs.extend(near.uvs);
        one.triangles.push([3, 4, 5]);
        let two = square(0.0);
        let mut view = View::framed(Bounds {
            min: [-1.0; 3],
            max: [1.0; 3],
        });
        view.yaw = 0.0;
        view.pitch = 0.0;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
        let layer = |surface, id| SurfaceLayer {
            surface,
            texture: Some(egui::TextureId::User(id)),
            tint: Color32::WHITE,
            offset: [0.0; 3],
        };
        let meshes = build_surfaces(&[layer(&one, 1), layer(&two, 2)], &view, rect);
        let ids: Vec<_> = meshes.iter().map(|m| m.texture_id).collect();
        assert_eq!(
            ids,
            [1, 2, 1].map(egui::TextureId::User),
            "far to near, a mesh per change"
        );
        assert!(meshes.iter().all(|m| m.indices.len() == 3));
        // one texture: one mesh
        assert_eq!(build_surfaces(&[layer(&one, 1)], &view, rect).len(), 1);
    }

    #[test]
    fn the_column_takes_the_right_side_only_when_the_content_keeps_room() {
        assert_eq!(column_width(900.0), None);
        // 40 % of a wide page, the content keeping at least its minimum
        assert_eq!(column_width(1700.0), Some(680.0));
        assert_eq!(column_width(COLUMN_MIN + CONTENT_MIN), Some(COLUMN_MIN));
        assert_eq!(column_width(5000.0), Some(COLUMN_MAX));
    }

    #[test]
    fn union_covers_both() {
        let a = Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        };
        let b = Bounds {
            min: [-1.0, 0.5, 0.5],
            max: [0.5, 2.0, 0.6],
        };
        let u = union(a, b);
        assert_eq!(u.min, [-1.0, 0.0, 0.0]);
        assert_eq!(u.max, [1.0, 2.0, 1.0]);
    }
}
