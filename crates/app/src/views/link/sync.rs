//! Syncing a module's rows onto the picked avatar (task 126; doc/resonite_link/compare_sync.md, the write path; doc/ui/in_world.md,
//! task 126; on the Bones page since task 132, doc/ui/bones.md): Send on a chain or Send all plans the writes (through
//! [`super::compare::Comparison::request_send`]), a confirm lists exactly what will change, Write
//! guards and sends the one batch, the avatar is read again and every written value checked, and the result says
//! what was written and what was not. The comparison runs again on the new read by itself.

use std::time::SystemTime;

use avipack_i18n::{FluentArgs, Localizer};
use avipack_link::compare::{Context, Note};
use avipack_link::write::{
    self, BatchOutcome, Change, ChangeKind, ChangeStatus, IdAlloc, Pick, Plan, Report,
};
use eframe::egui::{self, RichText};

use super::compare::{field_text, shown_text};
use super::world::World;
use crate::theme::Palette;
use crate::widgets;

/// A planned sync waiting for the user's yes.
struct Pending {
    module: &'static str,
    plan: Plan,
    /// The read it was planned on.
    read_at: SystemTime,
}

/// A sent sync, waiting for its answer and the read after it.
struct Running {
    module: &'static str,
    plan: Plan,
    /// The full read the write was planned on: the read after it is the next full one (task 136: a targeted
    /// re-read is not it).
    full_at: SystemTime,
    outcome: Option<BatchOutcome>,
}

/// A finished sync.
pub struct Done {
    pub module: &'static str,
    plan: Plan,
    pub report: Report,
}

/// What the user asked for while the page was drawn.
pub enum Action {
    Plan(&'static str, Pick),
    Write,
    Cancel,
    Close,
}

pub struct Syncs {
    ids: IdAlloc,
    pending: Option<Pending>,
    running: Option<Running>,
    pub done: Option<Done>,
    /// The read changed between the plan and Write: planned again by the user.
    stale: bool,
}

impl Default for Syncs {
    fn default() -> Self {
        // unique per app run: Resonite remembers an id the app gave for the ResoniteLink session
        let run = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        Self {
            ids: IdAlloc::new(&format!("{run:x}")),
            pending: None,
            running: None,
            done: None,
            stale: false,
        }
    }
}

impl Syncs {
    /// Whether a sync is planned or under way (the buttons wait).
    pub fn active(&self) -> bool {
        self.pending.is_some() || self.running.is_some()
    }

    /// Moves a sent sync along: takes the batch's answer, then checks the read after it.
    pub fn step(&mut self, world: &mut World) {
        let Some(r) = &mut self.running else {
            return;
        };
        if r.outcome.is_none() {
            r.outcome = world.take_written();
        }
        let Some(outcome) = &r.outcome else {
            return;
        };
        let report = match &world.live {
            Some(live) if live.full_at != r.full_at => {
                let expects: Vec<_> = r.plan.expects.iter().map(|(_, e)| e.clone()).collect();
                let checked = write::check::check(&expects, &live.avatar);
                write::report(&r.plan, outcome, Some(&checked))
            }
            // the read after it failed, or the avatar is gone
            _ if !world.busy() => write::report(&r.plan, outcome, None),
            _ => return,
        };
        let r = self.running.take().expect("running");
        self.done = Some(Done {
            module: r.module,
            plan: r.plan,
            report,
        });
    }

    /// Carries out what the user asked for.
    pub fn act(
        &mut self,
        action: Action,
        project: Option<&avipack_core::resonite::expected::KeyedTree>,
        aligned: Option<&avipack_link::compare::Aligned>,
        world: &mut World,
    ) {
        match action {
            Action::Plan(id, pick) => {
                // planned on the read as matched to the project (task 135); the guard checks the read's ids
                let (Some(project), Some(aligned), Some(live), Some(module)) = (
                    project,
                    aligned,
                    world.live.as_ref(),
                    avipack_link::compare::module(id),
                ) else {
                    return;
                };
                let plan = module.plan(&Context::of(project, aligned), &pick, &mut self.ids);
                self.stale = false;
                self.done = None;
                self.pending = Some(Pending {
                    module: id,
                    plan,
                    read_at: live.at,
                });
            }
            Action::Write => {
                let Some(p) = self.pending.take() else {
                    return;
                };
                let Some(live) = world.live.as_ref().filter(|l| l.at == p.read_at) else {
                    self.stale = true;
                    return;
                };
                match write::guard::check(&p.plan.op_list(), &live.avatar) {
                    Err(v) => {
                        self.done = Some(Done {
                            module: p.module,
                            report: Report::refused(&p.plan, v),
                            plan: p.plan,
                        });
                    }
                    Ok(()) => {
                        let full_at = live.full_at;
                        world.send(p.plan.op_list());
                        self.running = Some(Running {
                            module: p.module,
                            plan: p.plan,
                            full_at,
                            outcome: None,
                        });
                    }
                }
            }
            Action::Cancel => self.pending = None,
            Action::Close => {
                self.done = None;
                self.stale = false;
            }
        }
    }

    /// The confirm, the progress or the result of `module`'s sync, below its rows.
    pub fn show(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        p: &Palette,
        module: &'static str,
        avatar: &str,
        actions: &mut Vec<Action>,
    ) {
        let line = |ui: &mut egui::Ui, text: String, color: egui::Color32, indent: bool| {
            ui.horizontal_wrapped(|ui| {
                if indent {
                    ui.add_space(16.0);
                }
                ui.label(RichText::new(text).color(color));
            });
        };
        if let Some(pd) = self.pending.as_ref().filter(|x| x.module == module) {
            framed(ui, p, |ui| {
                ui.label(RichText::new(i18n.tr("link-sync-confirm-title")).strong());
                if pd.plan.changes.is_empty() {
                    line(ui, i18n.tr("link-sync-nothing"), p.muted, false);
                } else {
                    let mut a = FluentArgs::new();
                    a.set("avatar", avatar);
                    line(
                        ui,
                        i18n.tr_args("link-sync-confirm-intro", &a),
                        p.text,
                        false,
                    );
                    let flagged =
                        |c: &&avipack_link::write::Change| c.score.is_some_and(|s| s.flagged());
                    for c in pd.plan.changes.iter().filter(|c| !flagged(c)) {
                        let mut lines = change_text(i18n, module, c).into_iter();
                        if let Some(first) = lines.next() {
                            line(ui, format!("· {first}"), p.text, false);
                        }
                        for l in lines {
                            line(ui, l, p.muted, true);
                        }
                    }
                    // guessed matches below the threshold, apart, with their score (task 135)
                    let guessed: Vec<_> = pd.plan.changes.iter().filter(flagged).collect();
                    if !guessed.is_empty() {
                        line(ui, i18n.tr("link-sync-guessed"), p.warning, false);
                    }
                    for c in guessed {
                        let mut lines = change_text(i18n, module, c).into_iter();
                        if let Some(first) = lines.next() {
                            let mut a = FluentArgs::new();
                            a.set("change", first);
                            a.set("percent", c.score.map_or(0, |s| s.percent));
                            line(
                                ui,
                                i18n.tr_args("link-sync-guessed-change", &a),
                                p.warning,
                                false,
                            );
                        }
                        for l in lines {
                            line(ui, l, p.muted, true);
                        }
                    }
                }
                for s in &pd.plan.skipped {
                    let mut a = FluentArgs::new();
                    a.set("subject", s.subject.as_str());
                    a.set("why", note_text(i18n, &s.note));
                    line(ui, i18n.tr_args("link-sync-skipped", &a), p.warning, false);
                }
                ui.horizontal(|ui| {
                    if !pd.plan.is_empty()
                        && widgets::primary(ui, true, i18n.tr("link-sync-write")).clicked()
                    {
                        actions.push(Action::Write);
                    }
                    if widgets::button(ui, i18n.tr("link-sync-cancel")).clicked() {
                        actions.push(Action::Cancel);
                    }
                });
            });
        }
        if let Some(r) = self.running.as_ref().filter(|x| x.module == module) {
            let key = if r.outcome.is_none() {
                "link-sync-writing"
            } else {
                "link-sync-checking"
            };
            line(ui, i18n.tr(key), p.muted, false);
        }
        if self.stale && self.pending.is_none() && self.running.is_none() {
            line(ui, i18n.tr("link-sync-stale"), p.warning, false);
        }
        let Some(d) = self.done.as_ref().filter(|x| x.module == module) else {
            return;
        };
        framed(ui, p, |ui| {
            let r = &d.report;
            let count = d.plan.changes.len();
            if !r.refused.is_empty() {
                line(ui, i18n.tr("link-sync-refused"), p.warning, false);
                for v in &r.refused {
                    line(ui, format!("{v:?}"), p.muted, true);
                }
            } else {
                let mut a = FluentArgs::new();
                a.set("count", count);
                a.set("written", r.written());
                let (key, color) = if r.all_written() {
                    ("link-sync-done", p.success)
                } else {
                    ("link-sync-partly", p.warning)
                };
                line(ui, i18n.tr_args(key, &a), color, false);
                if let Some(e) = &r.batch_error {
                    let mut a = FluentArgs::new();
                    a.set("error", e.as_str());
                    line(
                        ui,
                        i18n.tr_args("link-sync-batch-error", &a),
                        p.warning,
                        false,
                    );
                }
            }
            for (c, s) in d.plan.changes.iter().zip(&r.statuses) {
                let text = change_text(i18n, module, c)
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                let mut a = FluentArgs::new();
                a.set("change", text);
                let (key, color) = match s {
                    ChangeStatus::Written => ("link-sync-written", p.success),
                    ChangeStatus::Failed { .. } => ("link-sync-failed", p.warning),
                    ChangeStatus::Unknown => ("link-sync-unknown", p.warning),
                    ChangeStatus::NotSent => ("link-sync-not-sent", p.muted),
                };
                line(ui, i18n.tr_args(key, &a), color, false);
                if let ChangeStatus::Failed { errors, mismatches } = s {
                    for e in errors {
                        let mut a = FluentArgs::new();
                        a.set("error", e.as_str());
                        line(
                            ui,
                            i18n.tr_args("link-sync-failed-error", &a),
                            p.muted,
                            true,
                        );
                    }
                    for (what, expected, found) in mismatches {
                        let mut a = FluentArgs::new();
                        a.set("what", what.as_str());
                        a.set("expected", expected.as_str());
                        a.set("found", found.as_str());
                        line(
                            ui,
                            i18n.tr_args("link-sync-failed-value", &a),
                            p.muted,
                            true,
                        );
                    }
                }
            }
            if r.refused.is_empty() {
                line(ui, i18n.tr("link-sync-save"), p.text, false);
            }
            if widgets::button(ui, i18n.tr("link-sync-close")).clicked() {
                actions.push(Action::Close);
            }
        });
    }
}

fn framed(ui: &mut egui::Ui, p: &Palette, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, p.line))
        .inner_margin(8.0)
        .corner_radius(4.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

/// A note in words.
pub fn note_text(i18n: &Localizer, n: &Note) -> String {
    let mut a = FluentArgs::new();
    if let Some(name) = &n.name {
        a.set("name", name.as_str());
    }
    i18n.tr_args(n.key, &a)
}

/// A change in words: its line, then one line per value or note.
fn change_text(i18n: &Localizer, module: &str, c: &Change) -> Vec<String> {
    let mut a = FluentArgs::new();
    a.set("subject", c.subject.as_str());
    let key = match c.kind {
        ChangeKind::Add if module == "colliders" => "link-sync-collider-add",
        ChangeKind::Remove if module == "colliders" => "link-sync-collider-remove",
        ChangeKind::Replace if module == "colliders" => "link-sync-collider-replace",
        ChangeKind::Set if module == "colliders" => "link-sync-collider-set",
        ChangeKind::Add => "link-sync-add",
        ChangeKind::Remove => "link-sync-remove",
        ChangeKind::Replace => "link-sync-replace",
        ChangeKind::Set => "link-sync-set",
        ChangeKind::RestPose => "link-sync-rest-pose",
    };
    let mut out = vec![i18n.tr_args(key, &a)];
    for f in &c.fields {
        let mut a = FluentArgs::new();
        a.set("field", field_text(i18n, &f.field));
        a.set("world", shown_text(i18n, &f.world));
        a.set("project", shown_text(i18n, &f.project));
        out.push(i18n.tr_args("link-sync-set-field", &a));
    }
    out.extend(c.notes.iter().map(|n| note_text(i18n, n)));
    out
}
