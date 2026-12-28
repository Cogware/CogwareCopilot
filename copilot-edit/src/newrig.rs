// SPDX-License-Identifier: GPL-3.0-only
//! Starting a whole cluster: a rig file and an empty scene for every display
//! in every drive mode, written into one folder and opened.
//!
//! Nothing is overwritten. A folder that already holds one of the files is
//! refused, since the car those belong to is somebody's finished work.

use std::path::PathBuf;

use crate::App;
use crate::newdoc::{NewDoc, PRESETS, node_field};

/// One display the new cluster will have.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Screen {
    /// What it is called, in the rig and in its scene file names.
    pub name: String,
    /// Its CAN node address.
    pub node: u8,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Whether the panel is round.
    pub round: bool,
    /// How many spare pins it has for lamps and switches.
    pub pins: u8,
}

/// What a new cluster is made of.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct NewRig {
    /// The rig file's name, without its extension.
    pub name: String,
    /// The folder everything is written into.
    pub folder: Option<PathBuf>,
    /// The drive modes, in bus order.
    pub modes: Vec<String>,
    /// The displays.
    pub screens: Vec<Screen>,
    /// Why the last attempt to create it failed.
    pub error: String,
}

impl Default for NewRig {
    fn default() -> Self {
        Self {
            name: "my-car".into(),
            folder: None,
            modes: vec!["normal".into()],
            screens: vec![Screen {
                name: "cluster".into(),
                node: 1,
                width: 2400,
                height: 900,
                round: false,
                pins: 0,
            }],
            error: String::new(),
        }
    }
}

/// A name as it appears in a file name: spaces become dashes.
fn slug(name: &str) -> String {
    name.trim().replace(' ', "-")
}

impl NewRig {
    /// The scene file display `s` shows in `mode`.
    fn scene_name(s: &Screen, mode: &str) -> String {
        format!("{}-{}.scene", slug(&s.name), slug(mode))
    }

    /// Why this cannot be created yet, or `None` when it can.
    pub(crate) fn problem(&self) -> Option<String> {
        let named = |what: &str, name: &str, seen: &[String]| {
            crate::modes::check_name(name, seen)
                .err()
                .map(|e| e.replace("mode", what))
        };
        if let Some(e) = named("cluster", &self.name, &[]) {
            return Some(sentence(&e));
        }
        if self.modes.is_empty() {
            return Some("Add at least one drive mode.".into());
        }
        if self.screens.is_empty() {
            return Some("Add at least one display.".into());
        }
        for (i, mode) in self.modes.iter().enumerate() {
            let seen: Vec<String> = self.modes[..i].iter().map(|m| m.trim().into()).collect();
            if let Some(e) = named("mode", mode, &seen) {
                return Some(sentence(&e));
            }
        }
        for (i, s) in self.screens.iter().enumerate() {
            let seen: Vec<String> = self.screens[..i]
                .iter()
                .map(|s| s.name.trim().into())
                .collect();
            if let Some(e) = named("display", &s.name, &seen) {
                return Some(sentence(&e));
            }
            if s.node == 0 || s.node == 0xFF {
                return Some(format!(
                    "{} needs an address from 0x01 to 0xFE; 0x00 is the master.",
                    s.name.trim()
                ));
            }
            if self.screens[..i].iter().any(|o| o.node == s.node) {
                return Some(format!("Two displays share address 0x{:02X}.", s.node));
            }
        }
        // Different names can still spell one file once spaces are dashes.
        let mut scenes: Vec<String> = Vec::new();
        for s in &self.screens {
            for mode in &self.modes {
                let file = Self::scene_name(s, mode).to_lowercase();
                if scenes.contains(&file) {
                    return Some(format!(
                        "Two scenes would both be saved as {file}. Rename a display or a mode."
                    ));
                }
                scenes.push(file);
            }
        }
        if self.folder.is_none() {
            return Some("Choose a folder to put the files in.".into());
        }
        None
    }

    /// The rig file this describes.
    pub(crate) fn rig_text(&self) -> String {
        let quoted = |s: &str| crate::pins::quoted(s.trim());
        let modes: Vec<String> = self.modes.iter().map(|m| quoted(m)).collect();
        let mut out = format!(
            "{{\n  \"modes\": [{}],\n\n  \"displays\": [\n",
            modes.join(", ")
        );
        for s in &self.screens {
            out += &format!(
                "    {{ \"name\": {}, \"node\": \"0x{:02X}\",\n",
                quoted(&s.name),
                s.node
            );
            if s.pins > 0 {
                out += &format!("      \"gpio\": {},\n      \"pins\": [],\n", s.pins);
            }
            let scenes: Vec<String> = self
                .modes
                .iter()
                .map(|m| format!("{}: {}", quoted(m), quoted(&Self::scene_name(s, m))))
                .collect();
            out += &format!(
                "      \"scenes\": {{ {} }} }},\n",
                scenes.join(",\n                  ")
            );
        }
        out + "  ],\n}\n"
    }

    /// Every file to write, the rig first, as a name and its text.
    pub(crate) fn files(&self) -> Vec<(String, String)> {
        let mut out = vec![(format!("{}.rig", slug(&self.name)), self.rig_text())];
        for s in &self.screens {
            let scene = NewDoc {
                width: s.width,
                height: s.height,
                node: s.node,
                round: s.round,
                ..NewDoc::default()
            }
            .compose();
            out.extend(
                self.modes
                    .iter()
                    .map(|m| (Self::scene_name(s, m), scene.clone())),
            );
        }
        out
    }

    /// Write the files and return the rig's path. Nothing is written if any
    /// of them already exists.
    pub(crate) fn write(&self) -> Result<PathBuf, String> {
        if let Some(problem) = self.problem() {
            return Err(problem);
        }
        let folder = self.folder.as_ref().ok_or("Choose a folder.")?;
        let files = self.files();
        if let Some((name, _)) = files.iter().find(|(name, _)| folder.join(name).exists()) {
            return Err(format!(
                "{name} is already in that folder. Choose an empty one or another name."
            ));
        }
        for (name, text) in &files {
            std::fs::write(folder.join(name), text)
                .map_err(|e| format!("Cannot write {name}: {e}."))?;
        }
        Ok(folder.join(&files[0].0))
    }
}

/// A lower-case reason as a sentence of its own.
fn sentence(reason: &str) -> String {
    let mut chars = reason.chars();
    match chars.next() {
        Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

impl App {
    /// The new-cluster dialog, while it is open.
    pub(crate) fn new_rig_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut spec) = self.new_rig.take() else {
            return;
        };
        let mut open = true;
        let mut go = false;
        let mut cancel = false;
        egui::Window::new("New cluster")
            .collapsible(false)
            .default_width(620.0)
            .vscroll(true)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("new-rig")
                    .num_columns(2)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut spec.name);
                        ui.end_row();
                        ui.label("Folder");
                        ui.horizontal(|ui| {
                            if ui.button("Choose…").clicked()
                                && let Some(folder) = rfd::FileDialog::new().pick_folder()
                            {
                                spec.folder = Some(folder);
                            }
                            match &spec.folder {
                                Some(folder) => ui.label(folder.display().to_string()),
                                None => ui.weak("Not chosen"),
                            };
                        });
                        ui.end_row();
                    });
                ui.add_space(6.0);
                ui.strong("Drive modes");
                ui.weak("Each display gets its own scene for every mode. More can be added later.");
                let mut drop = None;
                let only = spec.modes.len() == 1;
                for (i, mode) in spec.modes.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(mode).desired_width(180.0));
                        if ui.add_enabled(!only, egui::Button::new("Remove")).clicked() {
                            drop = Some(i);
                        }
                    });
                }
                if let Some(i) = drop {
                    spec.modes.remove(i);
                }
                if ui.button("Add mode").clicked() {
                    spec.modes.push(format!("mode {}", spec.modes.len() + 1));
                }
                ui.add_space(6.0);
                ui.strong("Displays");
                screens(ui, &mut spec.screens);
                ui.separator();
                let problem = spec.problem();
                if let Some(problem) = &problem {
                    ui.weak(problem);
                }
                if !spec.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &spec.error);
                }
                ui.horizontal(|ui| {
                    go = ui
                        .add_enabled(problem.is_none(), egui::Button::new("Create cluster"))
                        .clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
        if go {
            match spec.write() {
                Ok(path) => {
                    self.request_document(crate::document::Action::Open(path));
                    return;
                }
                Err(e) => spec.error = e,
            }
        }
        if open && !cancel {
            self.new_rig = Some(spec);
        }
    }
}

/// The table of displays, one row each.
fn screens(ui: &mut egui::Ui, screens: &mut Vec<Screen>) {
    let mut drop = None;
    let only = screens.len() == 1;
    egui::Grid::new("new-rig-screens")
        .num_columns(7)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            for title in [
                "Name",
                "Address",
                "Width",
                "Height",
                "Shape",
                "Spare pins",
                "",
            ] {
                ui.weak(title);
            }
            ui.end_row();
            for (i, s) in screens.iter_mut().enumerate() {
                ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(150.0));
                node_field(ui, &mut s.node);
                ui.add(egui::DragValue::new(&mut s.width).range(1..=16384));
                ui.add(egui::DragValue::new(&mut s.height).range(1..=16384));
                egui::ComboBox::from_id_salt(("new-rig-shape", i))
                    .selected_text(if s.round { "Round" } else { "Rectangular" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.round, false, "Rectangular");
                        ui.selectable_value(&mut s.round, true, "Round");
                        ui.separator();
                        for (label, (w, h)) in PRESETS {
                            if ui.button(*label).clicked() {
                                (s.width, s.height) = (*w, *h);
                            }
                        }
                    });
                ui.add(egui::DragValue::new(&mut s.pins).range(0..=copilot::gpio::MAX_PINS))
                    .on_hover_text(
                        "Pins for lamps and switches. Set each up under Cluster > GPIO pins.",
                    );
                if ui.add_enabled(!only, egui::Button::new("Remove")).clicked() {
                    drop = Some(i);
                }
                ui.end_row();
            }
        });
    if let Some(i) = drop {
        screens.remove(i);
    }
    if ui.button("Add display").clicked() {
        let node = (1..=0xFE)
            .find(|n| screens.iter().all(|s| s.node != *n))
            .unwrap_or(1);
        screens.push(Screen {
            name: format!("gauge {}", screens.len()),
            node,
            width: 480,
            height: 480,
            round: true,
            pins: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> NewRig {
        let mut spec = NewRig::default();
        spec.modes.push("track day".into());
        spec.screens[0].pins = 12;
        spec.screens.push(Screen {
            name: "left gauge".into(),
            node: 2,
            width: 480,
            height: 480,
            round: true,
            pins: 0,
        });
        spec
    }

    #[test]
    fn the_rig_written_is_one_the_format_accepts() {
        let spec = two();
        let rig = copilot::rig::parse(&spec.rig_text()).unwrap();
        assert_eq!(rig.modes, ["normal", "track day"]);
        assert_eq!(rig.displays[0].pins.count(), 12);
        assert_eq!(rig.displays[1].node, 2);
        assert_eq!(rig.scene_path(2, 1), Some("left-gauge-track-day.scene"));
    }

    #[test]
    fn every_display_gets_a_scene_per_mode_at_its_own_size() {
        let files = two().files();
        let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(
            names,
            [
                "my-car.rig",
                "cluster-normal.scene",
                "cluster-track-day.scene",
                "left-gauge-normal.scene",
                "left-gauge-track-day.scene"
            ]
        );
        let doc = copilot::scene::parse(&files[3].1).unwrap();
        let scene = copilot::scene::build_scene(&doc).unwrap();
        assert_eq!(scene.node, Some(2));
        assert_eq!(rect_of(&scene.tree), (480, 480));
    }

    fn rect_of(tree: &copilot::widget::Tree) -> (u32, u32) {
        let r = tree.get(copilot::widget::ROOT).unwrap().rect;
        (r.size.w, r.size.h)
    }

    #[test]
    fn what_is_missing_is_said_before_anything_is_written() {
        let mut spec = two();
        assert_eq!(
            spec.problem().as_deref(),
            Some("Choose a folder to put the files in.")
        );
        spec.screens[1].node = 1;
        assert_eq!(
            spec.problem().as_deref(),
            Some("Two displays share address 0x01.")
        );
        spec.screens[1].node = 0;
        assert!(
            spec.problem()
                .unwrap()
                .starts_with("left gauge needs an address")
        );
        spec.screens[1].node = 2;
        spec.modes[1] = "normal".into();
        assert_eq!(
            spec.problem().as_deref(),
            Some("There is already a mode called normal.")
        );
    }

    #[test]
    fn two_names_that_spell_one_file_are_caught() {
        let mut spec = two();
        spec.folder = Some(std::env::temp_dir());
        assert_eq!(spec.problem(), None);
        spec.screens[1].name = "Cluster-normal".into();
        spec.modes = vec!["normal".into(), "day".into(), "normal day".into()];
        assert_eq!(
            spec.problem().as_deref(),
            Some(
                "Two scenes would both be saved as cluster-normal-day.scene. Rename a display or a mode."
            )
        );
    }

    #[test]
    fn a_folder_holding_one_of_the_files_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("copilot-newrig-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut spec = two();
        spec.folder = Some(dir.clone());
        let rig = spec.write().unwrap();
        assert!(copilot::rig::parse(&std::fs::read_to_string(&rig).unwrap()).is_ok());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 5);
        assert!(
            spec.write()
                .unwrap_err()
                .starts_with("my-car.rig is already")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
