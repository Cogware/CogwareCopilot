// SPDX-License-Identifier: GPL-3.0-only
//! The parts of the setup window for a board flashed over a cable.

use super::package::{self, Flash};

/// Which port the board is on, when its package asks for one.
pub(crate) fn port_row(ui: &mut egui::Ui, flash: &Flash, port: &mut String) {
    if !flash.port {
        ui.weak("This board needs no port: its flasher finds it.");
        return;
    }
    let found = package::ports();
    if port.is_empty()
        && let Some(first) = found.first()
    {
        port.clone_from(first);
    }
    egui::ComboBox::from_id_salt("card-port")
        .width(180.0)
        .selected_text(if port.is_empty() {
            "None found"
        } else {
            port.as_str()
        })
        .show_ui(ui, |ui| {
            for name in &found {
                ui.selectable_value(port, name.clone(), name);
            }
        });
    ui.add(egui::TextEdit::singleline(port).desired_width(120.0))
        .on_hover_text("Or type the port, such as COM5.");
}

/// What flashing would do, asked before it does: the package's own note and
/// the command as it will be run. Returns (go, cancel).
pub(crate) fn confirm(ui: &mut egui::Ui, flash: &Flash, argv: &[String]) -> (bool, bool) {
    if let Some(before) = &flash.before {
        ui.label(before);
    }
    ui.weak("This runs the board package's own command:");
    ui.add(egui::Label::new(egui::RichText::new(argv.join(" ")).monospace()).wrap());
    let mut answer = (false, false);
    ui.horizontal(|ui| {
        answer.0 = ui.button("Flash").clicked();
        answer.1 = ui.button("Cancel").clicked();
    });
    answer
}

/// Why the board cannot be flashed yet, if anything stops it.
pub(crate) fn not_ready(flash: &Flash, port: &str) -> Option<&'static str> {
    (flash.port && port.trim().is_empty()).then_some("Plug the board in and pick its port.")
}
