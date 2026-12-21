//! The "Texture size / format" section of the Textures page (task 080; doc/ui/textures.md, textures): the max size and format
//! for all, then a table of the textures the avatar uses (the files the repacking writes,
//! [`avipack_core::textures::size::used`]) with each one's source size, max size, the size it is written at, its
//! format and its memory in VRChat. Rows are selected with their checkbox (or all at once) and the selection's size
//! and format set together; a row's "For all" goes back to the value for all. The totals follow every edit, and so
//! does everything else that reads the config (repacking, the performance estimate, Statistics, the previews).

use std::collections::BTreeSet;

use avipack_core::config::{AvatarConfig, TextureFormat};
use avipack_core::textures::repack::{self, Plan};
use avipack_core::textures::size::{self, UsedTexture};
use eframe::egui::{self, RichText};

use super::{Ctx, seg_choice, sort};
use crate::widgets::{self, Dropdown, MenuEntry, Section, SegItem};

/// The sizes offered as joined buttons for all textures.
const COMMON_SIZES: [u32; 4] = [512, 1024, 2048, 4096];

/// The formats with their Fluent keys.
const FORMATS: [(TextureFormat, &str); 3] = [
    (TextureFormat::Compressed, "texture-format-compressed"),
    (TextureFormat::HighQuality, "texture-format-high-quality"),
    (TextureFormat::Uncompressed, "texture-format-uncompressed"),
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

fn format_key(f: TextureFormat) -> &'static str {
    FORMATS
        .iter()
        .find(|(x, _)| *x == f)
        .map_or("texture-format-compressed", |(_, k)| k)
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
        let formats: Vec<(TextureFormat, &str)> = FORMATS
            .iter()
            .copied()
            .filter(|(f, _)| c.unity() || *f != TextureFormat::HighQuality)
            .collect();
        Section::new(c.tr("config-texture-sizes"))
            .icon(crate::widgets::Icon::Image)
            .tip(c.tr("config-texture-sizes-hint"))
            .show(ui, |ui| {
                let out = &mut config.textures.output;
                egui::Grid::new("for-all")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        c.label(ui, "config-max-size-all")
                            .on_hover_text(c.tr("config-max-size-hint"));
                        size_choice(ui, c, &mut out.max_size);
                        ui.end_row();
                        c.label(ui, "config-format-all")
                            .on_hover_text(c.tr("config-format-hint"));
                        ui.horizontal(|ui| {
                            // a Resonite-only project has no high quality: it shows as compressed
                            let mut f = if c.unity() {
                                out.format
                            } else {
                                out.format.on(avipack_core::config::Platform::Resonite)
                            };
                            if seg_choice(ui, c, &mut f, &formats) {
                                out.format = f;
                            }
                            widgets::tip(ui, c.tr("config-format-hint"));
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
        formats: &[(TextureFormat, &str)],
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
                c.muted(ui, c.tr("config-texture-select-hint"));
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
            let mut format_pick: Option<Pick<TextureFormat>> = None;
            let mut entries = vec![MenuEntry::item(
                Some(Pick::All),
                c.tr_args(
                    "config-texture-for-all",
                    &[("value", c.tr(format_key(out.format)))],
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
                size::set_format(out, files.iter().map(String::as_str), p.own());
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
        formats: &[(TextureFormat, &str)],
    ) {
        let out = &mut config.textures.output;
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
                c.label(ui, "config-texture-output-size");
                c.label(ui, "config-texture-format");
                if c.unity() {
                    sort::header(ui, c, TABLE, 3, "config-texture-memory")
                        .on_hover_text(c.tr("config-texture-memory-hint"));
                }
                ui.end_row();
                let mut rows = rows.to_vec();
                sort::apply(sort::get(ui.ctx(), TABLE), &mut rows, |r, col| match col {
                    0 => sort::Key::Text(r.file_name.clone()),
                    1 => sort::Key::Text(r.materials.join(", ")),
                    2 => sort::Key::Num(f64::from(r.source_size.0) * f64::from(r.source_size.1)),
                    _ => sort::Key::Num(r.vram.map_or(-1.0, |v| v as f64)),
                });
                for r in rows {
                    let name = &r.file_name;
                    match r.sources.first() {
                        Some(source) => {
                            crate::thumbnails::show(
                                ui,
                                c.thumbs,
                                std::path::Path::new(source),
                                c.metrics.small_thumbnail_size,
                                &c.palette,
                                c.i18n,
                            );
                        }
                        None => {
                            ui.label("");
                        }
                    }
                    // the whole name on one line (a grid cell would wrap it to last frame's width)
                    let text_width = ui
                        .painter()
                        .layout_no_wrap(
                            name.clone(),
                            egui::TextStyle::Body.resolve(ui.style()),
                            egui::Color32::PLACEHOLDER,
                        )
                        .size()
                        .x;
                    ui.scope(|ui| {
                        ui.set_min_width(text_width + c.metrics.checkbox_size + 8.0);
                        let mut on = self.selected.contains(name);
                        if widgets::checkbox(ui, &mut on, name).changed() {
                            if on {
                                self.selected.insert(name.clone());
                            } else {
                                self.selected.remove(name);
                            }
                        }
                    });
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
                    ui.label(if scaled {
                        text.color(c.palette.accent)
                    } else {
                        text
                    });
                    ui.push_id((name, "format"), |ui| {
                        let mut pick = if r.own_format {
                            Pick::Own(r.format)
                        } else {
                            Pick::All
                        };
                        let all = c.tr_args(
                            "config-texture-for-all",
                            &[("value", c.tr(format_key(out.format)))],
                        );
                        let mut entries = vec![MenuEntry::item(Pick::All, all.clone())];
                        entries.extend(
                            formats
                                .iter()
                                .map(|(f, k)| MenuEntry::item(Pick::Own(*f), c.tr(k))),
                        );
                        let shown = match pick {
                            Pick::All => all,
                            Pick::Own(f) => c.tr(format_key(f)),
                        };
                        if Dropdown::new("format", shown)
                            .width(170.0)
                            .show(ui, &mut pick, &entries)
                        {
                            size::set_format(out, [name.as_str()], pick.own());
                        }
                    });
                    if c.unity() {
                        ui.label(r.vram.map_or_else(|| "-".to_owned(), megabytes));
                    }
                    ui.end_row();
                }
            });
    }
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
