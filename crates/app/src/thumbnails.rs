//! Texture thumbnails for the views: decoded and shrunk off the UI thread, kept as egui textures per image and
//! size.
//!
//! An [`Image`] is a file as it is, or a file the texture repacking would write (task 156), rendered in memory by the
//! repacking's own code. A texture a material uses ([`Texture::Used`]) is shown as the engine gets it.
//!
//! [`Thumbnails::get`] never blocks: the first call for an image queues it for a small pool of worker threads and
//! answers [`Thumb::Loading`]; once decoded, the image becomes an egui texture on the next call (the worker asks
//! for a repaint). An entry is checked against its files' size and modification time again after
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

use avipack_core::config::Platform;
use avipack_core::textures::ingest::{Thumbnail, thumbnail_sized};
use avipack_core::textures::repack::{self, FileJob, SourceCache};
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

/// What a picture is made from. All that decides its pixels is in here or in the files' [`Stamp`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Image {
    /// A file as it is.
    File(PathBuf),
    /// A file the texture repacking would write, made in memory.
    Output(Arc<FileJob>),
}

impl Image {
    /// Its file name (the whole path when it has none).
    pub fn label(&self) -> String {
        match self {
            Self::File(path) => file_label(path),
            Self::Output(job) => job.file_name.clone(),
        }
    }

    fn stamp(&self) -> Stamp {
        let one = |path: &Path| {
            let m = std::fs::metadata(path).ok()?;
            Some((m.len(), m.modified().ok()?))
        };
        match self {
            Self::File(path) => vec![one(path)],
            Self::Output(job) => job.sources.values().map(|p| one(p.as_ref())).collect(),
        }
    }

    fn render(&self, edge: u32, sources: &SourceCache) -> Result<Thumbnail, String> {
        match self {
            Self::File(path) => thumbnail_sized(path, edge),
            Self::Output(job) => repack::preview(job, edge, sources),
        }
    }

    /// Whether `other` is the same file written at another max size.
    fn only_resized(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Output(a), Self::Output(b)) => {
                a.max_size != b.max_size && a.layout == b.layout && a.sources == b.sources
            }
            _ => false,
        }
    }
}

impl From<&Path> for Image {
    fn from(path: &Path) -> Self {
        Self::File(path.to_path_buf())
    }
}

/// A texture as a view shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Texture {
    /// A file no material uses here, or not known to: as it is.
    File(PathBuf),
    /// A map a material uses, as each engine gets it.
    Used(Used),
}

/// The files a used map goes into; at least one platform has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    /// The source file the view lists.
    source: String,
    unity: Option<Arc<FileJob>>,
    resonite: Option<Arc<FileJob>>,
}

impl Used {
    /// `None` when no platform gets a file.
    pub fn new(
        source: &str,
        unity: Option<Arc<FileJob>>,
        resonite: Option<Arc<FileJob>>,
    ) -> Option<Self> {
        (unity.is_some() || resonite.is_some()).then(|| Self {
            source: source.to_owned(),
            unity,
            resonite,
        })
    }
}

impl Texture {
    /// The picture for `platform`, another platform's when it has none.
    pub fn image(&self, platform: Platform) -> Image {
        match self {
            Self::File(path) => Image::File(path.clone()),
            Self::Used(u) => {
                let (first, second) = match platform {
                    Platform::Unity => (&u.unity, &u.resonite),
                    Platform::Resonite => (&u.resonite, &u.unity),
                };
                let job = first.as_ref().or(second.as_ref());
                Image::Output(job.expect("one platform has a file").clone())
            }
        }
    }

    /// Whether Unity and Resonite get different files.
    pub fn differs(&self) -> bool {
        matches!(self, Self::Used(Used { unity: Some(u), resonite: Some(r), .. }) if u != r)
    }

    /// The source file, for screen readers.
    fn source(&self) -> String {
        match self {
            Self::File(path) => path.display().to_string(),
            Self::Used(u) => u.source.clone(),
        }
    }

    /// The names of the engines that get the picture shown for `platform` ("Unity, Resonite"); none for a file as
    /// it is.
    pub fn engines(&self, platform: Platform, i18n: &avipack_i18n::Localizer) -> Option<String> {
        let Self::Used(u) = self else {
            return None;
        };
        let shown = self.image(platform);
        let names: Vec<String> = [
            (Platform::Unity, &u.unity),
            (Platform::Resonite, &u.resonite),
        ]
        .into_iter()
        .filter(|(_, job)| matches!((job, &shown), (Some(j), Image::Output(s)) if j == s))
        .map(|(p, _)| i18n.tr(engine_key(p)))
        .collect();
        Some(names.join(", "))
    }

    /// "Made from" and the source files of the picture for `platform`, one per line; none for a file as it is.
    pub fn made_from(&self, platform: Platform, i18n: &avipack_i18n::Localizer) -> Option<String> {
        let Image::Output(job) = self.image(platform) else {
            return None;
        };
        let mut lines = vec![i18n.tr("thumbnail-made-from")];
        for path in job.sources.values() {
            if !lines.contains(path) {
                lines.push(path.clone());
            }
        }
        Some(lines.join("\n"))
    }
}

/// Fluent key of the engine's name.
pub fn engine_key(platform: Platform) -> &'static str {
    match platform {
        Platform::Unity => "texture-engine-unity",
        Platform::Resonite => "texture-engine-resonite",
    }
}

type Key = (Image, u32);

/// A picture to make: an image at a size, and which channels of it.
type Job = (Key, Channels);

/// Size and modification time of each file an image is made from, to notice a changed one.
type Stamp = Vec<Option<(u64, SystemTime)>>;

struct Entry {
    thumb: Thumb,
    /// Width and height of the whole image, once decoded.
    source: Option<[u32; 2]>,
    /// Whether the image has an alpha channel, once decoded.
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
    /// The sources of the output files being made; let go once nothing waits and the lightbox is closed.
    sources: SourceCache,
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
                sources: SourceCache::default(),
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
    /// The thumbnail of `image` at most `edge` pixels wide and high. Never blocks. While an output file is made again
    /// for another max size, its picture before that.
    pub fn get(&self, ctx: &egui::Context, image: &Image, edge: u32) -> Thumb {
        let mut inner = self.inner.lock().expect("thumbnail cache lock");
        self.take_finished(&mut inner, ctx);
        let key = (image.clone(), edge);
        if let Some(entry) = inner.entries.get_mut(&key) {
            if !entry.check {
                return entry.thumb.clone();
            }
            entry.check = false;
            if image.stamp() == entry.stamp {
                return entry.thumb.clone();
            }
            inner.entries.remove(&key);
        }
        let before = inner
            .entries
            .iter()
            .find(|((i, e), _)| *e == edge && i.only_resized(image))
            .map(|(_, entry)| entry.thumb.clone());
        self.enqueue(&mut inner, (key, Channels::Rgba));
        before.unwrap_or(Thumb::Loading)
    }

    /// The thumbnail of `image` if it was made before; asks for nothing.
    fn made(&self, image: &Image, edge: u32) -> Thumb {
        let inner = self.inner.lock().expect("thumbnail cache lock");
        let entry = inner.entries.get(&(image.clone(), edge));
        entry.map_or(Thumb::Loading, |e| e.thumb.clone())
    }

    /// Like [`Self::get`], for the lightbox: `channels` of `image`, whose shrunk pixels are kept until
    /// [`Self::close_view`]. While a switch is converted the picture before it stays.
    pub fn view(&self, ctx: &egui::Context, image: &Image, edge: u32, channels: Channels) -> Thumb {
        let key = (image.clone(), edge);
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
            return self.get(ctx, image, edge);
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
        let kept = std::mem::take(&mut *self.shared.kept.lock().expect("kept pixels lock"));
        if kept.key.is_some() {
            self.shared.sources.clear();
        }
    }

    /// Takes what the workers finished.
    fn take_finished(&self, inner: &mut Inner, ctx: &egui::Context) {
        inner.repaint.get_or_insert_with(|| ctx.clone());
        while let Ok(done) = inner.done.try_recv() {
            inner.queued.remove(&done.job);
            let (key, channels) = done.job;
            let name = format!("thumb:{}:{}:{channels:?}", key.0.label(), key.1);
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
            // The same file at its max size before is not asked for again.
            inner
                .entries
                .retain(|(i, e), _| *e != key.1 || !i.only_resized(&key.0));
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

    /// Width and height of `image` (an output file's: as written), known once any size of it was decoded.
    pub fn source_size(&self, image: &Image) -> Option<[u32; 2]> {
        let inner = self.inner.lock().expect("thumbnail cache lock");
        inner
            .entries
            .iter()
            .find(|((i, _), _)| i == image)
            .and_then(|(_, e)| e.source)
    }

    /// Whether `image` has an alpha channel, known once any size of it was decoded.
    pub fn has_alpha(&self, image: &Image) -> Option<bool> {
        let inner = self.inner.lock().expect("thumbnail cache lock");
        inner
            .entries
            .iter()
            .find(|((i, _), _)| i == image)
            .and_then(|(_, e)| e.alpha)
    }

    /// Check every cached thumbnail against its files again on its next request.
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

    /// The images asked for so far, made or not (for tests).
    #[cfg(test)]
    pub fn asked(&self) -> HashSet<Image> {
        let inner = self.inner.lock().unwrap();
        let made = inner.entries.keys().map(|(i, _)| i);
        let queued = inner.queued.iter().map(|((i, _), _)| i);
        made.chain(queued).cloned().collect()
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
        let stamp = key.0.stamp();
        let result = pixels(shared, key, &stamp).map(|t| Picture {
            image: channels.picture(&t),
            source: t.source,
            alpha: t.alpha,
        });
        // Kept while the lightbox is open: its other engine's file is made from the same sources.
        let idle = shared.queue.lock().is_ok_and(|q| q.jobs.is_empty())
            && shared.kept.lock().is_ok_and(|k| k.key.is_none());
        if idle {
            shared.sources.clear();
        }
        if sender.send(Done { job, stamp, result }).is_err() {
            return;
        }
        if let Some(ctx) = repaint {
            ctx.request_repaint();
        }
    }
}

/// The shrunk pixels of `key`: the ones kept for the lightbox while its files are unchanged, else made (and kept
/// when the lightbox shows them).
fn pixels(shared: &Shared, key: &Key, stamp: &Stamp) -> Result<Arc<Thumbnail>, String> {
    let kept = || shared.kept.lock().expect("kept pixels lock");
    {
        let kept = kept();
        if let Some((s, pixels)) = &kept.pixels
            && kept.key.as_ref() == Some(key)
            && s == stamp
        {
            return Ok(pixels.clone());
        }
    }
    let render = std::panic::AssertUnwindSafe(|| key.0.render(key.1, &shared.sources));
    let pixels = std::panic::catch_unwind(render)
        .unwrap_or_else(|_| Err("the decoder failed".to_owned()))
        .map(Arc::new)?;
    let mut kept = kept();
    if kept.key.as_ref() == Some(key) {
        kept.pixels = Some((stamp.clone(), pixels.clone()));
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
/// the error; for a [`Texture::Used`] the written file, its engines and size, and the source files. With both
/// platforms it shows Unity's.
pub fn show(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    texture: &Texture,
    size: f32,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
) -> egui::Response {
    show_sense(
        ui,
        thumbs,
        texture,
        size,
        palette,
        i18n,
        egui::Sense::hover(),
    )
}

/// [`show`] as a target: focusable and clickable. A left-click (or Enter / Space while focused) opens the lightbox
/// ([`open_lightbox`]) with `role()`, the translated role of the texture when it is known (asked only on a click);
/// a right-click is left to the caller (the texture menu).
pub fn show_target(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    texture: &Texture,
    size: f32,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
    role: impl FnOnce() -> Option<String>,
) -> egui::Response {
    let response = show_sense(
        ui,
        thumbs,
        texture,
        size,
        palette,
        i18n,
        egui::Sense::click(),
    );
    if response.clicked() {
        open_lightbox(
            ui.ctx(),
            Lightbox {
                texture: texture.clone(),
                platform: Platform::Unity,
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
    texture: &Texture,
    size: f32,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
    sense: egui::Sense,
) -> egui::Response {
    let edge = (size * ui.ctx().pixels_per_point()).round().max(1.0) as u32;
    let side = egui::vec2(size, size);
    let name = texture.source();
    let image = texture.image(Platform::Unity);
    let (rect, response) = ui.allocate_exact_size(side, sense);
    // a long list also draws rows far out of view, to measure them: those don't ask for their pictures
    let near = ui.clip_rect().expand(crate::widgets::ROWS_MARGIN);
    let thumb = if near.intersects(rect) {
        thumbs.get(ui.ctx(), &image, edge)
    } else {
        thumbs.made(&image, edge)
    };
    match thumb {
        Thumb::Ready(tex) => {
            checkerboard(ui.painter(), rect, palette.checker);
            egui::Image::new(&tex)
                .fit_to_exact_size(side)
                .paint_at(ui, rect);
            let label = name.clone();
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, label.clone()));
            response.on_hover_ui(|ui| {
                let sources = texture.made_from(Platform::Unity, i18n);
                if sources.is_some() {
                    let mut line = vec![image.label()];
                    line.extend(texture.engines(Platform::Unity, i18n));
                    line.extend(size_text(thumbs, &image, i18n));
                    ui.label(line.join(" · "));
                } else {
                    ui.label(name);
                }
                let max = crate::theme::metrics(ui.ctx()).texture_preview_size;
                preview(ui, thumbs, &image, egui::vec2(max, max), palette, i18n);
                if let Some(text) = sources {
                    ui.label(egui::RichText::new(text).color(palette.muted));
                }
            })
        }
        Thumb::Loading => {
            checkerboard(ui.painter(), rect, palette.checker);
            response.on_hover_hint(i18n.tr("thumbnail-loading"))
        }
        Thumb::Failed(e) => {
            let shown = match &image {
                Image::File(_) => name,
                Image::Output(_) => image.label(),
            };
            let text = failed_text(i18n, &shown, e);
            // A crossed-out box (drawn, so it needs no icon font).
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

/// "2048 × 2048 px": the whole image's size, once it is known.
pub fn size_text(
    thumbs: &Thumbnails,
    image: &Image,
    i18n: &avipack_i18n::Localizer,
) -> Option<String> {
    let [width, height] = thumbs.source_size(image)?;
    let mut args = avipack_i18n::FluentArgs::new();
    args.set("width", width);
    args.set("height", height);
    Some(i18n.tr_args("thumbnail-size", &args))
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

/// `image` as large as fits in `max` (aspect kept; a small image is enlarged), on a checkerboard; decoded
/// off the UI thread at a size of its own ([`preview_edge`]), the checkerboard while it loads, the error when the
/// file can't be read. Labelled `thumbnail-preview` for screen readers.
pub fn preview(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    image: &Image,
    max: egui::Vec2,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let get = |edge| thumbs.get(&ctx, image, edge);
    preview_of(ui, thumbs, image, max, palette, i18n, get)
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
    let image = &texture.image();
    let get = |edge| thumbs.view(&ctx, image, edge, texture.channels);
    preview_of(ui, thumbs, image, max, palette, i18n, get)
}

/// [`preview`] of the picture `get` gives for a decode size.
fn preview_of(
    ui: &mut egui::Ui,
    thumbs: &Thumbnails,
    image: &Image,
    max: egui::Vec2,
    palette: &crate::theme::Palette,
    i18n: &avipack_i18n::Localizer,
    get: impl FnOnce(u32) -> Thumb,
) -> egui::Response {
    let max = max.max(egui::vec2(1.0, 1.0));
    let edge = preview_edge(max.max_elem() * ui.ctx().pixels_per_point());
    let name = image.label();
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
            let size = match thumbs.source_size(image) {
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
fn file_label(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The texture the lightbox shows, for which platform (when they [differ](Texture::differs)), its translated role when
/// known, and the channels picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lightbox {
    pub texture: Texture,
    pub platform: Platform,
    pub role: Option<String>,
    pub channels: Channels,
}

impl Lightbox {
    pub fn image(&self) -> Image {
        self.texture.image(self.platform)
    }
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
            match t.get(ctx, &path.into(), 16) {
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
        assert!(matches!(
            t.get(&ctx, &png.as_path().into(), 16),
            Thumb::Loading
        ));
        let Thumb::Ready(tex) = wait(&t, &ctx, &png) else {
            panic!("not decoded");
        };
        assert_eq!(tex.size(), [2, 1]);
        // Cached: the same texture without another decode.
        let Thumb::Ready(again) = t.get(&ctx, &png.as_path().into(), 16) else {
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
                let thumb = t.view(&ctx, &png.as_path().into(), 16, channels);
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

    /// Task 156: an output file follows its max size (its old picture until then, which is let go) and its sources.
    #[test]
    fn outputs_are_made_again_when_their_size_or_a_source_changes() {
        use avipack_core::derived::TextureRole;
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("a.png");
        let save = |red: u8| {
            image::RgbImage::from_fn(64, 64, |x, _| image::Rgb([red, x as u8, 0]))
                .save(&png)
                .unwrap()
        };
        save(10);
        let output = |max_size| {
            Image::Output(Arc::new(FileJob {
                file_name: "A_BaseColor.png".into(),
                layout: repack::Layout::BaseColor,
                sources: [(TextureRole::BaseColor, png.display().to_string())].into(),
                material: "A".into(),
                max_size,
            }))
        };
        let ctx = egui::Context::default();
        let t = Thumbnails::default();
        let size = |thumb: Thumb| match thumb {
            Thumb::Ready(tex) => tex.size(),
            Thumb::Loading => [0, 0],
            Thumb::Failed(e) => panic!("{e}"),
        };
        let wait_for = |image: &Image, wanted: [usize; 2]| {
            let start = Instant::now();
            while size(t.get(&ctx, image, 64)) != wanted {
                assert!(
                    start.elapsed() < Duration::from_secs(10),
                    "never {wanted:?}"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let (large, small) = (output(2048), output(32));
        assert_eq!(size(t.get(&ctx, &large, 64)), [0, 0], "never blocks");
        wait_for(&large, [64, 64]);
        assert_eq!(size(t.get(&ctx, &small, 64)), [64, 64], "the old picture");
        wait_for(&small, [32, 32]);
        assert_eq!(t.source_size(&small), Some([32, 32]));
        assert_eq!(t.finished(), 1);
        // the decoded source is let go with the last job
        let start = Instant::now();
        while !t.shared.sources.is_empty() {
            assert!(start.elapsed() < Duration::from_secs(10), "sources kept");
            std::thread::sleep(Duration::from_millis(5));
        }

        std::thread::sleep(Duration::from_millis(20));
        save(200);
        t.invalidate();
        assert_eq!(size(t.get(&ctx, &small, 64)), [0, 0], "made again");
        wait_for(&small, [32, 32]);
    }

    /// A 2 x 1 RGBA PNG.
    fn write_png(path: &Path) {
        image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255])
            .unwrap()
            .save(path)
            .unwrap();
    }
}
