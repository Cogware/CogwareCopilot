// SPDX-License-Identifier: GPL-3.0-only
//! Shared commands keep the main menus and context menus consistent.

use crate::{App, Pane, document::Action, place};

/// Connection settings can be inspected without interrupting an active session.
pub(crate) const CONNECTIONS_HINT: &str =
    "Open connection settings and live readings without disconnecting an active session.";

/// An operation shared by the menu bar, outliner and canvas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Command {
    /// Restore the previous edit.
    Undo,
    /// Reapply the last undone edit.
    Redo,
    /// Show the selected widget's properties.
    Properties,
    /// Copy the selected widgets; `true` leaves each copy over its original.
    Duplicate(bool),
    /// Open the window that scales the selection by a percentage.
    Scale,
    /// Open the window that repeats the selection in a row.
    Repeat,
    /// Remember the primary's width and height.
    CopySize,
    /// Give the selection the size last remembered.
    PasteSize,
    /// Put the selection on the clipboard, and with `true` delete it.
    Copy(bool),
    /// Add the clipboard's widgets to the scene.
    Paste,
    /// Put the selection into this display's scene in the other modes.
    ToModes,
    /// Remove the selected widgets.
    Delete,
    /// Draw the selection one step nearer the front.
    Raise,
    /// Draw the selection one step nearer the back.
    Lower,
    /// Nest the selection under its previous sibling.
    Inwards,
    /// Move the selection out of its parent.
    Outwards,
    /// Select the containing widget.
    SelectParent,
    /// Clear selection.
    Deselect,
    /// Select siblings or top-level widgets.
    SelectAll,
    /// Add the named scene-format widget.
    Add(&'static str),
    /// Position or size the selection inside its parent.
    Arrange(place::Placement, crate::arrange::Within),
    /// Make the gaps between the selected widgets equal; `true` is down.
    Distribute(bool),
    /// Give the selection the primary's width, or with `true` its height.
    MatchSize(bool),
}

/// The Add menu: each group's title and the widget types under it. Only
/// types that need no external asset and no rig menu are offered.
pub(crate) const GROUPS: &[(&str, &[&str])] = &[
    (
        "Layout",
        &[
            "panel",
            "roundrect",
            "frame",
            "gradient",
            "grid",
            "metal",
            "pager",
        ],
    ),
    ("Text", &["label", "sevenseg", "odometer", "fps"]),
    (
        "Gauges",
        &[
            "bar", "segbar", "sweep", "arc", "needle", "scale", "ruler", "bezel", "dial", "chart",
        ],
    ),
    ("Lamps and shapes", &["led", "line", "polygon"]),
];

/// Every widget type the Add menu offers, phone presets apart.
#[cfg(test)]
pub(crate) fn kinds() -> impl Iterator<Item = &'static str> {
    GROUPS.iter().flat_map(|(_, kinds)| kinds.iter().copied())
}

impl App {
    pub(crate) fn run(&mut self, command: Command) {
        if self.document_blocked() {
            self.status = "Finish or cancel the open document dialog before editing.".into();
            return;
        }
        if self.preview.error.is_some()
            && !matches!(
                command,
                Command::Undo | Command::Redo | Command::Properties | Command::Deselect
            )
        {
            self.status = "Fix the errors in Scene source before editing widgets.".into();
            return;
        }
        match command {
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::Properties => self.pane = Pane::Props,
            Command::Duplicate(in_place) => self.duplicate_selected(in_place),
            Command::Scale => self.tools.scale_window = Some(100),
            Command::Repeat => self.open_repeat(),
            Command::CopySize => self.copy_size(),
            Command::PasteSize => self.paste_size(),
            Command::Copy(false) => drop(self.copy_selected()),
            Command::Copy(true) => self.cut_selected(),
            Command::Paste => self.paste(),
            Command::ToModes => self.send_to_modes(),
            Command::Delete => self.delete_selected(),
            Command::Raise => self.reorder_selected(1),
            Command::Lower => self.reorder_selected(-1),
            Command::Inwards => self.reparent(true),
            Command::Outwards => self.reparent(false),
            Command::SelectParent => self.select_parent(),
            Command::Deselect => self.select(None),
            Command::SelectAll => self.select_all(),
            Command::Add(kind) => self.add_child(kind),
            Command::Arrange(how, within) => self.arrange_within(how, within),
            Command::Distribute(vertical) => self.distribute(vertical),
            Command::MatchSize(height) => self.match_size(height),
        }
    }

    pub(crate) fn file_menu(&mut self, ui: &mut egui::Ui) {
        if item(
            ui,
            true,
            "New scene…",
            "Ctrl+N",
            "Choose a display size and start a scene.",
        ) {
            self.new_doc = Some(crate::newdoc::NewDoc::default());
        }
        if item(
            ui,
            true,
            "New cluster…",
            "",
            "Name the displays and drive modes and start a whole cluster.",
        ) {
            self.new_rig = Some(crate::newrig::NewRig::default());
        }
        if item(
            ui,
            true,
            "Open scene or rig…",
            "Ctrl+O",
            "Open a scene or all displays in a rig.",
        ) {
            self.choose_document();
        }
        let mut chosen = None;
        ui.menu_button("Examples", |ui| {
            for (index, (label, hint, _)) in crate::EXAMPLES.iter().enumerate() {
                if item(ui, true, label, "", hint) {
                    chosen = Some(index);
                }
            }
        });
        if let Some(index) = chosen {
            self.request_document(Action::Example(index));
        }
        ui.separator();
        let valid = self.preview.error.is_none();
        if item(
            ui,
            valid,
            "Save scene",
            "Ctrl+S",
            "Save the active scene. Fix scene errors before saving.",
        ) {
            self.save();
        }
        if item(
            ui,
            valid,
            if self.rig.is_some() {
                "Export scene copy…"
            } else {
                "Save scene as…"
            },
            "Ctrl+Shift+S",
            "Save to another file. In a rig, export a copy without changing which file the rig uses.",
        ) {
            self.save_as();
        }
        if item(
            ui,
            self.rig.is_some(),
            "Save all scenes",
            "",
            "Save changed scenes on every display in this rig.",
        ) {
            self.save_all();
        }
        ui.separator();
        if item(
            ui,
            valid,
            "Resize scene…",
            "",
            "Scale widget positions, sizes and text to a new resolution. Undo is available.",
        ) {
            self.resize_to = Some(self.preview.scene_size());
        }
        if item(
            ui,
            valid,
            "Format scene source…",
            "",
            "Confirm before removing comments and reformatting. Undo restores the original.",
        ) {
            self.request_document(Action::Reformat);
        }
    }
}

pub(crate) fn item(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
    shortcut: &str,
    hint: &str,
) -> bool {
    let mut button = egui::Button::new(label);
    if !shortcut.is_empty() {
        button = button.shortcut_text(shortcut);
    }
    let mut response = ui.add_enabled(enabled, button);
    if !hint.is_empty() {
        response = response.on_hover_text(hint).on_disabled_hover_text(hint);
    }
    if response.clicked() {
        ui.close_menu();
        true
    } else {
        false
    }
}

pub(crate) fn edit_menu(
    ui: &mut egui::Ui,
    has_selection: bool,
    can_undo: bool,
    can_redo: bool,
) -> Option<Command> {
    let mut command = None;
    if item(
        ui,
        can_undo,
        "Undo",
        "Ctrl+Z",
        "Restore the previous edit. Each drag is one step.",
    ) {
        command = Some(Command::Undo);
    }
    if item(
        ui,
        can_redo,
        "Redo",
        "Ctrl+Y",
        "Reapply the last edit you undid.",
    ) {
        command = Some(Command::Redo);
    }
    ui.separator();
    command.or(selection_items(ui, has_selection))
}

fn selection_items(ui: &mut egui::Ui, has: bool) -> Option<Command> {
    let mut command = None;
    for (label, shortcut, hint, action) in [
        (
            "Widget properties",
            "",
            "Select a widget to inspect and edit it.",
            Command::Properties,
        ),
        (
            "Cut",
            "Ctrl+X",
            "Copy the selected widgets and remove them.",
            Command::Copy(true),
        ),
        (
            "Copy",
            "Ctrl+C",
            "Copy the selected widgets, to paste here or in another scene.",
            Command::Copy(false),
        ),
        (
            "Copy to other modes",
            "",
            "Put these widgets into this display's scene in every other drive mode, replacing the ones of the same name. Written to those files at once.",
            Command::ToModes,
        ),
        (
            "Duplicate",
            "Ctrl+D",
            "Copy the selected widgets a step down and to the right, and select the copies.",
            Command::Duplicate(false),
        ),
        (
            "Duplicate in place",
            "Ctrl+Shift+D",
            "Copy the selected widgets exactly over themselves: the start of an underline or a backing the same size.",
            Command::Duplicate(true),
        ),
        (
            "Repeat…",
            "",
            "Copies in a row or column, a fixed step apart, counting up if they are numbers.",
            Command::Repeat,
        ),
        (
            "Copy size",
            "Ctrl+Alt+C",
            "Remember this widget's width and height.",
            Command::CopySize,
        ),
        (
            "Paste size",
            "Ctrl+Alt+V",
            "Give the selected widgets the width and height last copied, where they stand.",
            Command::PasteSize,
        ),
        (
            "Delete",
            "Del",
            "Remove selected widgets. Undo restores them.",
            Command::Delete,
        ),
        (
            "Bring forward",
            "",
            "Move one step towards the front, over the next sibling.",
            Command::Raise,
        ),
        (
            "Send backward",
            "",
            "Move one step towards the back, under the previous sibling.",
            Command::Lower,
        ),
        (
            "Nest in previous widget",
            "",
            "Make the selection a child of the widget above it in the tree.",
            Command::Inwards,
        ),
        (
            "Move out of parent",
            "",
            "Make the selection a sibling of its current parent.",
            Command::Outwards,
        ),
        (
            "Select parent",
            "",
            "Select the widget containing the selection.",
            Command::SelectParent,
        ),
        (
            "Clear selection",
            "Esc",
            "Leave all widgets unselected.",
            Command::Deselect,
        ),
    ] {
        if item(ui, has, label, shortcut, hint) {
            command = Some(action);
        }
    }
    ui.separator();
    if item(
        ui,
        true,
        "Paste",
        "Ctrl+V",
        "Add the copied widgets where they were in the scene they came from.",
    ) {
        command = Some(Command::Paste);
    }
    if item(
        ui,
        true,
        "Select all siblings",
        "Ctrl+A",
        "Select widgets sharing this parent, or top-level widgets if none is selected.",
    ) {
        command = Some(Command::SelectAll);
    }
    command
}

pub(crate) fn add_menu(ui: &mut egui::Ui) -> Option<Command> {
    let mut command = None;
    let ready: (&str, &[&str]) = ("Ready-made", crate::starter::ready::KINDS);
    let phone: (&str, &[&str]) = ("Phone", crate::starter::phone::KINDS);
    for (index, (title, kinds)) in [&ready]
        .into_iter()
        .chain(GROUPS)
        .chain([&phone])
        .enumerate()
    {
        if index > 0 {
            ui.separator();
        }
        ui.weak(*title);
        for kind in kinds.iter() {
            if item(
                ui,
                true,
                crate::starter::widget_title(kind),
                "",
                crate::starter::widget_hint(kind),
            ) {
                command = Some(Command::Add(kind));
            }
        }
    }
    command
}

pub(crate) fn context_menu(
    ui: &mut egui::Ui,
    selected: Option<&str>,
    several: bool,
) -> Option<Command> {
    ui.strong(selected.unwrap_or("Scene canvas"));
    ui.separator();
    let mut command = selection_items(ui, selected.is_some());
    ui.separator();
    ui.menu_button("Add", |ui| command = command.or(add_menu(ui)));
    ui.add_enabled_ui(selected.is_some(), |ui| {
        ui.menu_button("Arrange", |ui| {
            command = command.or(crate::arrange::arrange_menu(ui, several));
        })
        .response
        .on_disabled_hover_text("Select a widget first.");
    });
    if command.is_some() {
        ui.close_menu();
    }
    command
}
