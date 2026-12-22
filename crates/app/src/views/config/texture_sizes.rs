//! The "Texture size / format" section of the Textures page (tasks 080, 129; doc/ui/textures.md): the max size and
//! compression for all (and the crunch option), then a table of the textures the avatar uses (the files the
//! repacking writes, [`avipack_core::textures::size::used`]) with each one's source size, max size, the size it is
//! written at, its compression with the concrete format each platform uses in parentheses, and its memory in
//! VRChat. Rows are selected with their checkbox (or all at once) and the selection's size and compression set
//! together; a row's "For all" goes back to the value for all. The totals follow every edit, and so does everything
//! else that reads the config (repacking, the performance estimate, Statistics, the previews).

use crate::widgets::HintExt as _;
use std::collections::BTreeSet;

use avipack_core::config::{AvatarConfig, Platform, TextureOutput, TextureQuality};
use avipack_core::textures::repack::{self, Plan};
use avipack_core::textures::size::{self, Gpu, UsedTexture};
use eframe::egui::{self, RichText};

use super::{Ctx, seg_choice, sort};
use crate::widgets::{self, Dropdown, MenuEntry, Rows, Section, SegItem};

/// The sizes offered as joined buttons for all textures.
const COMMON_SIZES: [u32; 4] = [512, 1024, 2048, 4096];

/// The compression intents with their Fluent keys (task 129).
const QUALITIES: [(TextureQuality, &str); 7] = [
    (TextureQuality::Auto, "texture-quality-auto"),
    (TextureQuality::Small, "texture-quality-small"),
    (TextureQuality::Balanced, "texture-quality-balanced"),
    (TextureQuality::HighQuality, "texture-quality-high"),
    (TextureQuality::Uncompressed, "texture-quality-uncompressed"),
    (
        TextureQuality::CompressedAsBefore,
        "texture-quality-compressed-as-before",
    ),
    (
        TextureQuality::HighQualityAsBefore,
        "texture-quality-high-as-before",
    ),
];

/// What a row's (or the selection's) size / format dropdown sets: a value of its own, or back to the value for all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick<T> {
    All,
    Own(T),
}

impl<T> Pick<T> {
    fn own(self) -> Option<T> {
        match self {
            Pick::All => None,
            Pick::Own(v) => Some(v),
        }
    }
}

/// View-local state: the selected rows (by file name) and the plan the table is made from.
#[derive(Default)]
pub struct State {
    selected: BTreeSet<String>,
    plan: Option<(u64, AvatarConfig, Plan)>,
}

/// Memory as VRChat shows it: MB with two decimals, `≈` before it (an estimate, as on Statistics).
pub fn megabytes(bytes: u64) -> String {
    format!("≈{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn dims((w, h): (u32, u32)) -> String {
    if w == 0 || h == 0 {
        "-".to_owned()
    } else {
        format!("{w} × {h}")
    }
}

fn quality_key(q: TextureQuality) -> &'static str {
    QUALITIES
        .iter()
        .find(|(x, _)| *x == q)
        .map_or("texture-quality-auto", |(_, k)| k)
}

/// The intents offered: the five picks, and the legacy ones while some texture uses them.
fn offered(out: &TextureOutput) -> Vec<(TextureQuality, &'static str)> {
    QUALITIES
        .iter()
        .copied()
        .filter(|(q, _)| !q.is_legacy() || out.has_legacy())
        .collect()
}

/// A format's name with "crunched" when it is.
fn crunched(c: &Ctx, name: String, crunched: bool) -> String {
    if crunched {
        c.tr_args("texture-format-crunched", &[("format", name)])
    } else {
        name
    }
}

/// The concrete compression of `q` for a texture of `row`'s use, on the platforms that use it: one name when they
/// agree ("DXT1 / BC1"), else both ("Unity BC4 · Resonite BC1"); a texture of one platform shows only its format.
pub fn concrete(c: &Ctx, q: TextureQuality, crunch: bool, row: &UsedTexture) -> String {
    let unity = row
        .platforms
        .contains(&Platform::Unity)
        .then(|| size::unity_format(q, crunch, row.usage));
    let resonite = row
        .platforms
        .contains(&Platform::Resonite)
        .then(|| size::resonite_format(q, crunch, row.usage));
    // Resonite's uncompressed textures keep the crunch flag; it does nothing there
    let res = resonite.map(|r| (r.gpu, r.crunched && !r.uncompressed));
    let unity_name = unity.map(|u| crunched(c, u.gpu.unity_name().to_owned(), u.crunched));
    let resonite_name = res.map(|(gpu, cr)| match gpu {
        Some(g) => crunched(c, g.resonite_name().to_owned(), cr),
        None => c.tr("texture-format-resonite-automatic"),
    });
    match (unity, res, unity_name, resonite_name) {
        (Some(u), Some((Some(g), cr)), _, _) if u.gpu == g && u.crunched == cr => {
            crunched(c, Gpu::name(g), cr)
        }
        (_, _, Some(u), Some(r)) => {
            c.tr_args("texture-format-platforms", &[("unity", u), ("resonite", r)])
        }
        (_, _, Some(n), None) | (_, _, None, Some(n)) => n,
        (_, _, None, None) => String::new(),
    }
}

/// "Auto (DXT1 / BC1)": the intent with the concrete compression for `row`.
fn with_format(c: &Ctx, q: TextureQuality, crunch: bool, row: &UsedTexture) -> String {
    c.tr_args(
        "texture-format-with",
        &[
            ("name", c.tr(quality_key(q))),
            ("format", concrete(c, q, crunch, row)),
        ],
    )
}

impl State {
    /// The textures the avatar uses, made again when the derived data or the config change.
    fn rows(&mut self, c: &Ctx, config: &AvatarConfig) -> Vec<UsedTexture> {
        let Some(d) = c.derived else {
            return Vec::new();
        };
        let fresh = self
            .plan
            .as_ref()
            .is_some_and(|(r, cfg, _)| *r == c.revision && cfg == config);
        if !fresh {
            self.plan = Some((c.revision, config.clone(), repack::plan(d, config)));
        }
        let plan = &self.plan.as_ref().expect("made above").2;
        size::used(d, config, plan)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        let all_rows = self.rows(c, config);
        // a texture only materials of meshes that are Off use is not listed (task 072)
        let rows: Vec<&UsedTexture> = all_rows
            .iter()
            .filter(|r| !r.materials.iter().all(|m| c.material_off(m)))
            .collect();
        let hidden = all_rows.len() - rows.len();
        self.selected
            .retain(|f| rows.iter().any(|r| r.file_name == *f));
        let formats = offered(&config.textures.output);
        Section::new(c.tr("config-texture-sizes"))
            .icon(crate::widgets::Icon::Image)
            .tip(c.tr("config-texture-sizes-hint"))
            .show(ui, |ui| {
                let out = &mut config.textures.output;
                egui::Grid::new("for-all")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        c.label(ui, "config-max-size-all")
                            .on_hover_hint(c.tr("config-max-size-hint"));
                        size_choice(ui, c, &mut out.max_size);
                        ui.end_row();
                        c.label(ui, "config-format-all")
                            .on_hover_hint(c.tr("config-format-hint"));
                        ui.horizontal(|ui| {
                            seg_choice(ui, c, &mut out.compression, &formats);
                            widgets::tip(ui, c.tr("config-format-hint"));
                        });
                        ui.end_row();
                        ui.label("");
                        ui.horizontal(|ui| {
                            widgets::checkbox(ui, &mut out.crunch, c.tr("config-texture-crunch"));
                            widgets::tip(ui, c.tr("config-texture-crunch-hint"));
                        });
                        ui.end_row();
                    });
                c.gap(ui);
                if rows.is_empty() {
                    c.muted(ui, c.tr("config-texture-sizes-none"));
                } else {
                    self.selection_bar(ui, c, config, &rows, &formats);
                    self.table(ui, c, config, &rows, &formats);
                    totals(ui, c, &rows);
                }
                c.hidden_note(ui, hidden);
            });
    }

    /// "n selected", then the size and format to give them all, "For all" for both, and clearing the selection.
    fn selection_bar(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        rows: &[&UsedTexture],
        formats: &[(TextureQuality, &str)],
    ) {
        let out = &mut config.textures.output;
        ui.horizontal_wrapped(|ui| {
            let mut all =
                !rows.is_empty() && rows.iter().all(|r| self.selected.contains(&r.file_name));
            if widgets::checkbox(ui, &mut all, c.tr("config-texture-select-all")).changed() {
                if all {
                    self.selected = rows.iter().map(|r| r.file_name.clone()).collect();
                } else {
                    self.selected.clear();
                }
            }
            let n = self.selected.len();
            if n == 0 {
                return;
            }
            c.muted(ui, c.tr_count("config-texture-selected", n));
            let files: Vec<String> = self.selected.iter().cloned().collect();
            let mut size_pick: Option<Pick<u32>> = None;
            let mut entries = vec![MenuEntry::item(
                Some(Pick::All),
                c.tr_args("config-texture-for-all", &[("value", px(c, out.max_size))]),
            )];
            entries.extend(
                size::SIZES
                    .iter()
                    .map(|s| MenuEntry::item(Some(Pick::Own(*s)), px(c, *s))),
            );
            if Dropdown::new("selected-size", c.tr("config-texture-set-size"))
                .width(150.0)
                .show(ui, &mut size_pick, &entries)
                && let Some(p) = size_pick
            {
                size::set_max_size(out, files.iter().map(String::as_str), p.own());
            }
            let mut format_pick: Option<Pick<TextureQuality>> = None;
            let mut entries = vec![MenuEntry::item(
                Some(Pick::All),
                c.tr_args(
                    "config-texture-for-all",
                    &[("value", c.tr(quality_key(out.compression)))],
                ),
            )];
            entries.extend(
                formats
                    .iter()
                    .map(|(f, k)| MenuEntry::item(Some(Pick::Own(*f)), c.tr(k))),
            );
            if Dropdown::new("selected-format", c.tr("config-texture-set-format"))
                .width(150.0)
                .show(ui, &mut format_pick, &entries)
                && let Some(p) = format_pick
            {
                size::set_quality(out, files.iter().map(String::as_str), p.own());
            }
            if widgets::link(ui, true, c.tr("config-texture-clear-selection")).clicked() {
                self.selected.clear();
            }
        });
    }

    fn table(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        rows: &[&UsedTexture],
        formats: &[(TextureQuality, &str)],
    ) {
        let out = &mut config.textures.output;
        // the result sizes are centred in their column: as wide as its widest text
        let output_title = RichText::new(c.tr("config-texture-output-size")).color(c.palette.muted);
        let output_width = rows
            .iter()
            .map(|r| text_width(ui, dims(r.output_size)))
            .fold(text_width(ui, output_title.text().to_owned()), f32::max);
        egui::Grid::new("texture-sizes")
            .spacing(c.metrics.grid_spacing)
            .show(ui, |ui| {
                // sorted by a click on a header (task 098); not the size and format columns, which are edited here
                const TABLE: &str = "texture-sizes";
                ui.label("");
                sort::header(ui, c, TABLE, 0, "config-texture");
                sort::header(ui, c, TABLE, 1, "config-texture-used-by");
                sort::header(ui, c, TABLE, 2, "config-texture-source-size");
                c.label(ui, "config-texture-max-size");
                centred(ui, output_width, output_title.clone());
                c.label(ui, "config-texture-format");
                if c.unity() {
                    sort::header(ui, c, TABLE, 3, "config-texture-memory")
                        .on_hover_hint(c.tr("config-texture-memory-hint"));
                }
                ui.end_row();
                let mut rows = rows.to_vec();
                sort::apply(sort::get(ui.ctx(), TABLE), &mut rows, |r, col| match col {
                    0 => sort::Key::Text(r.file_name.clone()),
                    1 => sort::Key::Text(r.materials.join(", ")),
                    2 => sort::Key::Num(f64::from(r.source_size.0) * f64::from(r.source_size.1)),
                    _ => sort::Key::Num(r.vram.map_or(-1.0, |v| v as f64)),
                });
                let columns = 7 + usize::from(c.unity());
                let mut list = Rows::grid(ui, "size-rows", c.version, rows.len(), columns);
                for r in rows {
                    let name = &r.file_name;
                    list.row(ui, name, |ui| {
                        ui.horizontal(|ui| {
                            // unlabelled, so a drag paints the column; the name is there for screen readers
                            let mut on = self.selected.contains(name);
                            let check = ui
                                .push_id((name, "select"), |ui| widgets::checkbox(ui, &mut on, ""))
                                .inner;
                            ui.ctx()
                                .accesskit_node_builder(check.id, |b| b.set_label(name.clone()));
                            if check.changed() {
                                if on {
                                    self.selected.insert(name.clone());
                                } else {
                                    self.selected.remove(name);
                                }
                            }
                            if let Some(source) = r.sources.first() {
                                c.thumbnail_target(ui, source);
                            }
                        });
                        // the whole name on one line (a grid cell would wrap it to last frame's width)
                        ui.add(egui::Label::new(name).extend());
                        ui.label(r.materials.join(", "));
                        ui.label(dims(r.source_size));
                        ui.push_id((name, "size"), |ui| {
                            let mut pick = if r.own_size {
                                Pick::Own(r.max_size)
                            } else {
                                Pick::All
                            };
                            let all = c.tr_args(
                                "config-texture-for-all",
                                &[("value", px(c, size::round(out.max_size)))],
                            );
                            let mut entries = vec![MenuEntry::item(Pick::All, all.clone())];
                            entries.extend(
                                size::SIZES
                                    .iter()
                                    .map(|s| MenuEntry::item(Pick::Own(*s), px(c, *s))),
                            );
                            let shown = match pick {
                                Pick::All => all,
                                Pick::Own(s) => px(c, s),
                            };
                            if Dropdown::new("size", shown)
                                .width(140.0)
                                .show(ui, &mut pick, &entries)
                            {
                                size::set_max_size(out, [name.as_str()], pick.own());
                            }
                        });
                        let scaled = r.output_size != r.source_size;
                        let text = RichText::new(dims(r.output_size));
                        let text = if scaled {
                            text.color(c.palette.accent)
                        } else {
                            text
                        };
                        centred(ui, output_width, text);
                        ui.push_id((name, "format"), |ui| {
                            let mut pick = if r.own_quality {
                                Pick::Own(r.quality)
                            } else {
                                Pick::All
                            };
                            let all = c.tr_args(
                                "config-texture-format-for-all",
                                &[("value", with_format(c, out.compression, out.crunch, r))],
                            );
                            let mut entries = vec![MenuEntry::item(Pick::All, all.clone())];
                            entries.extend(formats.iter().map(|(q, _)| {
                                MenuEntry::item(Pick::Own(*q), with_format(c, *q, out.crunch, r))
                            }));
                            let shown = match pick {
                                Pick::All => all,
                                Pick::Own(q) => with_format(c, q, out.crunch, r),
                            };
                            if Dropdown::new("format", shown)
                                .width(260.0)
                                .show(ui, &mut pick, &entries)
                            {
                                size::set_quality(out, [name.as_str()], pick.own());
                            }
                        });
                        if c.unity() {
                            ui.label(r.vram.map_or_else(|| "-".to_owned(), megabytes));
                        }
                    });
                }
                list.end(ui);
            });
    }
}

/// Width of `text` on one line.
fn text_width(ui: &egui::Ui, text: String) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter()
        .layout_no_wrap(text, font, egui::Color32::PLACEHOLDER)
        .size()
        .x
}

/// A grid cell with `text` centred in a column `width` wide.
fn centred(ui: &mut egui::Ui, width: f32, text: RichText) {
    let pad = (width - text_width(ui, text.text().to_owned())) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(pad.max(0.0));
        ui.add(egui::Label::new(text).extend());
    });
}

/// "n textures · ≈x MB in VRChat (PC)" under the table.
fn totals(ui: &mut egui::Ui, c: &Ctx, rows: &[&UsedTexture]) {
    let count = c.tr_count("config-texture-count", rows.len());
    let text = if c.unity() {
        let bytes: u64 = rows.iter().filter_map(|r| r.vram).sum();
        c.tr_args(
            "config-texture-totals",
            &[("count", count), ("memory", megabytes(bytes))],
        )
    } else {
        count
    };
    c.muted(ui, text);
}

fn px(c: &Ctx, size: u32) -> String {
    c.tr_args("config-size", &[("size", size.to_string())])
}

/// The max size for all: the common sizes as joined choices, every size in a dropdown.
fn size_choice(ui: &mut egui::Ui, c: &Ctx, size: &mut u32) {
    ui.horizontal(|ui| {
        let items: Vec<SegItem<u32>> = COMMON_SIZES
            .iter()
            .map(|s| SegItem::new(*s, s.to_string()))
            .collect();
        widgets::seg(ui, size, &items);
        let entries: Vec<MenuEntry<u32>> = size::SIZES
            .iter()
            .map(|s| MenuEntry::item(*s, px(c, *s)))
            .collect();
        Dropdown::new("size-all", px(c, *size))
            .width(100.0)
            .show(ui, size, &entries);
        widgets::tip(ui, c.tr("config-max-size-hint"));
    });
}
