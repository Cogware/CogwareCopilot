// SPDX-License-Identifier: GPL-3.0-only
//! The scene's own settings, shown while nothing is selected.

use copilot::scene::Shape;

use crate::App;
use crate::canvas::committed;

impl App {
    /// The scene's own settings, shown while nothing is selected: the things
    /// that belong to the whole picture rather than to one widget.
    pub(super) fn scene_pane(&mut self, ui: &mut egui::Ui) {
        ui.heading("Scene");
        ui.separator();
        let (w, h) = self.preview.scene_size();
        // `Some(value)` writes the key; `None` takes it off, back to default.
        let mut edit: Option<(&'static str, Option<String>)> = None;
        egui::Grid::new("scene-props")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Display size");
                ui.horizontal(|ui| {
                    ui.monospace(format!("{w} × {h} px"));
                    if ui.small_button("Change size…").clicked() {
                        self.resize_to = Some((w, h));
                    }
                });
                ui.end_row();

                ui.label("CAN address");
                let was = self.preview.node.unwrap_or(0);
                let mut node = was;
                let r = crate::newdoc::node_field(ui, &mut node)
                    .on_hover_text("The display this scene is for. 0x00 and 0xFF are reserved.");
                if committed(&r) && node != was {
                    edit = Some(("node", (node != 0).then(|| format!("\"0x{node:02X}\""))));
                }
                ui.end_row();

                ui.label("Display shape");
                let round = self.preview.shape == Shape::Round;
                let mut pick = round;
                egui::ComboBox::from_id_salt("scene-shape")
                    .selected_text(if round { "Round" } else { "Rectangular" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut pick, false, "Rectangular");
                        ui.selectable_value(&mut pick, true, "Round");
                    });
                if pick != round {
                    edit = Some(("shape", pick.then(|| "\"round\"".to_string())));
                }
                ui.end_row();

                ui.label("Smooth edges")
                    .on_hover_text("Antialiasing for the whole scene. A widget can override it.");
                let mut smooth = self.preview.antialias;
                if ui.checkbox(&mut smooth, "").changed() {
                    edit = Some(("antialias", Some(smooth.to_string())));
                }
                ui.end_row();

                ui.label("Light from")
                    .on_hover_text("Shadows fall away from it; bezels and dials are lit from it.");
                let light = self
                    .preview
                    .tree
                    .as_ref()
                    .map_or(315, |t| t.light().rem_euclid(360));
                let mut from = light;
                egui::ComboBox::from_id_salt("light")
                    .selected_text(light_title(light))
                    .show_ui(ui, |ui| {
                        for (degrees, title) in LIGHTS {
                            ui.selectable_value(&mut from, degrees, title);
                        }
                    });
                if from != light {
                    edit = Some(("light_from", Some(from.to_string())));
                }
                ui.end_row();
            });
        match edit {
            Some((field, Some(value))) => self.set_scene_field(field, &value),
            Some((field, None)) => self.unset_scene_field(field),
            None => {}
        }
    }
}

/// Where the light can be put here, in degrees clockwise from
/// twelve o'clock. Any other angle is written in the scene source.
const LIGHTS: [(i32, &str); 8] = [
    (315, "Top left"),
    (0, "Top"),
    (45, "Top right"),
    (90, "Right"),
    (135, "Bottom right"),
    (180, "Bottom"),
    (225, "Bottom left"),
    (270, "Left"),
];

/// The name of a light direction, or its angle if it is not one of the eight.
fn light_title(degrees: i32) -> String {
    LIGHTS.iter().find(|(at, _)| *at == degrees).map_or_else(
        || format!("{degrees} deg"),
        |(_, title)| (*title).to_string(),
    )
}
