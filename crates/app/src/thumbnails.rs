//! Texture thumbnails for the views: decoded and shrunk off the UI thread, kept as egui textures per path and
//! size.
//!
//! [`Thumbnails::get`] never blocks: the first call for a path queues it for a small pool of worker threads and
//! answers [`Thumb::Loading`]; once decoded, the image becomes an egui texture on the next call (the worker asks
//! for a repaint). An entry is checked against the file's size and modification time again after
//! [`Thumbnails::invalidate`] (called when the derived data changes), so a changed file is decoded again.
//!
//! The larger previews of task 074 come from the same cache at a bigger size ([`preview`]): the hover tooltip of
//! every thumbnail, and the lightbox a left-click on a [`show_target`] opens ([`open_lightbox`]; drawn by
//! `views::lightbox`). The lightbox can also show single channels ([`Channels`], [`Thumbnails::view`]): while it is
//! open the shrunk pixels of its texture are kept, so a switch only converts them (on a worker) and decodes nothing.

use crate::widgets::HintExt as _;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::SystemTime;

use avipack_core::textures::ingest::{Thumbnail, thumbnail_sized};
use eframe::egui;

/// What a view shows for one thumbnail.
#[derive(Clone)]
pub enum Thumb {
    Loading,
    Ready(egui::TextureHandle),
    /// The file could not be read (English technical text, shown as the detail of a translated message).
    Failed(String),
}

/// Which channels of a texture the lightbox shows (task 149), as stored in the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Channels {
    /// The colours with their transparency (on the checkerboard), like every other thumbnail.
    #[default]
    Rgba,
    /// The colours, alpha ignored.
    Rgb,
    R,
    G,
    B,
    A,
}

impl Channels {
    pub const ALL: [Self; 6] = [Self::Rgba, Self::Rgb, Self::R, Self::G, Self::B, Self::A];

    /// The picture to draw: a single channel as solid grey (0 black, 255 white).
    fn picture(self, thumbnail: &Thumbnail) -> egui::ColorImage {
        let image = &thumbnail.image;
        let size = [image.width() as usize, image.height() as usize];
        let gray = |c: usize| {
            let pixels = image.pixels().map(|p| egui::Color32::from_gray(p.0[c]));
            egui::ColorImage::new(size, pixels.collect())
        };
        match self {
            Self::Rgba => egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
            Self::Rgb => {
                let pixels = image.pixels().map(|p| {
                    let [r, g, b, _] = p.0;
                    egui::Color32::from_rgb(r, g, b)
                });
                egui::ColorImage::new(size, pixels.collect())
            }
            Self::R => gray(0),
            Self::G => gray(1),
            Self::B => gray(2),
            Self::A => gray(3),
        }
    }
}

type Key = (PathBuf, u32);

/// A picture to make: an image at a size, and which channels of it.
type Job = (Key, Channels);

/// File size and modification time, to notice a changed file.
type Stamp = Option<(u64, SystemTime)>;

fn stamp(path: &Path) -> Stamp {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

struct Entry {
    thumb: Thumb,
    /// Width and height of the image in the file, once decoded.
    source: Option<[u32; 2]>,
    /// Whether the file has an alpha channel, once decoded.
    alpha: Option<bool>,
    stamp: Stamp,
    /// Set by [`Thumbnails::invalidate`]: compare the stamp on the next request.
    check: bool,
}

/// A decoded image, or why it failed.
struct Done {
    job: Job,
    stamp: Stamp,
    result: Result<Picture, String>,
}

struct Picture {
    image: egui::ColorImage,
    source: [u32; 2],
    alpha: bool,
}

/// The texture the lightbox shows, and its shrunk pixels as stored once a worker decoded them.
#[derive(Default)]
struct Kept {
    key: Option<Key>,
    pixels: Option<(Stamp, Arc<Thumbnail>)>,
}

/// What the lightbox shows of its texture when that is not [`Channels::Rgba`] (which is an [`Entry`]).
struct ChannelView {
    key: Key,
    /// The channels asked for.
    channels: Channels,
    /// The last finished picture, maybe still of the channels asked for before.
    shown: Option<(Channels, Thumb)>,
}

/// Work waiting for a worker, newest first (what was just scrolled into view comes first).
#[derive(Default)]
struct Queue {
    jobs: Vec<Job>,
    closed: bool,
}

struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
    kept: Mutex<Kept>,
}

struct Inner {
    entries: HashMap<Key, Entry>,
    queued: HashSet<Job>,
    view: Option<ChannelView>,
    done: Receiver<Done>,
    workers_started: bool,
    repaint: Option<egui::Context>,
}

pub struct Thumbnails {
    inner: Mutex<Inner>,
    shared: Arc<Shared>,
    sender: Sender<Done>,
    workers: usize,
}

impl Default for Thumbnails {
    fn default() -> Self {
        let (sender, done) = channel();
        let workers = std::thread::available_parallelism()
            .map_or(2, |n| n.get())
            .clamp(1, 4);
        Self {
            inner: Mutex::new(Inner {
                entries: HashMap::new(),
                queued: HashSet::new(),
                view: None,
                done,
                workers_started: false,
                repaint: None,
            }),
            shared: Arc::new(Shared {
                queue: Mutex::new(Queue::default()),
                wake: Condvar::new(),
                kept: Mutex::default(),
            }),
            sender,
            workers,
        }
    }
}

impl Drop for Thumbnails {
    fn drop(&mut self) {
        if let Ok(mut q) = self.shared.queue.lock() {
            q.closed = true;
            q.jobs.clear();
        }
        self.shared.wake.notify_all();
    }
}

impl Thumbnails {
    /// The thumbnail of `path` at most `edge` pixels wide and high. Never blocks.
    pub fn get(&self, ctx: &egui::Context, path: &Path, edge: u32) -> Thumb {
        let mut inner = self.inner.lock().expect("thumbnail cache lock");
        self.take_finished(&mut inner, ctx);
        let key = (path.to_path_buf(), edge);
        if let Some(entry) = inner.entries.get_mut(&key) {
            if !entry.check {
                return entry.thumb.clone();
            }
            entry.check = false;
            if stamp(path) == entry.stamp {
                return entry.thumb.clone();
            }
            inner.entries.remove(&key);
        }
        self.enqueue(&mut inner, (key, Channels::Rgba));
        Thumb::Loading
    }

    /// Like [`Self::get`], for the lightbox: `channels` of `path`, whose shrunk pixels are kept until
    /// [`Self::close_view`]. While a switch is converted the picture before it stays.
    pub fn view(&self, ctx: &egui::Context, path: &Path, edge: u32, channels: Channels) -> Thumb {
        let key = (path.to_path_buf(), edge);
        let kept = {
            let mut kept = self.shared.kept.lock().expect("kept pixels lock");
            if kept.key.as_ref() != Some(&key) {
                *kept = Kept {
                    key: Some(key.clone()),
                    pixels: None,
                };
            }
            kept.pixels.is_some()
        };
        if channels == Channels::Rgba {
            self.inner.lock().expect("thumbnail cache lock").view = None;
            return self.get(ctx, path, edge);
        }
        let mut inner = self.inner.lock().expect("thumbnail cache lock");
        match &mut inner.view {
            Some(v) if v.key == key => v.channels = channels,
            v => {
                *v = Some(ChannelView {
                    key: key.clone(),
                    channels,
                    shown: None,
                })
            }
        }
        self.take_finished(&mut inner, ctx);
        let shown = inner.view.as_ref().and_then(|v| v.shown.clone());
        if let Some((c, thumb)) = &shown
            && *c == channels
        {
            return thumb.clone();
        }
        let rgba = (key, Channels::Rgba);
        // The image is still being decoded: its pixels are kept, so wait for them instead of decoding twice.
        if !inner.queued.contains(&rgba) {
            self.enqueue(&mut inner, (rgba.0.clone(), channels));
        }
        if !kept {
            return Thumb::Loading;
        }
        shown
            .map(|(_, thumb)| thumb)
            .or_else(|| inner.entries.get(&rgba.0).map(|e| e.thumb.clone()))
            .unwrap_or(Thumb::Loading)
    }

    /// Forgets what [`Self::view`] kept: the lightbox is closed.
    pub fn close_view(&self) {
        self.inner.lock().expect("thumbnail cache lock").view = None;
        *self.shared.kept.lock().expect("kept pixels lock") = Kept::default();
    }

    /// Takes what the workers finished.
    fn take_finished(&self, inner: &mut Inner, ctx: &egui::Context) {
        inner.repaint.get_or_insert_with(|| ctx.clone());
        while let Ok(done) = inner.done.try_recv() {
            inner.queued.remove(&done.job);
            let (key, channels) = done.job;
            let name = format!("thumb:{}:{}:{channels:?}", key.0.display(), key.1);
            let (thumb, source, alpha) = match done.result {
                // repeating, so a UV outside 0..1 of the textured preview (task 051) tiles; a thumbnail shows 0..1 only
                Ok(p) => (
                    Thumb::Ready(ctx.load_texture(
                        name,
                        p.image,
                        egui::TextureOptions::LINEAR_REPEAT,
                    )),
                    Some(p.source),
                    Some(p.alpha),
                ),
                Err(e) => (Thumb::Failed(e), None, None),
            };
            if channels != Channels::Rgba {
                // Only what the lightbox still asks for.
                if let Some(v) = &mut inner.view
                    && v.key == key
                    && v.channels == channels
                {
                    v.shown = Some((channels, thumb));
                }
                continue;
            }
            inner.entries.insert(
                key,
                Entry {
                    thumb,
                    source,
                    alpha,
                    stamp: done.stamp,
                    check: false,
                },
            );
        }
    }

    fn enqueue(&self, inner: &mut Inner, job: Job) {
        if inner.queued.insert(job.clone()) {
            self.start_workers(inner);
            let mut q = self.shared.queue.lock().expect("thumbnail queue lock");
            q.jobs.push(job);
            drop(q);
            self.shared.wake.notify_one();
        }
    }

    /// Width and height of the image in `path`, known once any size of it was decoded.
    pub fn source_size(&self, path: &Path) -> Option<[u32; 2]> {
        let inner = self.inner.lock().expect("thumbnail cache lock");
        inner
            .entries
            .iter()
            .find(|((p, _), _)| p == path)
            .and_then(|(_, e)| e.source)
    }

    /// Whether the file `path` has an alpha channel, known once any size of it was decoded.
    pub fn has_alpha(&self, path: &Path) -> Option<bool> {
        let inner = self.inner.lock().expect("thumbnail cache lock");
        inner
            .entries
            .iter()
            .find(|((p, _), _)| p == path)
            .and_then(|(_, e)| e.alpha)
    }

    /// Check every cached thumbnail against its file again on its next request.
    pub fn invalidate(&self) {
        let mut inner = self.inner.lock().expect("thumbnail cache lock");
        for e in inner.entries.values_mut() {
            e.check = true;
        }
        if let Some(v) = &mut inner.view {
            v.shown = None;
        }
    }

    /// Number of thumbnails decoded or failed (for tests).
    #[cfg(test)]
    pub fn finished(&self) -> usize {
        self.inner.lock().unwrap().entries.len()
    }

    fn start_workers(&self, inner: &mut Inner) {
        if inner.workers_started {
            return;
        }
        inner.workers_started = true;
        for n in 0..self.workers {
            let shared = self.shared.clone();
            let sender = self.sender.clone();
            let repaint = inner.repaint.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("thumbnails-{n}"))
                .spawn(move || work(&shared, &sender, repaint.as_ref()));
            if spawned.is_err() {
                // No thread: the entries stay Loading; nothing else breaks.
                break;
            }
        }
    }
}

fn work(shared: &Shared, sender: &Sender<Done>, repaint: Option<&egui::Context>) {
    loop {
        let job = {
            let mut q = shared.queue.lock().expect("thumbnail queue lock");
            loop {
                if q.closed {
                    return;
                }
                if let Some(k) = q.jobs.pop() {
                    break k;
                }
                q = shared.wake.wait(q).expect("thumbnail queue lock");
            }
        };
        let (key, channels) = &job;
        let stamp = stamp(&key.0);
        let result = pixels(shared, key, stamp).map(|t| Picture {
            image: channels.picture(&t),
            source: t.source,
            alpha: t.alpha,
        });
        if sender.send(Done { job, stamp, result }).is_err() {
            return;
        }
        if let Some(ctx) = repaint {
            ctx.request_repaint();
        }
    }
}

/// The shrunk pixels of `key`: the ones kept for the lightbox while the file is unchanged, else decoded (and kept
/// when the lightbox shows them).
fn pixels(shared: &Shared, key: &Key, stamp: Stamp) -> Result<Arc<Thumbnail>, String> {
    let kept = || shared.kept.lock().expect("kept pixels lock");
    {
        let kept = kept();
        if let Some((s, pixels)) = &kept.pixels
            && kept.key.as_ref() == Some(key)
            && *s == stamp
        {
            return Ok(pixels.clone());
        }
    }
    let pixels = std::panic::catch_unwind(|| thumbnail_sized(&key.0, key.1))
        .unwrap_or_else(|_| Err("the decoder failed".to_owned()))
        .map(Arc::new)?;
    let mut kept = kept();
    if kept.key.as_ref() == Some(key) {
        kept.pixels = Some((stamp, pixels.clone()));
    }
    Ok(pixels)
}

/// Paints a checkerboard (behind transparent images and while a preview loads).
pub fn checkerboard(painter: &egui::Painter, rect: egui::Rect, colors: [egui::Color32; 2]) {
    painter.rect_filled(rect, 0.0, colors[1]);
    let cell = (rect.width().min(rect.height()) / 3.0).max(3.0);
    let mut y = rect.top();
    let mut row = 0;
    while y < rect.bottom() {
        let mut x = rect.left() + if row % 2 == 0 { 0.0 } else { cell };
        while x < rect.right() {
            let r = egui::Rect::from_min_max(
                egui::pos2(x, y),
                egui::pos2((x + cell).min(rect.right()), (y + cell).min(rect.bottom())),
            );
            painter.rect_filled(r, 0.0, colors[0]);
            x += 2.0 * cell;
        }
        y += cell;
        row += 1;
    }
}

/// A square thumbnail widget: the image (fitted, aspect kept) on a checkerboard, the checkerboard alone while it
/// loads, an error mark when the file can't be read. Hovering shows the file and a larger preview ([`preview`]), or
/// the error.
pub fn show(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    path: &Path,
    size: f32,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
) -> egui::Response {
    show_sense(ui, thumbs, path, size, palette, i18n, egui::Sense::hover())
}

/// [`show`] as a target: focusable and clickable. A left-click (or Enter / Space while focused) opens the lightbox
/// ([`open_lightbox`]) with `role()`, the translated role of the texture when it is known (asked only on a click);
/// a right-click is left to the caller (the texture menu).
pub fn show_target(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    path: &Path,
    size: f32,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
    role: impl FnOnce() -> Option<String>,
) -> egui::Response {
    let response = show_sense(ui, thumbs, path, size, palette, i18n, egui::Sense::click());
    if response.clicked() {
        open_lightbox(
            ui.ctx(),
            Lightbox {
                path: path.to_path_buf(),
                role: role(),
                channels: Channels::default(),
            },
        );
    }
    response
}

fn show_sense(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    path: &Path,
    size: f32,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
    sense: egui::Sense,
) -> egui::Response {
    let edge = (size * ui.ctx().pixels_per_point()).round().max(1.0) as u32;
    let side = egui::vec2(size, size);
    let name = path.display().to_string();
    match thumbs.get(ui.ctx(), path, edge) {
        Thumb::Ready(tex) => {
            let (rect, response) = ui.allocate_exact_size(side, sense);
            checkerboard(ui.painter(), rect, palette.checker);
            egui::Image::new(&tex)
                .fit_to_exact_size(side)
                .paint_at(ui, rect);
            let label = name.clone();
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, label.clone()));
            response.on_hover_ui(|ui| {
                ui.label(name);
                let max = crate::theme::metrics(ui.ctx()).texture_preview_size;
                preview(ui, thumbs, path, egui::vec2(max, max), palette, i18n);
            })
        }
        Thumb::Loading => {
            let (rect, response) = ui.allocate_exact_size(side, sense);
            checkerboard(ui.painter(), rect, palette.checker);
            response.on_hover_hint(i18n.tr("thumbnail-loading"))
        }
        Thumb::Failed(e) => {
            let text = failed_text(i18n, &name, e);
            // A crossed-out box (drawn, so it needs no icon font).
            let (rect, response) = ui.allocate_exact_size(side, sense);
            let r = rect.shrink(size * 0.15);
            let stroke = egui::Stroke::new((size * 0.06).max(1.0), palette.error);
            let p = ui.painter();
            p.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Inside);
            p.line_segment([r.left_top(), r.right_bottom()], stroke);
            p.line_segment([r.right_top(), r.left_bottom()], stroke);
            let label = text.clone();
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, label.clone()));
            response.on_hover_hint(text)
        }
    }
}

fn failed_text(i18n: &avipack_i18n::Localizer, name: &str, detail: String) -> String {
    let mut args = avipack_i18n::FluentArgs::new();
    args.set("file", name.to_owned());
    args.set("detail", detail);
    i18n.tr_args("thumbnail-error", &args)
}

/// The decode size for a preview `px` pixels on its longer side: the next power of two (64 to 4096), so a resized
/// window or lightbox reuses the cached image instead of decoding the file again.
fn preview_edge(px: f32) -> u32 {
    (px.max(1.0).ceil() as u32)
        .next_power_of_two()
        .clamp(64, 4096)
}

/// The image of `path` as large as fits in `max` (aspect kept; a small image is enlarged), on a checkerboard; decoded
/// off the UI thread at a size of its own ([`preview_edge`]), the checkerboard while it loads, the error when the
/// file can't be read. Labelled `thumbnail-preview` for screen readers.
pub fn preview(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    path: &Path,
    max: egui::Vec2,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let get = |edge| thumbs.get(&ctx, path, edge);
    preview_of(ui, thumbs, path, max, palette, i18n, get)
}

/// [`preview`] in the lightbox: the channels `texture` has picked.
pub fn lightbox_preview(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    texture: &Lightbox,
    max: egui::Vec2,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let get = |edge| thumbs.view(&ctx, &texture.path, edge, texture.channels);
    preview_of(ui, thumbs, &texture.path, max, palette, i18n, get)
}

/// [`preview`] of the picture `get` gives for a decode size.
fn preview_of(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    path: &Path,
    max: egui::Vec2,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
    get: impl FnOnce(u32) -> Thumb,
) -> egui::Response {
    let max = max.max(egui::vec2(1.0, 1.0));
    let edge = preview_edge(max.max_elem() * ui.ctx().pixels_per_point());
    let name = file_label(path);
    let mut args = avipack_i18n::FluentArgs::new();
    args.set("file", name.clone());
    let label = i18n.tr_args("thumbnail-preview", &args);
    let fit = |w: f32, h: f32| {
        let scale = (max.x / w.max(1.0)).min(max.y / h.max(1.0));
        egui::vec2(w * scale, h * scale)
    };
    match get(edge) {
        Thumb::Ready(tex) => {
            let [w, h] = tex.size();
            let (rect, response) =
                ui.allocate_exact_size(fit(w as f32, h as f32), egui::Sense::hover());
            checkerboard(ui.painter(), rect, palette.checker);
            egui::Image::new(&tex)
                .fit_to_exact_size(rect.size())
                .paint_at(ui, rect);
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, label.clone()));
            response
        }
        Thumb::Loading => {
            let size = match thumbs.source_size(path) {
                Some([w, h]) => fit(w as f32, h as f32),
                None => max,
            };
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
            checkerboard(ui.painter(), rect, palette.checker);
            let text = i18n.tr("thumbnail-loading");
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                &text,
                egui::TextStyle::Body.resolve(ui.style()),
                palette.muted,
            );
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, text.clone()));
            response
        }
        Thumb::Failed(e) => ui.colored_label(palette.error, failed_text(i18n, &name, e)),
    }
}

/// The file name of `path` (the whole path when it has none).
pub fn file_label(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The texture the lightbox shows: the file, its translated role when known, and the channels picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lightbox {
    pub path: PathBuf,
    pub role: Option<String>,
    pub channels: Channels,
}

fn lightbox_id() -> egui::Id {
    egui::Id::unique("texture-lightbox")
}

/// Opens the lightbox on `texture` (drawn over the window by `views::lightbox`), or changes what it shows.
pub fn open_lightbox(ctx: &egui::Context, texture: Lightbox) {
    ctx.data_mut(|d| d.insert_temp(lightbox_id(), Some(texture)));
}

/// The texture the lightbox shows, if it is open.
pub fn lightbox(ctx: &egui::Context) -> Option<Lightbox> {
    ctx.data(|d| d.get_temp::<Option<Lightbox>>(lightbox_id()))
        .flatten()
}

/// Closes the lightbox.
pub fn close_lightbox(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Option<Lightbox>>(lightbox_id()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait(t: &Thumbnails, ctx: &egui::Context, path: &Path) -> Thumb {
        let start = Instant::now();
        loop {
            match t.get(ctx, path, 16) {
                Thumb::Loading => {
                    assert!(start.elapsed() < Duration::from_secs(10), "never loaded");
                    std::thread::sleep(Duration::from_millis(5));
                }
                done => return done,
            }
        }
    }

    #[test]
    fn decoded_off_thread_cached_and_reloaded_when_changed() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("a.png");
        write_png(&png);
        let ctx = egui::Context::default();
        let t = Thumbnails::default();
        // The first request never blocks.
        assert!(matches!(t.get(&ctx, &png, 16), Thumb::Loading));
        let Thumb::Ready(tex) = wait(&t, &ctx, &png) else {
            panic!("not decoded");
        };
        assert_eq!(tex.size(), [2, 1]);
        // Cached: the same texture without another decode.
        let Thumb::Ready(again) = t.get(&ctx, &png, 16) else {
            panic!("dropped");
        };
        assert_eq!(again.id(), tex.id());

        // A broken file fails; after it changes and the cache is invalidated it is read again.
        let broken = dir.path().join("b.png");
        std::fs::write(&broken, b"nope").unwrap();
        assert!(matches!(wait(&t, &ctx, &broken), Thumb::Failed(_)));
        std::thread::sleep(Duration::from_millis(20));
        write_png(&broken);
        t.invalidate();
        assert!(matches!(wait(&t, &ctx, &broken), Thumb::Ready(_)));
    }

    /// A metallic + smoothness map with smoothness 0: its colours are still there without alpha.
    #[test]
    fn channels_show_the_stored_values_under_a_transparent_pixel() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("m.png");
        image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 100, 50, 0]))
            .save(&png)
            .unwrap();
        for edge in [16, 64] {
            let t = thumbnail_sized(&png, edge).unwrap();
            assert!(t.alpha);
            let shown = |c: Channels| {
                let picture = c.picture(&t);
                assert_eq!(picture.size, [edge as usize; 2]);
                assert!(picture.pixels.iter().all(|p| *p == picture.pixels[0]));
                picture.pixels[0].to_array()
            };
            assert_eq!(
                shown(Channels::Rgba),
                egui::Color32::from_rgba_unmultiplied(200, 100, 50, 0).to_array()
            );
            assert_eq!(shown(Channels::Rgb), [200, 100, 50, 255]);
            assert_eq!(shown(Channels::R), [200, 200, 200, 255]);
            assert_eq!(shown(Channels::G), [100, 100, 100, 255]);
            assert_eq!(shown(Channels::B), [50, 50, 50, 255]);
            assert_eq!(shown(Channels::A), [0, 0, 0, 255]);
        }
    }

    #[test]
    fn switching_channels_does_not_decode_again() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("a.png");
        write_png(&png);
        let ctx = egui::Context::default();
        let t = Thumbnails::default();
        let view = |channels| {
            let start = Instant::now();
            loop {
                let thumb = t.view(&ctx, &png, 16, channels);
                let done = channels == Channels::Rgba
                    || t.inner.lock().unwrap().view.as_ref().is_some_and(|v| {
                        v.shown
                            .as_ref()
                            .is_some_and(|(shown, _)| *shown == channels)
                    });
                if done && !matches!(thumb, Thumb::Loading) {
                    return thumb;
                }
                assert!(start.elapsed() < Duration::from_secs(10), "never loaded");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        assert!(matches!(view(Channels::Rgba), Thumb::Ready(_)));
        // The file can't be decoded any more, but looks unchanged.
        let meta = std::fs::metadata(&png).unwrap();
        std::fs::write(&png, vec![0; meta.len() as usize]).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&png)
            .unwrap()
            .set_modified(meta.modified().unwrap())
            .unwrap();
        assert!(matches!(view(Channels::R), Thumb::Ready(_)));
        assert!(matches!(view(Channels::A), Thumb::Ready(_)));
        // Closed: nothing is kept.
        t.close_view();
        assert!(t.shared.kept.lock().unwrap().pixels.is_none());
        assert!(matches!(view(Channels::R), Thumb::Failed(_)));
    }

    /// A 2 x 1 RGBA PNG.
    fn write_png(path: &Path) {
        image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255])
            .unwrap()
            .save(path)
            .unwrap();
    }
}
