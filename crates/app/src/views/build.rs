use std::path::PathBuf;

use avipack_core::config::AvatarConfig;
use avipack_core::derived::Severity;
use avipack_core::generate::{Output, OutputKind};
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::{View, file_dialog, open_folder};
use crate::state::AppState;
use crate::theme::{self, Palette};
use crate::widgets::{self, Section};

/// The Build tab (doc/ui/statistics_build.md, task 026): the output folder, the files a build writes (the ones already there
/// marked), "Build packages", and the last build's result (files, sizes, warnings).
#[derive(Default)]
pub struct Build {
    /// The planned files and which of them exist, for the revision, config and folder they were made for.
    files: Option<(Key, Vec<(Output, bool)>)>,
}

#[derive(PartialEq)]
struct Key {
    revision: u64,
    config: AvatarConfig,
    dir: Option<PathBuf>,
    building: bool,
}

/// Fluent key of a file's kind.
fn kind_key(k: &OutputKind) -> &'static str {
    match k {
        OutputKind::UnityPackage => "build-kind-unity",
        OutputKind::ResonitePackage { variant: None } => "build-kind-resonite",
        OutputKind::ResonitePackage { variant: Some(_) } => "build-kind-resonite-variant",
        OutputKind::Model => "build-kind-model",
        OutputKind::Texture => "build-kind-texture",
    }
}

/// A size in bytes as shown: KB below one MB, else MB.
pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// A moment as shown: the local date and time to the minute, `2026-12-01` and `14:05` (the Fluent string puts
/// them together).
pub fn local_date_time(t: std::time::SystemTime) -> (String, String) {
    match jiff::Timestamp::try_from(t) {
        Ok(ts) => {
            let z = ts.to_zoned(jiff::tz::TimeZone::system());
            (
                z.strftime("%Y-%m-%d").to_string(),
                z.strftime("%H:%M").to_string(),
            )
        }
        Err(_) => (String::new(), String::new()),
    }
}

impl Build {
    fn files(&mut self, state: &AppState, config: &AvatarConfig) -> &[(Output, bool)] {
        let dir = state.output_dir();
        let key = Key {
            revision: state.revision,
            config: config.clone(),
            dir: dir.clone(),
            building: state.job.is_some(),
        };
        if self.files.as_ref().is_none_or(|(k, _)| *k != key) {
            let files = state
                .build_outputs()
                .into_iter()
                .map(|o| {
                    let exists = dir.as_ref().is_some_and(|d| d.join(&o.path).exists());
                    (o, exists)
                })
                .collect();
            self.files = Some((key, files));
        }
        &self.files.as_ref().expect("made above").1
    }
}

impl View for Build {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        let p = theme::palette(ui);
        let gap = theme::metrics(ui.ctx()).section_gap;
        let Some(config) = open.config.clone() else {
            super::not_read(ui, state);
            return;
        };
        let folder = state.output_dir();
        let mut picked = None;
        {
            let tr = |k: &str| state.i18n.tr(k);
            Section::new(tr("build-output"))
                .icon(crate::widgets::Icon::Folder)
                .tip(tr("build-output-hint"))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(tr("build-folder")).color(p.muted));
                        match &folder {
                            Some(f) => ui.label(f.display().to_string()),
                            None => ui.label(RichText::new(tr("build-folder-none")).color(p.muted)),
                        };
                        if ui
                            .add_enabled_ui(state.job.is_none(), |ui| {
                                widgets::button_icon(ui, widgets::Icon::Folder, tr("build-choose"))
                            })
                            .inner
                            .clicked()
                        {
                            let mut d = file_dialog(state);
                            if let Some(f) = folder.as_ref().filter(|f| f.is_dir()) {
                                d = d.set_directory(f);
                            }
                            picked = d.pick_folder();
                        }
                        if let Some(f) = folder.as_ref().filter(|f| f.is_dir())
                            && widgets::button_icon(
                                ui,
                                widgets::Icon::Folder,
                                tr("build-open-folder"),
                            )
                            .clicked()
                        {
                            open_folder(f);
                        }
                    });
                });
        }
        if let Some(dir) = picked {
            state.set_output_dir(dir);
        }
        ui.add_space(gap);

        let files = self.files(state, &config).to_vec();
        let tr = |k: &str| state.i18n.tr(k);
        Section::new(tr("build-files"))
            .icon(crate::widgets::Icon::Package)
            .show(ui, |ui| {
                files_list(ui, state, &p, &files);
            });
        ui.add_space(gap);

        let open = state.project.as_ref().expect("checked above");
        let why_not = if state.job.is_some() {
            Some("build-busy")
        } else if open.needs_derive {
            Some("build-needs-derive")
        } else if folder.is_none() {
            Some("build-no-folder")
        } else if let Some(k) = state.output_conflict() {
            Some(k)
        } else if !state.can_build() {
            Some("build-not-ready")
        } else {
            None
        };
        // not read, or changed since: the button that reads them is right there
        let needs_read = open.needs_derive || open.derived.is_none();
        let read = super::ReadFiles::of(state);
        let mut build = false;
        let mut read_clicked = false;
        ui.horizontal(|ui| {
            let r = widgets::primary_icon(
                ui,
                why_not.is_none(),
                widgets::Icon::Package,
                tr("build-run"),
            );
            build = r.clicked();
            if let Some(k) = why_not {
                ui.label(RichText::new(tr(k)).color(p.muted));
                if needs_read && matches!(k, "build-needs-derive" | "build-not-ready") {
                    read_clicked = super::read_files_button(ui, &state.i18n, read);
                }
            }
        });
        if build {
            state.request_build(Some(ui.ctx().clone()));
        } else if read_clicked {
            state.start_derive(Some(ui.ctx().clone()));
        }

        if let Some(r) = state.project.as_ref().and_then(|o| o.last_build.clone()) {
            ui.add_space(gap);
            result(ui, state, &p, &r);
        }
    }
}

/// The planned files: packages one per line, loose textures as one line with their count.
fn files_list(ui: &mut egui::Ui, state: &AppState, p: &Palette, files: &[(Output, bool)]) {
    let tr = |k: &str| state.i18n.tr(k);
    let m = theme::metrics(ui.ctx());
    if files.is_empty() {
        ui.label(RichText::new(tr("build-no-files")).color(p.muted));
        return;
    }
    egui::Grid::new("build-files")
        .spacing(m.grid_spacing)
        .show(ui, |ui| {
            let mut textures = (0, 0);
            for (o, exists) in files {
                if o.kind == OutputKind::Texture {
                    textures.0 += 1;
                    textures.1 += usize::from(*exists);
                    continue;
                }
                ui.label(o.path.display().to_string());
                kind_cell(ui, state, p, &o.kind);
                exists_cell(ui, state, p, *exists);
                ui.end_row();
            }
            if textures.0 > 0 {
                let mut args = FluentArgs::new();
                args.set("count", textures.0);
                ui.label(format!(
                    "{}/ · {}",
                    avipack_core::generate::LOOSE_TEXTURES_FOLDER,
                    state.i18n.tr_args("build-textures-count", &args)
                ));
                ui.label(RichText::new(tr("build-kind-texture")).color(p.muted));
                exists_cell(ui, state, p, textures.1 > 0);
                ui.end_row();
            }
        });
}

fn kind_cell(ui: &mut egui::Ui, state: &AppState, p: &Palette, kind: &OutputKind) {
    let text = match kind {
        OutputKind::ResonitePackage {
            variant: Some(name),
        } => {
            let mut args = FluentArgs::new();
            args.set("variant", name.clone());
            state.i18n.tr_args(kind_key(kind), &args)
        }
        k => state.i18n.tr(kind_key(k)),
    };
    ui.label(RichText::new(text).color(p.muted));
}

fn exists_cell(ui: &mut egui::Ui, state: &AppState, p: &Palette, exists: bool) {
    if exists {
        ui.label(RichText::new(state.i18n.tr("build-exists")).color(p.warning))
            .on_hover_text(state.i18n.tr("build-exists-hint"));
    } else {
        ui.label("");
    }
}

/// The last build: where, every file with its size, and its warnings.
fn result(ui: &mut egui::Ui, state: &AppState, p: &Palette, r: &crate::generate::GenerateResult) {
    let tr = |k: &str| state.i18n.tr(k);
    let m = theme::metrics(ui.ctx());
    let total: u64 = r.files.iter().map(|f| f.size).sum();
    let mut args = FluentArgs::new();
    args.set("count", r.files.len());
    args.set("size", size_text(total));
    let (date, time) = local_date_time(r.finished);
    let mut when = FluentArgs::new();
    when.set("date", date);
    when.set("time", time);
    Section::new(state.i18n.tr_args("build-result", &when))
        .icon(crate::widgets::Icon::Check)
        .note(RichText::new(state.i18n.tr_args("build-result-summary", &args)).color(p.success))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr("build-folder")).color(p.muted));
                ui.label(r.out_dir.display().to_string());
                if r.out_dir.is_dir()
                    && widgets::button_icon(ui, widgets::Icon::Folder, tr("build-open-folder"))
                        .clicked()
                {
                    open_folder(&r.out_dir);
                }
            });
            ui.add_space(m.section_gap / 2.0);
            egui::Grid::new("build-written")
                .spacing(m.grid_spacing)
                .show(ui, |ui| {
                    let mut textures = (0usize, 0u64);
                    for f in &r.files {
                        if f.kind == OutputKind::Texture {
                            textures.0 += 1;
                            textures.1 += f.size;
                            continue;
                        }
                        let name = f
                            .path
                            .strip_prefix(&r.out_dir)
                            .unwrap_or(&f.path)
                            .display()
                            .to_string();
                        ui.label(format!("√ {name}"));
                        ui.label(RichText::new(size_text(f.size)).color(p.muted));
                        ui.end_row();
                    }
                    if textures.0 > 0 {
                        let mut args = FluentArgs::new();
                        args.set("count", textures.0);
                        ui.label(format!(
                            "√ {}/ · {}",
                            avipack_core::generate::LOOSE_TEXTURES_FOLDER,
                            state.i18n.tr_args("build-textures-count", &args)
                        ));
                        ui.label(RichText::new(size_text(textures.1)).color(p.muted));
                        ui.end_row();
                    }
                });
            let targets = state
                .project
                .as_ref()
                .map_or(avipack_core::config::Targets::BOTH, |o| o.targets());
            let shown: Vec<_> = r
                .warnings
                .iter()
                .filter(|w| targets.shows_warning(w))
                .filter(|w| w.severity != Severity::Info)
                .collect();
            if !shown.is_empty() {
                ui.add_space(m.section_gap / 2.0);
                let mut args = FluentArgs::new();
                args.set("count", shown.len());
                ui.label(
                    RichText::new(state.i18n.tr_args("build-result-warnings", &args))
                        .color(p.warning),
                );
            }
        });
}
