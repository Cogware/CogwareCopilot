// SPDX-License-Identifier: GPL-3.0-only
//! The card maker's window: which board, how it is set up, which card.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::boards::Install;
use super::drives::{self, Drive};
use super::package;
use super::{Board, Role, flash_ui};
use crate::App;

/// The card maker, while its window is open.
pub(crate) struct CardDialog {
    /// Which of the bundled boards the card is for.
    board: usize,
    /// How the board is set up.
    role: Role,
    /// Which of the rig's displays this board is.
    display: usize,
    /// The cards found when the list was last refreshed.
    drives: Vec<Drive>,
    /// Which of them is chosen.
    drive: usize,
    /// Whether the erase has been asked about and not yet answered.
    confirming: bool,
    /// A write in flight, on its own thread.
    job: Option<Receiver<Result<String, String>>>,
    /// The serial port a flashed board is on.
    port: String,
    /// How the last write or save went.
    outcome: Option<Result<String, String>>,
    /// How many problems Check found when the window opened.
    faults: Option<usize>,
    /// When the cards were last looked for.
    looked: std::time::Instant,
    /// The boards window, while it is open over this one.
    boards: Option<super::boards_ui::BoardsDialog>,
}

impl CardDialog {
    /// The window as it opens, with the cards plugged in now.
    pub(crate) fn new(display: usize) -> Self {
        let mut dialog = Self {
            board: 0,
            role: Role::Standalone,
            display,
            drives: Vec::new(),
            drive: 0,
            confirming: false,
            job: None,
            port: String::new(),
            outcome: None,
            faults: None,
            looked: std::time::Instant::now(),
            boards: None,
        };
        dialog.refresh();
        dialog
    }

    /// The window with the boards window open over it.
    #[cfg(test)]
    pub(crate) fn with_boards(display: usize, describing: bool) -> Self {
        use super::boards_ui::BoardsDialog;
        Self {
            boards: Some(if describing {
                BoardsDialog::describing()
            } else {
                BoardsDialog::default()
            }),
            ..Self::new(display)
        }
    }

    /// The window on the last board in the list, asked whether to go ahead.
    #[cfg(test)]
    pub(crate) fn on_last_board(display: usize) -> Self {
        Self {
            board: usize::MAX,
            confirming: true,
            port: "/dev/ttyACM0".into(),
            ..Self::new(display)
        }
    }

    /// Look for cards again, keeping the chosen one chosen if it is still
    /// there.
    fn refresh(&mut self) {
        let chosen = self.drives.get(self.drive).map(|d| d.device.clone());
        match drives::list() {
            Ok(found) => self.drives = found,
            Err(e) => {
                self.drives.clear();
                self.outcome = Some(Err(e));
            }
        }
        self.drive = self
            .drives
            .iter()
            .position(|d| Some(&d.device) == chosen.as_ref())
            .unwrap_or(0);
        self.looked = std::time::Instant::now();
    }
}

/// How often the window looks for a card by itself.
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// What the car side of the card is: the rig file, and the panel's size.
struct Car {
    rig: std::path::PathBuf,
    size: (u32, u32),
    displays: Vec<String>,
    /// What the rig calls each of the display's pins, pin 1 first.
    wires: Vec<String>,
    /// The chosen display's name and its address on the bus.
    display: (String, u8),
}

impl App {
    /// The rig and the chosen display's size, when a rig is open.
    fn card_car(&self, display: usize) -> Option<Car> {
        let session = self.rig.as_ref()?;
        let display = display.min(session.rig.displays.len().saturating_sub(1));
        let preview = if display == session.active {
            &self.preview
        } else {
            &session.docs[display].preview
        };
        let pins = &session.rig.displays[display].pins;
        let wires = (1..=pins.count())
            .map(|n| match pins.get(n) {
                Some(pin) => {
                    let way = match pin.dir {
                        copilot::gpio::Dir::In => "in",
                        copilot::gpio::Dir::Out => "out",
                    };
                    format!("{}, {way}", pin.label.as_deref().unwrap_or("unnamed"))
                }
                None => "not used".into(),
            })
            .collect();
        Some(Car {
            wires,
            display: (
                session.rig.displays[display].name.clone(),
                session.rig.displays[display].node,
            ),
            rig: session.path.clone(),
            size: preview.scene_size(),
            displays: session
                .rig
                .displays
                .iter()
                .map(|d| d.name.clone())
                .collect(),
        })
    }

    /// The card maker's window.
    pub(crate) fn card_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.card.take() else {
            return;
        };
        if let Some(job) = &d.job {
            match job.try_recv() {
                Ok(done) => {
                    d.outcome = Some(done);
                    d.job = None;
                    d.refresh();
                }
                Err(TryRecvError::Disconnected) => {
                    d.outcome = Some(Err("The write stopped without saying why.".into()));
                    d.job = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let boards = super::boards();
        let car = self.card_car(d.display);
        let unsaved = self.unsaved();
        let busy = d.job.is_some();
        let mut open = true;
        let (mut write, mut save, mut check) = (false, false, false);
        let flash = match boards.get(d.board).map(|b| &b.install) {
            Some(Install::Flash(flash)) => Some(flash.clone()),
            _ => None,
        };
        if d.faults.is_none() && self.rig.is_some() {
            d.faults = Some(self.check_all().iter().filter(|f| f.fault).count());
        }
        // A card pushed in while the window is open shows up by itself.
        if !busy && !d.confirming && flash.is_none() && d.looked.elapsed() >= LOOK_EVERY {
            d.refresh();
        }
        ctx.request_repaint_after(LOOK_EVERY);
        egui::Window::new("Set up a board")
            .id(egui::Id::new("card"))
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .open(&mut open)
            .show(ctx, |ui| {
                if boards.is_empty() {
                    ui.label("This build of the editor carries no kernels.");
                    ui.weak("Run copilot-edit/scripts/bundle-kernels.sh, then build the editor again.");
                    return;
                }
                d.board = d.board.min(boards.len() - 1);
                ui.add_enabled_ui(!busy, |ui| {
                    egui::Grid::new("card-setup")
                        .num_columns(2)
                        .spacing([10.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Display");
                            match &car {
                                Some(car) => {
                                    ui.horizontal(|ui| {
                                        let shown = d.display.min(car.displays.len().saturating_sub(1));
                                        egui::ComboBox::from_id_salt("card-display")
                                            .selected_text(car.displays.get(shown).cloned().unwrap_or_default())
                                            .show_ui(ui, |ui| {
                                                for (i, name) in car.displays.iter().enumerate() {
                                                    ui.selectable_value(&mut d.display, i, name);
                                                }
                                            });
                                        let file = car.rig.file_name().map(|n| n.to_string_lossy().to_string());
                                        ui.weak(format!("{} × {}, from {}", car.size.0, car.size.1, file.unwrap_or_default()));
                                    });
                                }
                                None => {
                                    ui.weak("Open the car's rig first: File > Open, or File > New cluster…");
                                }
                            }
                            ui.end_row();
                            ui.label("Board");
                            ui.horizontal(|ui| {
                                egui::ComboBox::from_id_salt("card-board")
                                    .width(280.0)
                                    .selected_text(boards[d.board].title())
                                    .show_ui(ui, |ui| {
                                        for (i, board) in boards.iter().enumerate() {
                                            ui.selectable_value(&mut d.board, i, board.title());
                                        }
                                    });
                                if ui
                                    .button("Boards…")
                                    .on_hover_text("Describe a board of your own, or add one from a file.")
                                    .clicked()
                                {
                                    d.boards = Some(Default::default());
                                }
                            });
                            ui.end_row();
                            ui.label("Setup");
                            ui.vertical(|ui| {
                                ui.radio_value(&mut d.role, Role::Standalone, "Standalone");
                                ui.weak("No server in the car: this board reads its own switches, decides the lamps and drive mode, and serves any other display on its network.");
                                ui.radio_value(&mut d.role, Role::Client, "With a server");
                                ui.weak("A server on the car's network decides; this board reports to it and shows what comes back.");
                            });
                            ui.end_row();
                            ui.label(if flash.is_some() { "Port" } else { "Card" });
                            ui.horizontal(|ui| {
                                if let Some(flash) = &flash {
                                    flash_ui::port_row(ui, flash, &mut d.port);
                                } else if d.drives.is_empty() {
                                    ui.weak("No SD card found. Put one in a reader.");
                                } else {
                                    d.drive = d.drive.min(d.drives.len() - 1);
                                    egui::ComboBox::from_id_salt("card-drive")
                                        .width(280.0)
                                        .selected_text(d.drives[d.drive].label())
                                        .show_ui(ui, |ui| {
                                            for (i, drive) in d.drives.iter().enumerate() {
                                                ui.selectable_value(&mut d.drive, i, drive.label());
                                            }
                                        });
                                }
                            });
                            ui.end_row();
                        });
                });
                if let Some(car) = car.as_ref().filter(|car| car.displays.len() > 1) {
                    ui.weak(format!("This car has {} displays. Set each board up in turn.", car.displays.len()));
                }
                if let Some(faults) = d.faults.filter(|n| *n > 0) {
                    ui.horizontal(|ui| {
                        let found = if faults == 1 { "Check found 1 problem.".to_string() } else { format!("Check found {faults} problems.") };
                        ui.colored_label(egui::Color32::YELLOW, found);
                        check = ui.button("Check…").clicked();
                    });
                }
                if unsaved > 0 {
                    ui.colored_label(egui::Color32::YELLOW, "Save the scenes first: the card is made from the files.");
                }
                let short = short_of_pins(boards.get(d.board), car.as_ref()).or_else(|| {
                    super::wrong_panel(boards.get(d.board)?, car.as_ref()?.size)
                });
                if let Some(short) = &short {
                    ui.colored_label(ui.visuals().error_fg_color, short);
                }
                ui.separator();
                let ready = car.is_some() && unsaved == 0 && !busy && short.is_none();
                if busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(if flash.is_some() { "Flashing…" } else { "Writing and reading back…" });
                    });
                } else if let (Some(flash), Some(car)) = (&flash, &car) {
                    if d.confirming {
                        let argv = flash.argv(d.port.trim(), std::path::Path::new("{car}"), &car.facts(d.role));
                        let (go, cancel) = flash_ui::confirm(ui, flash, &argv);
                        write = go;
                        d.confirming = !cancel;
                    } else {
                        let wait = flash_ui::not_ready(flash, &d.port);
                        if ui
                            .add_enabled(ready && wait.is_none(), egui::Button::new("Flash board…"))
                            .clicked()
                        {
                            d.confirming = true;
                            d.outcome = None;
                        }
                        if let Some(wait) = wait.filter(|_| ready) {
                            ui.weak(wait);
                        }
                    }
                } else if d.confirming && !d.drives.is_empty() {
                    ui.label(format!("Everything on {} will be erased.", d.drives[d.drive].label()));
                    ui.horizontal(|ui| {
                        write = ui.button("Erase and write").clicked();
                        if ui.button("Cancel").clicked() {
                            d.confirming = false;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(ready && !d.drives.is_empty(), egui::Button::new("Write card…"))
                            .clicked()
                        {
                            d.confirming = true;
                            d.outcome = None;
                        }
                        save = ui
                            .add_enabled(ready, egui::Button::new("Save image…"))
                            .on_hover_text("Write the card's image to a file instead.")
                            .clicked();
                    });
                    if ready && d.drives.is_empty() {
                        ui.weak("Put a card in to write it.");
                    }
                }
                match &d.outcome {
                    Some(Ok(said)) => {
                        ui.label(said);
                    }
                    Some(Err(why)) => {
                        ui.colored_label(ui.visuals().error_fg_color, why);
                    }
                    None => {}
                }
            });
        if (write || save)
            && let Some(car) = &car
            && let Some(board) = boards.get(d.board)
        {
            d.confirming = false;
            if let Install::Flash(flash) = &board.install {
                d.job = Some(start_flash(
                    flash.clone(),
                    d.port.trim().to_string(),
                    car,
                    d.role,
                ));
                d.outcome = None;
            } else {
                d.outcome = match make(board, d.role, car) {
                    Err(why) => Some(Err(why)),
                    Ok(image) if save => save_image(&image),
                    Ok(image) => {
                        let (tx, rx) = channel();
                        let drive = d.drives[d.drive].clone();
                        std::thread::spawn(move || {
                            let done = drives::write(&image, &drive);
                            let _ = tx.send(done.map(|()| {
                            "Written and read back. Take the card out and put it in the board.".into()
                        }));
                        });
                        d.job = Some(rx);
                        None
                    }
                };
            }
        }
        if check {
            self.check = Some(self.check_all());
        }
        if let Some(mut window) = d.boards.take() {
            let wires = car.as_ref().map_or(&[][..], |c| &c.wires);
            let open = window.show(ctx, wires);
            // A board just saved is the one the card is most likely for.
            if let Some(id) = window.saved.take()
                && let Some(at) = super::boards()
                    .iter()
                    .position(|b| b.id == id && b.own.is_some())
            {
                d.board = at;
            }
            if open {
                d.boards = Some(window);
            }
        }
        // A write in flight keeps its window: closing it would hide whether
        // the card can be pulled.
        if open || d.job.is_some() {
            self.card = Some(d);
        }
    }
}

impl Car {
    /// What a board package's command is told about this car.
    fn facts(&self, role: Role) -> package::Car<'_> {
        package::Car {
            rig: self
                .rig
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default(),
            display: &self.display.0,
            node: self.display.1,
            role: role.word(),
        }
    }
}

/// Run a board package's command on this car, on a thread of its own.
fn start_flash(
    flash: package::Flash,
    port: String,
    car: &Car,
    role: Role,
) -> Receiver<Result<String, String>> {
    let (tx, rx) = channel();
    let files = super::car_files(&car.rig);
    let (rig, display, role) = (
        car.facts(role).rig.to_string(),
        car.display.clone(),
        role.word(),
    );
    std::thread::spawn(move || {
        let facts = package::Car {
            rig: &rig,
            display: &display.0,
            node: display.1,
            role,
        };
        let done = files.and_then(|files| package::install(&flash, &port, &files, &facts));
        let _ = tx.send(done.map(|said| match said.lines().last() {
            Some(last) => format!("Flashed. {last}"),
            None => "Flashed.".into(),
        }));
    });
    rx
}

/// Why the display firmware would refuse this rig on this board: it takes
/// no rig that asks for more pins than the board has.
fn short_of_pins(board: Option<&Board>, car: Option<&Car>) -> Option<String> {
    let (has, wants) = (board?.pins()?, car?.wires.len());
    (wants > has).then(|| {
        format!("The rig gives this display {wants} pins and the board has {has}. Pick another board, or take pins off the display in GPIO pins…")
    })
}

/// The image for this board and car.
fn make(board: &Board, role: Role, car: &Car) -> Result<Vec<u8>, String> {
    super::card_image(board, role, car.size, &super::car_files(&car.rig)?)
}

/// Ask where, and put the image there.
fn save_image(image: &[u8]) -> Option<Result<String, String>> {
    let path = rfd::FileDialog::new()
        .set_file_name("card.img")
        .add_filter("Card image", &["img"])
        .save_file()?;
    Some(
        std::fs::write(&path, image)
            .map(|()| format!("Saved {}", path.display()))
            .map_err(|e| format!("Cannot write {}: {e}.", path.display())),
    )
}
