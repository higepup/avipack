//! What the lists edited like a file tree share (the Toggles tree, task 069; PhysBones, task 077): their edit keys,
//! the undo history of the part, and the right-click menu of a row (also opened with the menu key or Shift+F10).
//! The commands themselves stay with each part.

use avipack_core::config::AvatarConfig;
use eframe::egui::{self, Key, Modifiers, Popup, SetOpenCommand};

use crate::widgets::{self, Icon};

/// The edit keys pressed this frame.
#[derive(Debug, Default)]
pub(super) struct Keys {
    pub delete: bool,
    pub copy: bool,
    /// Paste: `Some(None)` from the plain key, `Some(Some(text))` from the window's paste event with the
    /// clipboard's text.
    pub paste: Option<Option<String>>,
    pub duplicate: bool,
    pub undo: bool,
    pub redo: bool,
}

/// Whether the list's keys are free for it: not while a text field has the keyboard, a dropdown or menu is open,
/// or the part is disabled.
pub(super) fn keys_free(ui: &egui::Ui) -> bool {
    let ctx = ui.ctx();
    ui.is_enabled() && !ctx.egui_wants_keyboard_input() && !Popup::is_any_open(ctx)
}

/// Takes the edit keys (Delete, Ctrl+C / V / D / Z / Shift+Z / Y, Cmd on macOS) when [`keys_free`].
pub(super) fn read_keys(ui: &egui::Ui) -> Keys {
    if !keys_free(ui) {
        return Keys::default();
    }
    let cmd = Modifiers::COMMAND;
    let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;
    // Ctrl+C / Ctrl+V arrive as Copy / Paste events from the window (the paste with the clipboard's text), as
    // plain keys from elsewhere (the tests).
    ui.input_mut(|i| {
        let copy_event = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
        let pasted = i.events.iter().find_map(|e| match e {
            egui::Event::Paste(text) => Some(text.clone()),
            _ => None,
        });
        i.events
            .retain(|e| !matches!(e, egui::Event::Copy | egui::Event::Paste(_)));
        let delete = i.consume_key(Modifiers::NONE, Key::Delete);
        let copy = i.consume_key(cmd, Key::C) || copy_event;
        let paste = if i.consume_key(cmd, Key::V) {
            Some(None)
        } else {
            pasted.map(Some)
        };
        let duplicate = i.consume_key(cmd, Key::D);
        // Ctrl+Shift+Z before Ctrl+Z: the plain one also matches with Shift held.
        let redo = i.consume_key(cmd_shift, Key::Z) || i.consume_key(cmd, Key::Y);
        let undo = i.consume_key(cmd, Key::Z);
        Keys {
            delete,
            copy,
            paste,
            duplicate,
            undo,
            redo,
        }
    })
}

/// What a run of changes is made with, so that it is undone as one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    /// Typing in the text field with this id.
    Field(egui::Id),
    /// A pointer held down (a slider or a choice dragged).
    Pointer,
}

/// The most undo steps kept.
const UNDO_STEPS: usize = 200;

/// The edit history of one part: configs before each change made there, and the ones undone. A change made
/// elsewhere (another part, reading the files, another project) starts it again. Not saved.
#[derive(Default)]
pub(super) struct History {
    undo: Vec<AvatarConfig>,
    redo: Vec<AvatarConfig>,
    /// The config as this part left it last frame; another one means it was changed elsewhere.
    last: Option<AvatarConfig>,
    /// What the last recorded change was made with (one field typed in, one drag): later changes with it are the
    /// same undo step.
    group: Option<Group>,
}

impl History {
    /// Call before the part draws: forgets the history when the config was changed elsewhere, and returns whether it
    /// was.
    pub fn begin(&mut self, config: &AvatarConfig) -> bool {
        let changed = self.last.as_ref().is_some_and(|l| l != config);
        if changed {
            self.undo.clear();
            self.redo.clear();
            self.group = None;
            self.last = Some(config.clone());
        }
        changed
    }

    /// Puts the config back as it was before the last change. Returns whether there was one.
    pub fn undo(&mut self, config: &mut AvatarConfig) -> bool {
        let Some(before) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(config, before));
        true
    }

    /// Makes the last undone change again. Returns whether there was one.
    pub fn redo(&mut self, config: &mut AvatarConfig) -> bool {
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(config, after));
        true
    }

    /// The change made this frame is an undo step of its own, also when it comes from the field the last one came
    /// from. Call before [`Self::record`].
    pub fn own_step(&mut self) {
        self.group = None;
    }

    /// Call after the part's changes: keeps the config before a change made this frame as an undo step; changes
    /// while typing in one field or holding the pointer down join the step they started. `restored`: this frame
    /// undid or redid.
    pub fn record(&mut self, ui: &egui::Ui, config: &AvatarConfig, restored: bool) {
        let ctx = ui.ctx();
        let now = if ctx.input(|i| i.pointer.any_down()) {
            Some(Group::Pointer)
        } else if ctx.egui_wants_keyboard_input() {
            ctx.memory(|m| m.focused()).map(Group::Field)
        } else {
            None
        };
        let changed = self.last.as_ref().is_some_and(|l| l != config);
        if changed && !restored {
            if now.is_none() || self.group != now {
                if let Some(before) = self.last.take() {
                    self.undo.push(before);
                    if self.undo.len() > UNDO_STEPS {
                        self.undo.remove(0);
                    }
                }
                self.redo.clear();
            }
            self.group = now;
        } else if restored || self.group != now {
            self.group = None;
        }
        self.last = Some(config.clone());
    }
}

/// The rows of a row's right-click menu.
pub(super) struct Menu<'a> {
    ui: &'a mut egui::Ui,
    /// Opened from the keyboard this frame: the first row that can be used takes the focus.
    focus_first: bool,
    /// A row was picked: the menu closes.
    picked: bool,
}

impl Menu<'_> {
    /// A command row (`widgets::command_row`); greyed with the reason on hover when `disabled`. Returns whether it
    /// was picked.
    pub fn command(
        &mut self,
        icon: Icon,
        text: &str,
        shortcut: &str,
        disabled: Option<&str>,
    ) -> bool {
        let r = widgets::command_row(self.ui, icon, text, shortcut, disabled);
        if self.focus_first && disabled.is_none() {
            r.request_focus();
            self.focus_first = false;
        }
        let picked = r.clicked();
        self.picked |= picked;
        picked
    }

    /// A row with a tick in the icon's place while `checked` (a curve key's tangent mode, task 116), reported as a
    /// checkable menu item. Returns whether it was picked.
    pub fn check(&mut self, text: &str, checked: bool) -> bool {
        let icon = if checked { Icon::Check } else { Icon::Blank };
        let r = widgets::command_row(self.ui, icon, text, "", None);
        self.ui.ctx().accesskit_node_builder(r.id, |b| {
            b.set_role(egui::accesskit::Role::MenuItemCheckBox);
            b.set_toggled(if checked {
                egui::accesskit::Toggled::True
            } else {
                egui::accesskit::Toggled::False
            });
        });
        if self.focus_first {
            r.request_focus();
            self.focus_first = false;
        }
        let picked = r.clicked();
        self.picked |= picked;
        picked
    }

    /// A row marked `▸` that opens `rows` beside it as a submenu (on hover, a click or the right arrow key; task
    /// 116). A row picked there closes the whole menu.
    pub fn submenu(&mut self, icon: Icon, text: &str, rows: impl FnOnce(&mut Menu<'_>)) {
        let r = widgets::command_row(self.ui, icon, text, "\u{25B8}", None);
        if self.focus_first {
            r.request_focus();
            self.focus_first = false;
        }
        let mut picked = false;
        egui::containers::menu::SubMenu::new().show(self.ui, &r, |ui| {
            ui.set_min_width(160.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            let mut menu = Menu {
                ui,
                focus_first: false,
                picked: false,
            };
            rows(&mut menu);
            picked = menu.picked;
        });
        self.picked |= picked;
    }

    /// A line between groups of rows.
    pub fn rule(&mut self) {
        widgets::rule(self.ui);
    }

    /// How a key reads on this system (`Ctrl+C`, `⌘C`).
    pub fn shortcut(&self, modifiers: Modifiers, key: Key) -> String {
        self.ui
            .ctx()
            .format_shortcut(&egui::KeyboardShortcut::new(modifiers, key))
    }
}

/// A menu that a click on `button` opens under it (and a second click closes), drawn by `rows`, as a row's
/// right-click menu is: a mesh's toggles when it has several (task 096).
pub(super) fn click_menu(button: &egui::Response, rows: impl FnOnce(&mut Menu<'_>)) {
    Popup::menu(button).show(|ui| {
        ui.set_min_width(220.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        let mut menu = Menu {
            ui,
            focus_first: false,
            picked: false,
        };
        rows(&mut menu);
        if menu.picked {
            menu.ui.close();
        }
    });
}

/// Gives a list row its right-click menu: opened by a right-click on it, or by the menu key / Shift+F10 while it
/// has the focus (or is `current` and nothing has the focus); then it sits under the row, its first row has the
/// focus, and the focus goes back to the row when it closes. A click on the row closes it. `rows` draws the
/// menu's rows. Returns whether it was opened from the keyboard this frame (the caller picks the row, as a
/// right-click does).
pub(super) fn row_menu(
    ui: &egui::Ui,
    row: &egui::Response,
    current: bool,
    rows: impl FnOnce(&mut Menu<'_>),
) -> bool {
    let ctx = ui.ctx();
    let id = Popup::default_response_id(row);
    let keyboard_id = id.with("keyboard");
    let by_key = (row.has_focus() || (current && ctx.memory(|m| m.focused()).is_none()))
        && keys_free(ui)
        && ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Menu) || i.consume_key(Modifiers::SHIFT, Key::F10)
        });
    let by_mouse = row.secondary_clicked();
    if by_key {
        ctx.data_mut(|d| d.insert_temp(keyboard_id, true));
    } else if by_mouse {
        ctx.data_mut(|d| d.remove::<bool>(keyboard_id));
    }
    let keyboard = ctx
        .data(|d| d.get_temp::<bool>(keyboard_id))
        .unwrap_or(false);
    let mut popup = Popup::menu(row).open_memory(if by_key || by_mouse {
        Some(SetOpenCommand::Bool(true))
    } else if row.clicked() {
        Some(SetOpenCommand::Bool(false))
    } else {
        None
    });
    if !keyboard {
        popup = popup.at_pointer_fixed();
    }
    popup.show(|ui| {
        ui.set_min_width(220.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        let mut menu = Menu {
            ui,
            focus_first: by_key,
            picked: false,
        };
        rows(&mut menu);
        if menu.picked {
            menu.ui.close();
        }
    });
    if keyboard && !Popup::is_id_open(ctx, id) {
        row.request_focus();
        ctx.data_mut(|d| d.remove::<bool>(keyboard_id));
    }
    by_key
}
