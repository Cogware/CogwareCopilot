// SPDX-License-Identifier: GPL-3.0-only
//! The boards window: the boards a card can be made for, and a table to
//! describe one of your own from.

use std::path::PathBuf;

use copilot::board::{Level, MAX_GPIO, MAX_PINS};

use super::boards::{self, Board, Draft, Install};

/// The boards window, while it is open.
#[derive(Default)]
pub(crate) struct BoardsDialog {
    /// Which board in the list is shown.
    chosen: usize,
    /// A board being described, and the file it came from when it has one.
    editing: Option<(Draft, Option<PathBuf>)>,
    /// Whether deleting the shown board has been asked about.
    deleting: bool,
    /// How the last save, import or delete went.
    said: Option<Result<String, String>>,
    /// The id of a board just saved, for the card maker to pick.
    pub(crate) saved: Option<String>,
}

impl BoardsDialog {
    /// The window with a copy of the first board open in its table.
    #[cfg(test)]
    pub(crate) fn describing() -> Self {
        let editing = boards::boards()
            .first()
            .and_then(|b| Draft::from_text(&b.text).ok())
            .map(|draft| (draft, None));
        Self {
            editing,
            ..Self::default()
        }
    }

    /// Draw the window; false once it is closed. `wires` is what the open
    /// rig calls each logical pin, pin 1 first.
    pub(crate) fn show(&mut self, ctx: &egui::Context, wires: &[String]) -> bool {
        let all = boards::boards();
        self.chosen = self.chosen.min(all.len().saturating_sub(1));
        let mut open = true;
        egui::Window::new("Boards")
            .id(egui::Id::new("boards"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(210.0);
                        self.list(ui, &all);
                    });
                    // A separator here would stretch the window to the screen's height.
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_width(380.0);
                        if self.editing.is_some() {
                            self.table(ui, wires);
                        } else if let Some(board) = all.get(self.chosen) {
                            self.summary(ui, board);
                        }
                    });
                });
                match &self.said {
                    Some(Ok(said)) => {
                        ui.separator();
                        ui.label(said);
                    }
                    Some(Err(why)) => {
                        ui.separator();
                        ui.colored_label(ui.visuals().error_fg_color, why);
                    }
                    None => {}
                }
            });
        open
    }

    /// The boards, and the ways to add one.
    fn list(&mut self, ui: &mut egui::Ui, all: &[Board]) {
        ui.add_enabled_ui(self.editing.is_none(), |ui| {
            for (i, board) in all.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(self.chosen == i, board.title())
                        .clicked()
                    {
                        self.chosen = i;
                        self.deleting = false;
                        self.said = None;
                    }
                    ui.weak(if board.own.is_none() {
                        "built in"
                    } else {
                        "yours"
                    });
                });
            }
            ui.add_space(8.0);
            if ui
                .button("Add a board file…")
                .on_hover_text("Take a board.json somebody else made.")
                .clicked()
            {
                self.said = import();
            }
            if ui
                .button("Add a board package…")
                .on_hover_text("A folder with a setup.json: a board with its own firmware and its own way of being installed.")
                .clicked()
            {
                self.said = import_package();
            }
            for (folder, why) in boards::broken_packages() {
                ui.add_space(4.0);
                ui.colored_label(ui.visuals().error_fg_color, format!("{folder} cannot be used"));
                ui.weak(why);
            }
        });
    }

    /// One board as it stands, and what can be done with it.
    fn summary(&mut self, ui: &mut egui::Ui, board: &Board) {
        ui.strong(board.title());
        if board.is_package() {
            self.package(ui, board);
            return;
        }
        let draft = Draft::from_text(&board.text);
        match &draft {
            Ok(draft) => {
                ui.label(format!(
                    "{} pins. Lamps switched {}.",
                    draft.pins.len(),
                    level(draft.lamps)
                ));
                let gpios: Vec<String> = draft.pins.iter().map(u8::to_string).collect();
                ui.weak(format!("On GPIO {}", gpios.join(", ")));
            }
            Err(why) => {
                ui.colored_label(ui.visuals().error_fg_color, why);
            }
        }
        if let Some(path) = &board.own {
            ui.weak(path.display().to_string());
        }
        ui.add_space(8.0);
        if self.deleting {
            ui.label("Delete this board's file?");
            ui.horizontal(|ui| {
                if ui.button("Delete").clicked()
                    && let Some(path) = &board.own
                {
                    self.said = Some(
                        std::fs::remove_file(path)
                            .map(|()| format!("Deleted {}.", board.title()))
                            .map_err(|e| format!("Cannot delete {}: {e}.", path.display())),
                    );
                    self.deleting = false;
                }
                if ui.button("Cancel").clicked() {
                    self.deleting = false;
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            if let Ok(draft) = draft {
                if board.own.is_some() && ui.button("Edit").clicked() {
                    self.editing = Some((draft.clone(), board.own.clone()));
                    self.said = None;
                }
                if ui
                    .button("Copy as a new board")
                    .on_hover_text("Start a board of your own from this one's pins.")
                    .clicked()
                {
                    let name = format!("{} copy", draft.name);
                    self.editing = Some((Draft { name, ..draft }, None));
                    self.said = None;
                }
            }
            if board.own.is_some() && ui.button("Delete…").clicked() {
                self.deleting = true;
            }
        });
    }

    /// A package as it stands: how it installs, and where it is kept.
    fn package(&mut self, ui: &mut egui::Ui, board: &Board) {
        if let Some((w, h)) = board.display {
            ui.label(format!("{w} × {h} display."));
        }
        match &board.install {
            Install::Card { .. } => {
                ui.label("Boots from an SD card, with its own kernel.");
            }
            Install::Flash(flash) => {
                ui.label("Flashed over a cable by its own command:");
                ui.add(
                    egui::Label::new(egui::RichText::new(flash.command.join(" ")).monospace())
                        .wrap(),
                );
            }
        }
        let Some(path) = &board.own else {
            return;
        };
        ui.weak(path.display().to_string());
        ui.add_space(8.0);
        if !self.deleting {
            self.deleting = ui.button("Delete…").clicked();
            return;
        }
        ui.label("Delete this package's folder and everything in it?");
        ui.horizontal(|ui| {
            if ui.button("Delete").clicked() {
                self.said = Some(
                    std::fs::remove_dir_all(path)
                        .map(|()| format!("Deleted {}.", board.title()))
                        .map_err(|e| format!("Cannot delete {}: {e}.", path.display())),
                );
                self.deleting = false;
            }
            if ui.button("Cancel").clicked() {
                self.deleting = false;
            }
        });
    }

    /// The board being described: its name, its lamps and its pin table.
    fn table(&mut self, ui: &mut egui::Ui, wires: &[String]) {
        let Some((draft, was)) = &mut self.editing else {
            return;
        };
        egui::Grid::new("board-facts")
            .num_columns(2)
            .spacing([10.0, 8.0])
            .show(ui, |ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(260.0));
                ui.end_row();
                ui.label("Lamps are switched");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut draft.lamps, Level::Low, level(Level::Low))
                        .on_hover_text("The pin switches the lamp's ground: a low-side switch. The built-in boards do.");
                    ui.radio_value(&mut draft.lamps, Level::High, level(Level::High))
                        .on_hover_text("The pin feeds the lamp or its driver.");
                });
                ui.end_row();
            });
        ui.add_space(6.0);
        ui.weak("For a Pi Zero 2 W, Pi 3 or CM3 with the CAN chip on SPI0. Other boards need their own kernel.");
        ui.weak("The rig numbers a display's pins from 1 (Cluster > GPIO pins…). For each, give the GPIO it reaches on this board: the GPIO number from the schematic, not the header pin.");
        egui::ScrollArea::vertical()
            .max_height(320.0)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
                egui::Grid::new("board-pins")
                    .num_columns(3)
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for i in 0..draft.pins.len() {
                            ui.label(format!("Pin {}", i + 1));
                            ui.add(
                                egui::DragValue::new(&mut draft.pins[i])
                                    .range(0..=MAX_GPIO)
                                    .prefix("GPIO "),
                            );
                            match draft.pin_problem(i) {
                                Some(what) => {
                                    ui.colored_label(ui.visuals().error_fg_color, what);
                                }
                                None => {
                                    ui.weak(wires.get(i).map_or("", String::as_str));
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        ui.horizontal(|ui| {
            let spare = draft.spare_gpio().filter(|_| draft.pins.len() < MAX_PINS);
            if ui
                .add_enabled(spare.is_some(), egui::Button::new("Add a pin"))
                .clicked()
                && let Some(gpio) = spare
            {
                draft.pins.push(gpio);
            }
            if ui
                .add_enabled(!draft.pins.is_empty(), egui::Button::new("Remove last pin"))
                .clicked()
            {
                draft.pins.pop();
            }
        });
        ui.separator();
        let problem = draft.problem();
        let (mut save, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            save = ui
                .add_enabled(problem.is_none(), egui::Button::new("Save board"))
                .on_disabled_hover_text(problem.clone().unwrap_or_default())
                .clicked();
            cancel = ui.button("Cancel").clicked();
            if let Some(what) = &problem {
                ui.weak(what);
            }
        });
        if save {
            let saved = boards::folder()
                .ok_or_else(|| "This computer gives no folder to keep boards in.".to_string())
                .and_then(|dir| draft.save(&dir, was.as_deref()));
            match saved {
                Ok(path) => {
                    let id = path.file_stem().map(|s| s.to_string_lossy().to_string());
                    let all = boards::boards();
                    self.chosen = all
                        .iter()
                        .position(|b| Some(&b.id) == id.as_ref() && b.own.is_some())
                        .unwrap_or(0);
                    self.said = Some(Ok(format!("Saved as {}.", path.display())));
                    self.saved = id;
                    self.editing = None;
                }
                Err(why) => self.said = Some(Err(why)),
            }
        } else if cancel {
            self.editing = None;
        }
    }
}

/// How a lamp level reads in a sentence.
fn level(level: Level) -> &'static str {
    match level {
        Level::Low => "to ground (pin low)",
        Level::High => "to power (pin high)",
    }
}

/// Ask for a board file and copy it in beside the user's others.
fn import() -> Option<Result<String, String>> {
    let from = rfd::FileDialog::new()
        .add_filter("Board file", &["json"])
        .pick_file()?;
    Some(take(&from))
}

/// Copy a usable board file into the user's folder.
fn take(from: &std::path::Path) -> Result<String, String> {
    let board = boards::from_file(from)?;
    let dir = boards::folder().ok_or("This computer gives no folder to keep boards in.")?;
    let to = dir.join(format!("{}.json", board.id));
    if to.exists() {
        return Err(format!("A board is already kept as {}.", to.display()));
    }
    let failed = |e: std::io::Error| format!("Cannot write {}: {e}.", to.display());
    std::fs::create_dir_all(&dir).map_err(failed)?;
    std::fs::write(&to, &board.text).map_err(failed)?;
    Ok(format!("Added {}.", board.title()))
}

/// Ask for a package folder and copy it in beside the user's boards.
fn import_package() -> Option<Result<String, String>> {
    let from = rfd::FileDialog::new().pick_folder()?;
    Some(take_package(&from))
}

/// Copy a usable package into the user's folder.
fn take_package(from: &std::path::Path) -> Result<String, String> {
    let board = boards::from_file(from)?;
    let dir = boards::folder().ok_or("This computer gives no folder to keep boards in.")?;
    let to = dir.join(&board.id);
    if to.exists() {
        return Err(format!("A board is already kept as {}.", to.display()));
    }
    copy_folder(from, &to).map_err(|e| format!("Cannot copy the package: {e}."))?;
    Ok(format!("Added {}.", board.title()))
}

/// Copy a folder and everything under it.
fn copy_folder(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}
