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
//! `views::lightbox`).

use crate::widgets::HintExt as _;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::SystemTime;

use eframe::egui;

/// What a view shows for one thumbnail.
#[derive(Clone)]
pub enum Thumb {
    Loading,
    Ready(egui::TextureHandle),
    /// The file could not be read (English technical text, shown as the detail of a translated message).
    Failed(String),
}

type Key = (PathBuf, u32);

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
    stamp: Stamp,
    /// Set by [`Thumbnails::invalidate`]: compare the stamp on the next request.
    check: bool,
}

/// A decoded image, or why it failed.
struct Done {
    key: Key,
    stamp: Stamp,
    result: Result<(egui::ColorImage, [u32; 2]), String>,
}

/// Work waiting for a worker, newest first (what was just scrolled into view comes first).
#[derive(Default)]
struct Queue {
    jobs: Vec<Key>,
    closed: bool,
}

struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
}

struct Inner {
    entries: HashMap<Key, Entry>,
    queued: HashSet<Key>,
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
                done,
                workers_started: false,
                repaint: None,
            }),
            shared: Arc::new(Shared {
                queue: Mutex::new(Queue::default()),
                wake: Condvar::new(),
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
        inner.repaint.get_or_insert_with(|| ctx.clone());
        // Take what the workers finished.
        while let Ok(done) = inner.done.try_recv() {
            inner.queued.remove(&done.key);
            let name = format!("thumb:{}:{}", done.key.0.display(), done.key.1);
            let (thumb, source) = match done.result {
                // repeating, so a UV outside 0..1 of the textured preview (task 051) tiles; a thumbnail shows 0..1 only
                Ok((image, source)) => (
                    Thumb::Ready(ctx.load_texture(
                        name,
                        image,
                        egui::TextureOptions::LINEAR_REPEAT,
                    )),
                    Some(source),
                ),
                Err(e) => (Thumb::Failed(e), None),
            };
            inner.entries.insert(
                done.key,
                Entry {
                    thumb,
                    source,
                    stamp: done.stamp,
                    check: false,
                },
            );
        }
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
        if inner.queued.insert(key.clone()) {
            self.start_workers(&mut inner);
            let mut q = self.shared.queue.lock().expect("thumbnail queue lock");
            q.jobs.push(key);
            drop(q);
            self.shared.wake.notify_one();
        }
        Thumb::Loading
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

    /// Check every cached thumbnail against its file again on its next request.
    pub fn invalidate(&self) {
        let mut inner = self.inner.lock().expect("thumbnail cache lock");
        for e in inner.entries.values_mut() {
            e.check = true;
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
        let key = {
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
        let stamp = stamp(&key.0);
        let result = std::panic::catch_unwind(|| {
            avipack_core::textures::ingest::thumbnail_sized(&key.0, key.1)
        })
        .unwrap_or_else(|_| Err("the decoder failed".to_owned()))
        .map(|(img, source)| {
            let size = [img.width() as usize, img.height() as usize];
            (
                egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
                source,
            )
        });
        if sender.send(Done { key, stamp, result }).is_err() {
            return;
        }
        if let Some(ctx) = repaint {
            ctx.request_repaint();
        }
    }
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
    match thumbs.get(ui.ctx(), path, edge) {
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

/// The texture the lightbox shows: the file and its translated role, when known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lightbox {
    pub path: PathBuf,
    pub role: Option<String>,
}

fn lightbox_id() -> egui::Id {
    egui::Id::unique("texture-lightbox")
}

/// Opens the lightbox on `texture` (drawn over the window by `views::lightbox`).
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

    /// A 2 x 1 RGBA PNG.
    fn write_png(path: &Path) {
        image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255])
            .unwrap()
            .save(path)
            .unwrap();
    }
}
