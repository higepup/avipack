//! A wireframe in a small 3D view, shared by the material preview (task 049, Avatar setup › Textures) and the
//! placement preview of additional models (task 050, Inputs); doc/ui/previews.md, doc/ui/inputs.md.
//!
//! The edges come from the derive step ([`avipack_core::model::wireframe`]) as layers, each in its colour and moved
//! by its offset. Drawn with egui's painter (no GPU callback): every edge is a thin quad of one mesh, its
//! brightness falling off with depth. The projection is [`View`]'s, in perspective or orthographic as the one
//! `[ Perspective | Orthographic ]` switch of every preview says ([`lens_switch`], task 152); drag turns it, Shift+drag or a
//! middle drag moves it, scroll (or a pinch, Ctrl+scroll) zooms toward the pointer, a double-click frames the focused
//! part again; with the keyboard focus the arrow keys turn, `+` / `-` zoom and F or Home frame again. The view always
//! turns about the centre of the scene's focus (task 118), and a new focus moves the pivot there in a short glide.
//! The built mesh is kept while nothing changes, so a still view costs nothing.
//!
//! A scene can also have a [`SurfaceLayer`] (task 051): a material's faces filled, with its texture, drawn over the
//! edges. egui has no depth buffer, so the triangles are sorted back to front (the painter's algorithm) and shaded by
//! how much they face the viewer: each corner by the model's own normal there (task 165), with egui spreading the
//! corners' colours over the triangle, so smooth faces look smooth and flat ones flat.
//!
//! Both previews have the same `[ Wireframe | Solid | Texture ]` switch ([`Look`], task 054) in a row of switches
//! over the view ([`switch_row`]), with a one-line note over the view's corner ([`Under::note`]).

use crate::widgets::HintExt as _;
use std::sync::Arc;

use avipack_core::config::AvatarConfig;
use avipack_core::derived::DerivedData;
use avipack_core::model::wireframe::{Bounds, Glide, Lens, MaterialWire, Projector, Surface, View};
use avipack_core::textures::repack::Plan;
use eframe::egui::{
    self, Color32, Key, Mesh, PointerButton, Pos2, Rect, Sense, Shape, Vec2, WidgetInfo, pos2, vec2,
};

use avipack_i18n::{FluentArgs, Localizer};

use crate::theme::{Metrics, Palette};
use crate::thumbnails::{Image, Thumb, Thumbnails};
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
pub const MIN_WIDTH: f32 = 100.0;
pub const MIN_HEIGHT: f32 = 80.0;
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

/// How far a texture may be from its right place in perspective, in pixels, and how often a triangle is halved for it
/// at most ([`add_textured`]).
const MAX_SLIP: f32 = 0.75;
const MAX_CUTS: u8 = 14;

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
        let lens = self.view.lens;
        self.glide_to(framed(self.focus, lens), now);
    }

    /// Changes the lens at once: the angles, the pivot and the scale there stay.
    fn set_lens(&mut self, lens: Lens) {
        self.view.lens = lens;
        if let Some(g) = &mut self.glide {
            g.from.lens = lens;
            g.to.lens = lens;
        }
    }
}

/// [`View::framed`] through `lens`.
fn framed(bounds: Bounds, lens: Lens) -> View {
    View {
        lens,
        ..View::framed(bounds)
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
        let lens = lens(ui.ctx());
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
                    view: framed(scene.frame, lens).with_pivot(focus.center()),
                    glide: None,
                });
            }
        }
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        crate::widgets::own_middle_button(ui, rect);
        let label = scene.label.to_owned();
        response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Canvas, true, &label));
        let cam = self.view.as_mut().expect("set above");
        cam.set_lens(lens);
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
            b.set_description(crate::widgets::plain_hint(&hint));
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

/// Where the lens of every preview is kept in the egui context.
fn lens_id() -> egui::Id {
    egui::Id::unique("preview-lens")
}

/// The lens every preview uses.
fn lens(ctx: &egui::Context) -> Lens {
    ctx.data(|d| d.get_temp(lens_id())).unwrap_or_default()
}

/// Draws a frame (`show`) with the previews' lens from the settings, and returns the lens picked in it.
pub fn with_lens(ctx: &egui::Context, saved: Lens, show: impl FnOnce()) -> Lens {
    ctx.data_mut(|d| d.insert_temp(lens_id(), saved));
    show();
    lens(ctx)
}

/// The `[ Perspective | Orthographic ]` switch (task 152): one choice for every preview, kept in the settings.
pub fn lens_switch(ui: &mut egui::Ui, i18n: &Localizer) {
    let items = [
        SegItem::new(Lens::Perspective, i18n.tr("preview-perspective")),
        SegItem::new(Lens::Orthographic, i18n.tr("preview-orthographic")),
    ];
    let mut picked = lens(ui.ctx());
    if widgets::seg(ui, &mut picked, &items) {
        ui.ctx().data_mut(|d| d.insert_temp(lens_id(), picked));
    }
}

/// The space the row of switches left for the view, and the note to draw over it ([`Under::note`]).
#[must_use]
pub struct Under {
    pub size: Vec2,
    rect: Rect,
    note: Option<String>,
}

/// The row of switches over a view of `size` (on more lines in a narrow preview): `switches` draws them and returns
/// the view's note, which goes over the view's corner, so the view never moves when a note comes or goes.
pub fn switch_row(
    ui: &mut egui::Ui,
    size: Vec2,
    switches: impl FnOnce(&mut egui::Ui) -> Option<String>,
) -> Under {
    let whole = Rect::from_min_size(ui.cursor().min, size);
    let row = ui.horizontal_wrapped(switches);
    let top = row.response.rect.bottom() + ui.spacing().item_spacing.y;
    let size = vec2(size.x, (whole.bottom() - top).max(MIN_HEIGHT / 2.0));
    Under {
        size,
        rect: Rect::from_min_size(pos2(whole.left(), top), size),
        note: row.inner,
    }
}

impl Under {
    /// Draws the note in the bottom left corner of the space, once the view is drawn: one line, cut short to the
    /// view's width (the whole note on hover).
    pub fn note(self, ui: &mut egui::Ui, p: &Palette) {
        let Some(note) = self.note else {
            return;
        };
        let pad = ui.spacing().item_spacing.y / 2.0;
        let text = egui::WidgetText::from(egui::RichText::new(&note).color(p.muted));
        let galley = text.into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            self.rect.width() - 4.0 * pad,
            egui::TextStyle::Body,
        );
        let cut = galley.elided;
        let size = galley.size() + Vec2::splat(2.0 * pad);
        let at = Rect::from_min_size(self.rect.left_bottom() + vec2(pad, -pad - size.y), size);
        ui.painter()
            .rect_filled(at, 0.0, p.field.gamma_multiply(0.85));
        // no part of the page's layout; the pointer still turns the view through it
        let mut over = ui.new_child(egui::UiBuilder::new().max_rect(at.shrink(pad)));
        let r = over.add(egui::Label::new(galley).selectable(false));
        if cut {
            r.on_hover_hint(note);
        }
    }
}

/// The least room for a text beside the controls of a [`switch_row`]; with less it gets a line of its own.
const TEXT_MIN: f32 = 60.0;

/// A muted text after the controls of a [`switch_row`], on what is left of the line, cut short there (all of it on
/// hover).
pub fn row_text(ui: &mut egui::Ui, p: &Palette, text: String) {
    if ui.available_size_before_wrap().x < TEXT_MIN {
        ui.end_row();
    }
    let galley = egui::WidgetText::from(egui::RichText::new(&text).color(p.muted)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        ui.available_size_before_wrap().x - 1.0,
        egui::TextStyle::Body,
    );
    let cut = galley.elided;
    let r = ui.add(egui::Label::new(galley));
    if cut {
        r.on_hover_hint(text);
    }
}

/// The base colour texture a material uses now and the size it is loaded at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseColor {
    /// The file the output has for it (task 156), Unity's when both targets have one: with its opacity map in alpha.
    /// The source as it is without a config, and for PBS Specular's own albedo, which is black where the material is
    /// metal (its colour is in the specular map, which the preview doesn't draw).
    pub image: Image,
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
/// that size. `plan`: the texture plan for `config` where the caller has it, else it is made here.
pub fn base_colors(
    derived: &DerivedData,
    config: Option<&AvatarConfig>,
    plan: Option<&Plan>,
) -> BaseColors {
    use avipack_core::derived::TextureRole;
    use avipack_core::textures::repack::{self, Layout, Slot};
    let assignments = match config {
        Some(c) => avipack_core::textures::assign::assign(derived, &c.textures).assignments,
        None => derived.assignments.clone(),
    };
    let made = match (config, plan) {
        (Some(c), None) => Some(repack::plan(derived, c)),
        _ => None,
    };
    let plan = plan.or(made.as_ref());
    assignments
        .into_iter()
        .filter_map(|mut a| {
            let path = a.maps.remove(&TextureRole::BaseColor)?;
            let job = plan.and_then(|p| {
                let file = p
                    .materials
                    .iter()
                    .filter(|m| m.material == a.material)
                    .find_map(|m| m.slots.get(&Slot::BaseColor))?;
                p.files.iter().find(|f| &f.file_name == file)
            });
            let edge = job.map_or(TEXTURE_EDGE, |j| j.max_size.min(TEXTURE_EDGE));
            let image = match job {
                Some(j) if j.layout == Layout::BaseColor => Image::Output(Arc::new(j.clone())),
                _ => Image::File(path.into()),
            };
            Some((a.material, BaseColor { image, edge }))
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
        plan: Option<&Plan>,
    ) -> Arc<BaseColors> {
        if let Some((r, c, bases)) = &self.made
            && *r == revision
            && c.as_ref() == config
        {
            return bases.clone();
        }
        let bases =
            Arc::new(derived.map_or_else(BaseColors::new, |d| base_colors(d, config, plan)));
        self.made = Some((revision, config.cloned(), bases.clone()));
        bases
    }
}

/// The base colour texture for filled faces when it is loaded (else it is asked for, and the faces stay plain).
pub fn texture(ui: &egui::Ui, thumbs: &Thumbnails, base: &BaseColor) -> Option<egui::TextureId> {
    match thumbs.get(ui.ctx(), &base.image, base.edge) {
        Thumb::Ready(t) => Some(t.id()),
        _ => None,
    }
}

/// The view's note while several textures are shown: still loading, else how many could not be read.
pub fn textures_note<'a>(
    ui: &egui::Ui,
    i18n: &Localizer,
    thumbs: &Thumbnails,
    bases: impl IntoIterator<Item = &'a BaseColor>,
) -> Option<String> {
    let mut loading = false;
    let mut failed = 0usize;
    for base in bases {
        match thumbs.get(ui.ctx(), &base.image, base.edge) {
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
/// materials overlap rightly), its corners shaded by how much their normals face the viewer ([`shades`]; the whole
/// triangle flat where the model has none), with the UVs flipped to egui's
/// convention (v down). A mesh has one texture: a new one starts wherever the next triangle's texture differs. In
/// perspective what is behind the camera is cut off, and [`add_textured`] keeps the textures in place.
pub fn build_surfaces(layers: &[SurfaceLayer<'_>], view: &View, rect: Rect) -> Vec<Mesh> {
    let pr = view.projector([rect.width(), rect.height()]);
    let near = pr.near();
    let corner = |v: [f32; 3], uv: Pos2, shade: f32| {
        let [x, y] = pr.to_screen(v);
        Corner {
            view: v,
            at: pos2(rect.min.x + x, rect.min.y + y),
            uv,
            shade,
        }
    };
    // without a texture: the default texture's white pixel (anywhere else is the font atlas)
    let points: Vec<Vec<Corner>> = layers
        .iter()
        .map(|layer| {
            let o = layer.offset;
            let sf = layer.surface;
            sf.positions
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let uv = match layer.texture {
                        Some(_) => {
                            let uv = sf.uvs.get(i).copied().unwrap_or_default();
                            pos2(uv[0], 1.0 - uv[1])
                        }
                        None => egui::epaint::WHITE_UV,
                    };
                    let v = pr.to_view([p[0] + o[0], p[1] + o[1], p[2] + o[2]]);
                    let facing = match sf.normals.get(i) {
                        Some(n) if *n != [0; 3] => normal_facing(&pr, v, n.map(f32::from)),
                        _ => f32::NAN,
                    };
                    corner(v, uv, facing)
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
                .map(|(n, t)| (t.map(|i| pts[i as usize].view[2]), l, n))
                .filter(|(z, _, _)| z.iter().any(|z| *z >= near))
                .map(|(z, l, n)| (z.iter().sum::<f32>(), l, n)),
        );
    }
    // farthest first (larger depth is farther)
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    // opaque: only the colour darkens (gamma_multiply would make the face see-through)
    let ramps: Vec<Ramp> = layers.iter().map(|l| ramp(l.tint)).collect();
    let mut meshes: Vec<Mesh> = Vec::new();
    for (_, l, n) in order {
        let layer = &layers[l];
        let texture = layer.texture.unwrap_or_default();
        if meshes.last().is_none_or(|m| m.texture_id != texture) {
            meshes.push(Mesh::with_texture(texture));
        }
        let mesh = meshes.last_mut().expect("pushed above");
        let mut t = layer.surface.triangles[n].map(|i| points[l][i as usize]);
        let lit = shades(&t, &pr);
        for (c, shade) in t.iter_mut().zip(lit) {
            c.shade = shade;
        }
        let ramp = &ramps[l];
        // only a perspective view squeezes a texture toward the far side
        let stretched = pr.distance().filter(|_| layer.texture.is_some());
        let mut add = |t: [Corner; 3]| match stretched {
            Some(distance) => add_textured(mesh, t, distance, ramp, MAX_CUTS),
            None => add_corners(mesh, &t, ramp),
        };
        if t.iter().all(|c| c.view[2] >= near) {
            add(t);
            continue;
        }
        // the part in front of the camera: three or four corners
        let mut front: Vec<Corner> = Vec::with_capacity(4);
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (a_in, b_in) = (a.view[2] >= near, b.view[2] >= near);
            if a_in {
                front.push(a);
            }
            if a_in != b_in {
                let (v, share) = pr.at_near(a.view, b.view);
                let shade = a.shade + (b.shade - a.shade) * share;
                front.push(corner(v, a.uv + (b.uv - a.uv) * share, shade));
            }
        }
        for k in 2..front.len() {
            add([front[0], front[k - 1], front[k]]);
        }
    }
    meshes
}

/// A triangle's corner: its place in the view space and on the screen, its place in the texture and its light.
#[derive(Clone, Copy)]
struct Corner {
    view: [f32; 3],
    at: Pos2,
    uv: Pos2,
    /// How much it faces the viewer, 0 to 1 (before [`shades`]: as [`normal_facing`] gives it, NaN without a normal).
    shade: f32,
}

/// A layer's colour for each 1/255 of [`Corner::shade`].
type Ramp = [Color32; 256];

fn ramp(tint: Color32) -> Ramp {
    std::array::from_fn(|i| {
        let shade = SURFACE_AMBIENT + (1.0 - SURFACE_AMBIENT) * i as f32 / 255.0;
        let k = |c: u8| (c as f32 * shade).round() as u8;
        Color32::from_rgb(k(tint.r()), k(tint.g()), k(tint.b()))
    })
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How much the normal `n` (world, any length) at `v` (view space) faces the viewer: 1 straight at the camera, 0
/// edge-on, below that away from it.
fn normal_facing(pr: &Projector, v: [f32; 3], n: [f32; 3]) -> f32 {
    let (n, sight) = (pr.turned(n), pr.sight(v));
    -dot(n, sight) / (dot(n, n) * dot(sight, sight)).sqrt()
}

/// How much each corner of a triangle faces the viewer, 0 to 1, by its normal. A face is lit from both sides: seen
/// from behind its normals count the other way. Without a normal at a corner all of it is as [`facing`] says.
fn shades(t: &[Corner; 3], pr: &Projector) -> [f32; 3] {
    if t.iter().any(|c| c.shade.is_nan()) {
        return [facing(t, pr.distance()); 3];
    }
    // the view space is left-handed (z away from the viewer), so the winding's normal is the other way round in it
    let side = dot(winding(t), pr.sight(t[0].view)).signum();
    t.map(|c| (c.shade * side).clamp(0.0, 1.0))
}

/// The normal of a triangle's winding in the view space, not of length 1.
fn winding(t: &[Corner; 3]) -> [f32; 3] {
    let [a, b, c] = t.map(|c| c.view);
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

/// How much a triangle faces the viewer: 1 straight on, 0 edge-on. In perspective (the camera `distance` before the
/// centre) that is measured along the line from the camera to it.
fn facing(t: &[Corner; 3], distance: Option<f32>) -> f32 {
    let [a, b, c] = t.map(|c| c.view);
    let normal = winding(t);
    let toward = match distance {
        Some(d) => [
            (a[0] + b[0] + c[0]) / 3.0,
            (a[1] + b[1] + c[1]) / 3.0,
            d + (a[2] + b[2] + c[2]) / 3.0,
        ],
        None => [0.0, 0.0, 1.0],
    };
    let len = (dot(normal, normal) * dot(toward, toward)).sqrt();
    if len > 0.0 {
        (dot(normal, toward).abs() / len).min(1.0)
    } else {
        0.0
    }
}

fn add_corners(mesh: &mut Mesh, t: &[Corner; 3], ramp: &Ramp) {
    let i = mesh.vertices.len() as u32;
    mesh.vertices.extend(t.iter().map(|c| egui::epaint::Vertex {
        pos: c.at,
        uv: c.uv,
        color: ramp[(c.shade * 255.0 + 0.5) as usize],
    }));
    mesh.add_triangle(i, i + 1, i + 2);
}

/// Adds a textured triangle seen in perspective. egui spreads a texture evenly over a triangle's pixels, while its
/// far side has to show more of it: a large tilted triangle would have its texture in the wrong place, sliding as the
/// view turns. So the edge along which the texture would be off the most is halved until none is off by more than
/// [`MAX_SLIP`]. Whether an edge is cut depends on that edge only, so neighbours cut a shared one alike and no gap
/// opens; a dense model's triangles are too small to need any.
fn add_textured(mesh: &mut Mesh, t: [Corner; 3], distance: f32, ramp: &Ramp, cuts: u8) {
    // at the middle of the edge on the screen, in pixels (squared)
    let slip = |a: &Corner, b: &Corner| {
        let near_far = (a.view[2] - b.view[2]) / (2.0 * distance + a.view[2] + b.view[2]);
        (a.at - b.at).length_sq() * near_far * near_far / 4.0
    };
    let slips = [slip(&t[0], &t[1]), slip(&t[1], &t[2]), slip(&t[2], &t[0])];
    let mut k = 0;
    for i in 1..3 {
        if slips[i] > slips[k] {
            k = i;
        }
    }
    if cuts == 0 || slips[k] <= MAX_SLIP * MAX_SLIP {
        add_corners(mesh, &t, ramp);
        return;
    }
    let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
    // the middle in space, which on the screen lies on the same line nearer to the far end
    let (wa, wb) = (distance + a.view[2], distance + b.view[2]);
    let middle = Corner {
        view: [0, 1, 2].map(|i| (a.view[i] + b.view[i]) / 2.0),
        at: a.at + (b.at - a.at) * (wb / (wa + wb)),
        uv: a.uv + (b.uv - a.uv) / 2.0,
        shade: (a.shade + b.shade) / 2.0,
    };
    add_textured(mesh, [a, middle, c], distance, ramp, cuts - 1);
    add_textured(mesh, [middle, b, c], distance, ramp, cuts - 1);
}

/// Adds each edge of `layer` as a quad of `width` points.
fn add_edges(mesh: &mut Mesh, layer: &Layer<'_>, pr: &Projector, origin: Pos2, width: f32) {
    let o = layer.offset;
    let view = |i: u32| {
        let p = layer.wire.positions[i as usize];
        pr.to_view([p[0] + o[0], p[1] + o[1], p[2] + o[2]])
    };
    let screen = |v: [f32; 3]| {
        let [x, y] = pr.to_screen(v);
        (pos2(origin.x + x, origin.y + y), v[2])
    };
    let points: Vec<(Pos2, f32)> = (0..layer.wire.positions.len() as u32)
        .map(|i| screen(view(i)))
        .collect();
    let near = pr.near();
    let half = width / 2.0;
    for [a, b] in &layer.wire.edges {
        let (Some(&(mut pa, mut da)), Some(&(mut pb, mut db))) =
            (points.get(*a as usize), points.get(*b as usize))
        else {
            continue;
        };
        if da < near || db < near {
            // only the part in front of the camera
            let Some((a, b)) = pr.clip(view(*a), view(*b)) else {
                continue;
            };
            ((pa, da), (pb, db)) = (screen(a), screen(b));
        }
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
        let shade =
            1.0 - DEPTH_FADE * ((pr.shade_depth(da) + pr.shade_depth(db)) / 2.0 + 1.0) / 2.0;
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
            normals: Vec::new(),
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
        view.lens = Lens::Orthographic; // the third is seen edge-on only so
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
            normals: Vec::new(),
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

    /// Straight from the front, the unit box framed.
    fn front(lens: Lens) -> View {
        View {
            lens,
            yaw: 0.0,
            pitch: 0.0,
            ..View::framed(Bounds {
                min: [-1.0; 3],
                max: [1.0; 3],
            })
        }
    }

    /// Task 152: a triangle and an edge that go past the camera are cut there, on their own side of the screen.
    #[test]
    fn what_goes_behind_the_camera_is_cut_off() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
        let sf = Surface {
            positions: vec![[0.2, 0.0, 0.2], [0.6, 0.0, 0.2], [0.4, -30.0, 0.2]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
            triangles: vec![[0, 1, 2]],
            normals: Vec::new(),
        };
        let wire = MaterialWire {
            positions: sf.positions.clone(),
            edges: vec![[0, 2], [2, 2]],
            ..Default::default()
        };
        let view = front(Lens::Perspective);
        let plain = SurfaceLayer {
            surface: &sf,
            texture: None,
            tint: Color32::WHITE,
            offset: [0.0; 3],
        };
        let mesh = build_surface(&plain, &view, rect);
        assert_eq!(mesh.indices.len(), 6, "four corners are left");
        let layer = Layer {
            wire: &wire,
            color: Color32::WHITE,
            offset: [0.0; 3],
        };
        let edges = build(&[layer], &view, rect, 1.0);
        assert_eq!(edges.indices.len(), 6, "the edge behind is gone");
        for v in mesh.vertices.iter().chain(&edges.vertices) {
            assert!(v.pos.x > 100.0 && v.pos.y < 100.0, "{:?}", v.pos);
            assert!(v.pos.x < 2000.0 && v.pos.y > -2000.0, "{:?}", v.pos);
        }
        // all of it behind: nothing
        let behind = SurfaceLayer {
            offset: [0.0, -40.0, 0.0],
            ..plain
        };
        assert!(build_surfaces(&[behind], &view, rect).is_empty());
    }

    /// Task 152: over a large floor going into the depth the texture is in its right place everywhere in
    /// perspective; orthographic needs no more triangles than there are.
    #[test]
    fn a_texture_keeps_its_place_in_perspective() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0));
        let sf = Surface {
            positions: vec![
                [-1.0, -1.0, -0.6],
                [1.0, -1.0, -0.6],
                [1.0, 1.0, -0.6],
                [-1.0, 1.0, -0.6],
            ],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            normals: Vec::new(),
        };
        let layer = SurfaceLayer {
            surface: &sf,
            texture: Some(egui::TextureId::User(1)),
            tint: Color32::WHITE,
            offset: [0.0; 3],
        };
        let flat = build_surface(&layer, &front(Lens::Orthographic), rect);
        assert_eq!(flat.indices.len(), 6);
        let view = front(Lens::Perspective);
        let mesh = build_surface(&layer, &view, rect);
        let count = mesh.indices.len() / 3;
        assert!(count > 2 && count < 500, "{count}");
        for t in mesh.indices.chunks(3) {
            let t = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
            // the middle of the drawn triangle: the floor's point that its texture place names lands there
            let mid = |f: fn(&egui::epaint::Vertex) -> Pos2| {
                ((f(&t[0]).to_vec2() + f(&t[1]).to_vec2() + f(&t[2]).to_vec2()) / 3.0).to_pos2()
            };
            let (at, uv) = (mid(|v| v.pos), mid(|v| v.uv));
            let p = [uv.x * 2.0 - 1.0, (1.0 - uv.y) * 2.0 - 1.0, -0.6];
            let q = view.project(p, [400.0, 400.0]);
            assert!((pos2(q.x, q.y) - at).length() < 1.5, "{q:?} {at:?}");
        }
    }

    /// Task 165: a square in the x-z plane facing the viewer, its left side turned 60 degrees to the left and its right
    /// side straight at the viewer.
    fn curved() -> Surface {
        let snorm = |n: [f32; 3]| n.map(|c| (c * 32767.0).round() as i16);
        let (left, right) = (snorm([-0.866_025, -0.5, 0.0]), snorm([0.0, -1.0, 0.0]));
        Surface {
            positions: vec![
                [-0.5, 0.0, -0.5],
                [0.5, 0.0, -0.5],
                [0.5, 0.0, 0.5],
                [-0.5, 0.0, 0.5],
            ],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            normals: vec![left, right, right, left],
        }
    }

    fn plain(surface: &Surface) -> SurfaceLayer<'_> {
        SurfaceLayer {
            surface,
            texture: None,
            tint: Color32::WHITE,
            offset: [0.0; 3],
        }
    }

    /// Task 165: each corner is shaded by its own normal, alike from in front and behind and however the faces wind.
    #[test]
    fn corners_are_shaded_by_their_normals() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
        let grey = |facing: f32| (255.0 * (0.45 + 0.55 * facing)).round() as i32;
        let reds = |sf: &Surface, view: &View| -> Vec<i32> {
            let m = build_surface(&plain(sf), view, rect);
            let mut v: Vec<_> = m.vertices.iter().map(|v| v.color.r() as i32).collect();
            v.sort_unstable();
            v
        };
        let near = |a: &[i32], b: &[i32]| {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1)
        };
        let (half, full) = (grey(0.5), grey(1.0));
        let want = [half, half, half, full, full, full];
        let sf = curved();
        let view = front(Lens::Orthographic);
        assert!(near(&reds(&sf, &view), &want), "{:?}", reds(&sf, &view));
        // the same from behind
        let behind = View {
            yaw: std::f32::consts::PI,
            ..view
        };
        assert!(near(&reds(&sf, &behind), &want));
        // turned over: faces and normals
        let mut over = sf.clone();
        over.triangles = vec![[2, 1, 0], [3, 2, 0]];
        for n in &mut over.normals {
            *n = n.map(|c| -c);
        }
        assert!(near(&reds(&over, &view), &want));
        // a normal past the edge of what the viewer sees is as dark as it gets, not bright again
        let mut past = sf.clone();
        past.normals[0] = [-23170, 23170, 0];
        assert_eq!(reds(&past, &view)[0], grey(0.0));
        // a corner without a normal: its triangles are flat, by where they face
        let mut none = sf.clone();
        none.normals[0] = [0; 3];
        assert_eq!(reds(&none, &view), [full; 6]);
        // in perspective by the line from the camera: a flat square a little darker at its corners, all alike
        let mut flat = sf;
        flat.normals = vec![[0, -32767, 0]; 4];
        let r = reds(&flat, &front(Lens::Perspective));
        assert!(r[5] - r[0] <= 1 && r[0] > grey(0.9) && r[0] < full, "{r:?}");
    }

    /// Task 165: what a triangle is cut into (for its texture, or at the camera) has the light it had there whole.
    #[test]
    fn cut_triangles_keep_their_shading() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0));
        let mut sf = curved();
        // a floor into the depth, lit from its near side (y -1) to its far one
        for p in &mut sf.positions {
            *p = [-p[2] * 2.0, p[0] * 2.0, -0.6];
        }
        sf.normals = vec![[0, 0, 32767], [0, -32767, 0], [0, -32767, 0], [0, 0, 32767]];
        let view = front(Lens::Perspective);
        let ends = |m: &Mesh| {
            let v = |far: f32| {
                let c = |v: &&egui::epaint::Vertex| (v.uv.x - far).abs() < 1e-6 && v.uv.y > 0.99;
                m.vertices.iter().find(c).unwrap().color.r() as f32
            };
            (v(0.0), v(1.0))
        };
        let textured = SurfaceLayer {
            texture: Some(egui::TextureId::User(1)),
            ..plain(&sf)
        };
        let mesh = build_surface(&textured, &view, rect);
        assert!(mesh.indices.len() > 6);
        let (a, b) = ends(&mesh);
        assert!((a - b).abs() > 40.0, "{a} {b}");
        let mut between = 0;
        for v in mesh.vertices.iter().filter(|v| v.uv.y > 0.99) {
            let want = a + (b - a) * v.uv.x;
            assert!((v.color.r() as f32 - want).abs() < 2.0, "{v:?} {want}");
            between += usize::from(v.uv.x > 0.01 && v.uv.x < 0.99);
        }
        assert!(between > 0);
        // cut at the camera: every colour is between those of the corners
        let mut long = sf.clone();
        for p in &mut long.positions {
            p[1] *= 10.0;
        }
        let mesh = build_surface(&plain(&long), &view, rect);
        assert!(mesh.vertices.len() > 3);
        let near_plane = mesh
            .vertices
            .iter()
            .filter(|v| v.color.r() > 116 && v.color.r() < 254)
            .count();
        assert!(near_plane > 0, "{:?}", mesh.vertices);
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
