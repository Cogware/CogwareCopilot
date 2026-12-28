// SPDX-License-Identifier: GPL-3.0-only
//! The menu bar and the one row of tools beneath it.

use crate::{
    App, Pane,
    menu::{self, Command},
};

/// The colour of a notice that something is unsaved or going out live.
const NOTICE: egui::Color32 = egui::Color32::from_rgb(255, 190, 80);

impl App {
    /// The menu bar, and under it the tools used while laying a scene out.
    pub(crate) fn toolbar(&mut self, ctx: &egui::Context) {
        let mut command = None;
        let blocked = self.document_blocked();
        let valid = self.preview.error.is_none();
        let has = self.selected.is_some() && valid;
        egui::TopBottomPanel::top("bar").show(ctx, |ui| {
            ui.add_enabled_ui(!blocked, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.menu_button("File", |ui| self.file_menu(ui));
                    ui.menu_button("Edit", |ui| {
                        command = command.or(menu::edit_menu(
                            ui,
                            has,
                            !self.undo.is_empty(),
                            !self.redo.is_empty(),
                        ));
                    });
                    ui.add_enabled_ui(valid, |ui| {
                        ui.menu_button("Add", |ui| command = command.or(menu::add_menu(ui)));
                    });
                    ui.add_enabled_ui(has, |ui| {
                        ui.menu_button("Arrange", |ui| {
                            command = command
                                .or(crate::arrange::arrange_menu(ui, !self.extra.is_empty()));
                        });
                    });
                    ui.menu_button("View", |ui| self.view_menu(ui));
                    ui.menu_button("Cluster", |ui| self.cluster_menu(ui));
                    ui.menu_button("Help", |ui| {
                        if menu::item(ui, true, "Guide and shortcuts", "F1", "") {
                            self.help_open = true;
                        }
                    });
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                        .on_hover_text("Ctrl+Z")
                        .clicked()
                    {
                        command = Some(Command::Undo);
                    }
                    if ui
                        .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                        .on_hover_text("Ctrl+Y")
                        .clicked()
                    {
                        command = Some(Command::Redo);
                    }
                    ui.separator();
                    if ui
                        .button("Fit")
                        .on_hover_text("Show the whole scene.")
                        .clicked()
                    {
                        self.camera.fit();
                    }
                    if ui
                        .button("100%")
                        .on_hover_text("One screen point per scene pixel.")
                        .clicked()
                    {
                        self.camera.actual_size();
                    }
                    ui.separator();
                    ui.checkbox(&mut self.snapping, "Snap").on_hover_text(
                        "Snap to neighbouring edges and centres. Hold Ctrl to move freely.",
                    );
                    ui.add_enabled_ui(self.snapping, |ui| {
                        ui.label("Grid");
                        ui.add(
                            egui::DragValue::new(&mut self.grid)
                                .range(0..=256)
                                .suffix(" px"),
                        )
                        .on_hover_text("0 is no grid.");
                    });
                    self.mode_tabs(ui);
                    ui.separator();
                    self.preview_tools(ui);
                    if self.unsaved() > 0 {
                        ui.separator();
                        ui.colored_label(NOTICE, "Unsaved");
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    command = command.or(self.arrange_strip(ui, has));
                });
            });
        });
        if let Some(command) = command {
            self.run(command);
        }
    }

    /// The tabs that switch every display to another drive mode, when a rig
    /// is open.
    fn mode_tabs(&mut self, ui: &mut egui::Ui) {
        let Some(rig) = &self.rig else { return };
        let mut mode = None;
        ui.separator();
        ui.label(&rig.display().name)
            .on_hover_text(format!("CAN address 0x{:02X}", rig.display().node));
        for (index, name) in rig.rig.modes.iter().enumerate() {
            if ui.selectable_label(index == rig.mode, name).clicked() {
                mode = Some(index);
            }
        }
        if let Some(index) = mode {
            self.set_mode(index);
        }
    }

    /// What drives the gauges in the preview: nothing, values typed by hand,
    /// a sweep, or a drive.
    fn preview_tools(&mut self, ui: &mut egui::Ui) {
        let d = &mut self.driver;
        let now = match (d.enabled, d.sweep, d.driving) {
            (false, ..) => 0,
            (true, true, _) => 2,
            (true, false, true) => 3,
            (true, false, false) => 1,
        };
        let mut pick = now;
        ui.label("Preview");
        for (index, title, hint) in [
            (0, "Off", "Show the values saved in the scene."),
            (1, "Fixed", "Hold the values set in the Values tab."),
            (2, "Sweep", "Run every gauge through its range."),
            (3, "Drive", "Play the engine simulator or a recorded drive."),
        ] {
            ui.selectable_value(&mut pick, index, title)
                .on_hover_text(hint);
        }
        if pick != now {
            d.enabled = pick != 0;
            d.sweep = pick == 2;
            d.driving = pick == 3;
            if pick == 1 {
                self.pane = Pane::Values;
            }
        }
        let moving = self.driver.enabled && (self.driver.sweep || self.driver.driving);
        ui.menu_button("Options", |ui| self.playback_options(ui));
        ui.add_enabled_ui(moving, |ui| {
            ui.checkbox(&mut self.driver.to_car, "Send to car")
                .on_hover_text("Send the preview values over the live connection.")
                .on_disabled_hover_text("Start a sweep or a drive first.");
        });
        if moving && self.driver.to_car {
            let connected = matches!(
                self.monitor.link_state(),
                crate::upload::ui::LinkState::Open { .. }
            );
            ui.colored_label(
                NOTICE,
                if connected {
                    "Sending preview values to the car"
                } else {
                    "Not connected: nothing is being sent"
                },
            );
        }
    }

    /// Everything that belongs to the car rather than to one scene: its
    /// modes, its wiring, its menus and the link to it.
    fn cluster_menu(&mut self, ui: &mut egui::Ui) {
        const NEEDS_RIG: &str = "Open a rig file to set these up.";
        let rig = self.rig.is_some();
        if menu::item(
            ui,
            rig,
            "Drive modes…",
            "",
            if rig { "" } else { NEEDS_RIG },
        ) && let Some(session) = self.rig.as_ref()
        {
            self.modes = Some(crate::modes_ui::ModesDialog::new(session.mode));
        }
        if menu::item(ui, rig, "GPIO pins…", "", if rig { "" } else { NEEDS_RIG })
            && let Some(session) = self.rig.as_ref()
        {
            self.pins_dialog = Some(crate::pins_ui::PinsDialog::new(
                session.active,
                session.display().pins.count(),
            ));
        }
        if menu::item(ui, rig, "Menus…", "", if rig { "" } else { NEEDS_RIG })
            && let Some(session) = self.rig.as_ref()
        {
            let names: Vec<String> = session.rig.menus.iter().map(|m| m.name.clone()).collect();
            self.menus_dialog = Some(crate::menus_ui::MenusDialog::new(
                &session.text,
                &names,
                &session.rig.modes,
            ));
        }
        ui.separator();
        if menu::item(
            ui,
            true,
            "Check…",
            "",
            "List what is wrong in every display and mode before it goes to the car.",
        ) {
            self.check = Some(self.check_all());
        }
        if menu::item(
            ui,
            true,
            "Set up a board…",
            "",
            "Put this car on a display board: write its SD card, or flash it over a cable.",
        ) {
            let display = self.rig.as_ref().map_or(0, |s| s.active);
            self.card = Some(crate::card::CardDialog::new(display));
        }
        if menu::item(ui, true, "Connections…", "", "") {
            self.monitor.open();
        }
        if menu::item(ui, true, "Upload…", "", "") {
            self.open_upload();
        }
    }

    fn view_menu(&mut self, ui: &mut egui::Ui) {
        for (title, pane) in [
            ("Properties", Pane::Props),
            ("Source", Pane::Source),
            ("Values", Pane::Values),
        ] {
            if ui.selectable_label(self.pane == pane, title).clicked() {
                self.pane = pane;
                ui.close_menu();
            }
        }
        ui.separator();
        ui.label("Interface size");
        let mut scale = ctx_scale(ui.ctx());
        if ui
            .add(egui::Slider::new(&mut scale, 80.0..=160.0).suffix("%"))
            .changed()
        {
            ui.ctx().set_zoom_factor(scale / 100.0);
        }
        if ui.button("Reset interface size").clicked() {
            ui.ctx().set_zoom_factor(1.0);
        }
    }
}

fn ctx_scale(ctx: &egui::Context) -> f32 {
    ctx.zoom_factor() * 100.0
}
