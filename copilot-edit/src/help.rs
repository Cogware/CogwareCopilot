// SPDX-License-Identifier: GPL-3.0-only
//! The guide: where each job is done, and the keys and mouse gestures.

use crate::App;

/// Each job, and where in the window it is done.
const WHERE: &[(&str, &str)] = &[
    ("Start a scene", "File > New scene, or File > Examples"),
    (
        "Add a widget",
        "Add menu. It lands in the middle of the view",
    ),
    (
        "Put one widget inside another",
        "Select a panel first, or drag it in the Widgets list",
    ),
    ("A whole dial, or a warning symbol", "Add > Ready-made"),
    ("Style a widget", "Properties: Appearance and Shape"),
    (
        "Line widgets up, space them, size them alike",
        "The Align row under the toolbar. The widget selected last stays put",
    ),
    ("A row of numerals or lamps", "Align row > Repeat…"),
    (
        "Resize a gauge with everything in it",
        "Align row > Scale…, or Alt+drag a corner",
    ),
    (
        "A backing or underline the same size",
        "Edit > Duplicate in place, then restyle the copy",
    ),
    ("Lean a bar or a row of digits", "Properties: Layout > Lean"),
    (
        "A glow round what is lit, a soft shadow, a recessed window",
        "Properties: Light and depth",
    ),
    (
        "A lamp that lights past a reading",
        "Properties: Data > Turns on",
    ),
    ("Show live data", "Properties: Data > Source"),
    (
        "Warning and redline colours",
        "Properties: Appearance > Colour bands",
    ),
    (
        "Round a corner or cut an outline",
        "Properties: Shape > Corner radius, Edit points",
    ),
    (
        "Scene size, light and smoothing",
        "Properties, with nothing selected",
    ),
    (
        "Try it with moving values",
        "Preview: Fixed, Sweep or Drive",
    ),
    (
        "Drive modes, GPIO pins, menus",
        "Cluster menu, with a rig open",
    ),
    (
        "Send it to the car",
        "Cluster > Connections, then Cluster > Upload",
    ),
    ("Edit the scene as text", "Source tab"),
];

/// What the keys do.
const KEYS: &[(&str, &str)] = &[
    ("Ctrl+N", "New scene"),
    ("Ctrl+O", "Open a scene or rig"),
    ("Ctrl+S", "Save"),
    ("Ctrl+Shift+S", "Save as"),
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Y", "Redo"),
    ("Ctrl+D", "Duplicate, a step down and right"),
    ("Ctrl+Shift+D", "Duplicate in place"),
    ("Ctrl+Alt+C / Ctrl+Alt+V", "Copy a size, and paste it"),
    ("Alt+H / Alt+V", "Centre across / down"),
    (
        "Ctrl+C / Ctrl+X / Ctrl+V",
        "Copy, cut and paste widgets, between scenes too",
    ),
    ("Delete", "Delete"),
    ("Arrows", "Move 1 px"),
    ("Shift+Arrows", "Move 10 px"),
    ("Ctrl+A", "Select everything beside the selection"),
    ("Escape", "Select nothing"),
    ("F1", "This guide"),
];

/// What the mouse does on the canvas.
const MOUSE: &[(&str, &str)] = &[
    ("Click", "Select"),
    ("Shift+click", "Add to the selection"),
    ("Drag a widget", "Move it"),
    ("Drag a handle", "Resize it"),
    ("Drag a handle, several selected", "Scale them all together"),
    (
        "Alt+drag a handle",
        "Scale the widget and what is inside it",
    ),
    ("Drag empty space", "Select everything in the box"),
    ("Ctrl while dragging", "Ignore snapping"),
    ("Wheel", "Zoom at the pointer"),
    ("Middle drag", "Pan"),
    ("Right click", "Commands for the widget"),
];

impl App {
    /// The guide window, while it is open.
    pub(crate) fn help_window(&mut self, ctx: &egui::Context) {
        if !self.help_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Guide")
            .open(&mut open)
            .default_width(520.0)
            .default_height(520.0)
            .vscroll(true)
            .show(ctx, |ui| {
                for (title, rows) in [
                    ("Where things are", WHERE),
                    ("Keys", KEYS),
                    ("Mouse", MOUSE),
                ] {
                    ui.strong(title);
                    egui::Grid::new(title)
                        .striped(true)
                        .num_columns(2)
                        .min_col_width(170.0)
                        .show(ui, |ui| {
                            for (left, right) in rows {
                                ui.label(*left);
                                ui.label(*right);
                                ui.end_row();
                            }
                        });
                    ui.add_space(8.0);
                }
                ui.strong("Preview and the car");
                ui.label(
                    "Preview values are never saved and never sent unless Send to car is \
                     ticked. Upload sends the scene or the rig, not the preview.",
                );
                ui.add_space(4.0);
                ui.strong("Rigs");
                ui.label(
                    "A rig opens every display side by side. Click a display to edit it; \
                     the mode tabs switch them all. Modes, pins and menus are saved by \
                     their own dialogs, apart from Save.",
                );
            });
        self.help_open &= open;
    }
}
