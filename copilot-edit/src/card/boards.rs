// SPDX-License-Identifier: GPL-3.0-only
//! The boards a card can be made for: the ones the editor carries a kernel
//! for, and the user's own, each one board file in a folder of theirs.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use copilot::board::{BoardError, Level, MAX_GPIO, MAX_PINS};

use super::package::{self, Flash};
use super::{BOARDS, Embedded};

/// The bundled board whose kernel a board of the user's own is given: the
/// one built with no board's features.
const GENERIC: &str = "zero-2w";

/// How a board gets its firmware and the car's files.
#[derive(Clone)]
pub(crate) enum Install {
    /// A Raspberry Pi boot card, written whole.
    Card {
        /// The kernel that runs on it.
        kernel: Cow<'static, [u8]>,
        /// The `config.txt` it boots with, before the panel's mode is added.
        config: Cow<'static, str>,
    },
    /// Over a cable, by a command its package supplies.
    Flash(Flash),
}

/// A board the editor can set up.
#[derive(Clone)]
pub(crate) struct Board {
    /// Its folder, or its file's name without the extension.
    pub id: String,
    /// What a person calls it.
    pub title: String,
    /// Its board file; empty for a board that has none.
    pub text: String,
    /// The file or folder it was read from, when it is the user's own.
    pub own: Option<PathBuf>,
    /// How it is installed.
    pub install: Install,
    /// The size of its panel, when that is fixed.
    pub display: Option<(u32, u32)>,
}

impl Board {
    /// What a person calls it.
    pub(crate) fn title(&self) -> String {
        self.title.clone()
    }

    /// How many logical pins it carries, when its file says.
    pub(crate) fn pins(&self) -> Option<usize> {
        let board = copilot::board::parse(&self.text).ok()?;
        Some(board.pins?.as_slice().len())
    }

    /// Whether it is a package: a folder with its own way of installing.
    pub(crate) fn is_package(&self) -> bool {
        self.own.as_deref().is_some_and(Path::is_dir)
    }
}

/// The `name` a board file gives.
fn name_in(text: &str) -> Option<String> {
    let doc = copilot::scene::parse(text).ok()?;
    doc.get("name")?.as_str().map(str::to_owned)
}

/// One of a bundled board's files.
fn bundled(files: &'static [Embedded], name: &str) -> Option<&'static [u8]> {
    files.iter().find(|f| f.0 == name).map(|f| f.1)
}

/// The kernel and `config.txt` in a bundled board's folder.
fn boot_of(files: &'static [Embedded]) -> Option<(&'static [u8], &'static str)> {
    let config = core::str::from_utf8(bundled(files, "config.txt")?).ok()?;
    Some((bundled(files, "kernel8.img")?, config))
}

/// Where the user's own boards are kept.
pub(crate) fn folder() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    if let Some(dir) = var("COPILOT_BOARDS") {
        return Some(dir.into());
    }
    let base = var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| var("HOME").map(|home| Path::new(&home).join(".config")))
        .or_else(|| var("APPDATA").map(PathBuf::from))?;
    Some(base.join("copilot").join("boards"))
}

/// The board files in `dir`, by file name.
fn own_in(dir: &Path) -> Vec<(String, PathBuf, String)> {
    let mut out: Vec<(String, PathBuf, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        })
        .filter_map(|p| {
            let id = p.file_stem()?.to_str()?.to_string();
            let text = std::fs::read_to_string(&p).ok()?;
            Some((id, p, text))
        })
        .collect();
    out.sort();
    out
}

/// The packages in `dir`: each folder holding a manifest. One that cannot
/// be read is left out here and explained by the boards window.
fn packages_in(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join(package::MANIFEST).is_file())
        .collect();
    out.sort();
    out
}

/// The packages in the user's folder that cannot be used, and why.
pub(crate) fn broken_packages() -> Vec<(String, String)> {
    let Some(dir) = folder() else {
        return Vec::new();
    };
    packages_in(&dir)
        .iter()
        .filter_map(|p| {
            Some((
                p.file_name()?.to_string_lossy().to_string(),
                package::read(p).err()?,
            ))
        })
        .collect()
}

/// Every board the editor can set up: the bundled ones, then the user's own
/// board files and packages from `dir`.
pub(crate) fn boards_with(dir: Option<&Path>) -> Vec<Board> {
    let card = |(kernel, config): (&'static [u8], &'static str)| Install::Card {
        kernel: Cow::Borrowed(kernel),
        config: Cow::Borrowed(config),
    };
    let mut out: Vec<Board> = BOARDS
        .iter()
        .filter_map(|(id, files)| {
            let install = card(boot_of(files)?);
            let text = core::str::from_utf8(bundled(files, "board.json")?).ok()?;
            Some(Board {
                id: (*id).to_string(),
                title: name_in(text).unwrap_or_else(|| (*id).to_string()),
                text: text.to_string(),
                own: None,
                install,
                display: None,
            })
        })
        .collect();
    let generic = BOARDS
        .iter()
        .find(|(id, _)| *id == GENERIC)
        .or(BOARDS.first())
        .and_then(|(_, files)| boot_of(files));
    let Some(dir) = dir else {
        return out;
    };
    if let Some(generic) = generic {
        out.extend(own_in(dir).into_iter().map(|(id, path, text)| Board {
            title: name_in(&text).unwrap_or_else(|| id.clone()),
            id,
            text,
            own: Some(path),
            install: card(generic),
            display: None,
        }));
    }
    out.extend(
        packages_in(dir)
            .iter()
            .filter_map(|p| package::read(p).ok()),
    );
    out
}

/// Every board a card can be made for.
pub(crate) fn boards() -> Vec<Board> {
    boards_with(folder().as_deref())
}

/// A board file or a package folder from anywhere, as a board.
pub(crate) fn from_file(path: &Path) -> Result<Board, String> {
    if path.is_dir() {
        return package::read(path);
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Cannot read {}: {e}.", path.display()))?;
    copilot::board::parse(&text).map_err(|e| format!("{}: {}", path.display(), why(&e)))?;
    let generic = boards_with(None).into_iter().next();
    let generic = generic.ok_or("This editor carries no kernel to put beside a board file.")?;
    Ok(Board {
        id: path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
        title: name_in(&text).unwrap_or_default(),
        text,
        own: Some(path.to_path_buf()),
        ..generic
    })
}

/// Why a board file cannot be used, for a person.
pub(crate) fn why(error: &BoardError) -> String {
    match error {
        BoardError::Parse(e) => format!("It is not well formed: {e:?}."),
        BoardError::NotAnObject => "It is not a board file.".into(),
        BoardError::BadField { field } => format!("Its \"{field}\" is not usable."),
        BoardError::UnknownField(field) => {
            format!("It has a field called \"{field}\", which no board has.")
        }
        BoardError::ZeroDisplay => "Its display has no width or no height.".into(),
        BoardError::TooManyPins(n) => format!("It lists {n} pins; a board has at most {MAX_PINS}."),
        BoardError::GpioOutOfRange { pin, gpio } => {
            format!("Pin {pin} is on GPIO {gpio}; the last GPIO is {MAX_GPIO}.")
        }
        BoardError::DuplicateGpio(gpio) => format!("Two pins are on GPIO {gpio}."),
    }
}

/// A board of the user's own while it is being edited.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Draft {
    /// What a person calls it.
    pub name: String,
    /// The level that lights a lamp.
    pub lamps: Level,
    /// The GPIO each logical pin lands on, logical pin 1 first.
    pub pins: Vec<u8>,
}

impl Draft {
    /// What a board file says, ready to change.
    pub(crate) fn from_text(text: &str) -> Result<Draft, String> {
        let board = copilot::board::parse(text).map_err(|e| why(&e))?;
        Ok(Draft {
            name: name_in(text).unwrap_or_default(),
            lamps: board.lamps,
            pins: board.pins.map_or(Vec::new(), |p| p.as_slice().to_vec()),
        })
    }

    /// The board file this makes. The panel and the role are not here: the
    /// card maker writes both for the card in hand.
    pub(crate) fn text(&self) -> String {
        let mut out = format!(
            "{{\n  \"name\": {},\n\n  \"pins\": [\n",
            crate::pins::quoted(self.name.trim())
        );
        for (n, gpio) in (1..).zip(&self.pins) {
            out += &format!("    {gpio}, // {n}\n");
        }
        let lamps = match self.lamps {
            Level::Low => "low",
            Level::High => "high",
        };
        out + &format!("  ],\n\n  \"lamps\": \"{lamps}\",\n}}\n")
    }

    /// What is wrong with logical pin `index + 1`'s GPIO, if anything is.
    pub(crate) fn pin_problem(&self, index: usize) -> Option<String> {
        let gpio = *self.pins.get(index)?;
        if gpio > MAX_GPIO {
            return Some(format!("The last GPIO is {MAX_GPIO}."));
        }
        if let Some(by) = copilot::board::fixed_use(gpio) {
            return Some(format!("GPIO {gpio} is {by}."));
        }
        let first = self.pins.iter().position(|g| *g == gpio)?;
        (first != index).then(|| format!("Pin {} is on GPIO {gpio} already.", first + 1))
    }

    /// The first thing that stops this board being saved.
    pub(crate) fn problem(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("Give the board a name.".into());
        }
        if self.pins.is_empty() {
            return Some("Add at least one pin.".into());
        }
        (0..self.pins.len()).find_map(|i| {
            self.pin_problem(i)
                .map(|what| format!("Pin {}: {what}", i + 1))
        })
    }

    /// The lowest GPIO nothing uses yet, for a pin just added.
    pub(crate) fn spare_gpio(&self) -> Option<u8> {
        (0..=MAX_GPIO).find(|g| copilot::board::fixed_use(*g).is_none() && !self.pins.contains(g))
    }

    /// The file name this board is kept under: its name in lower case, with
    /// anything but letters and digits as a dash.
    pub(crate) fn file_name(&self) -> String {
        let mut slug = String::new();
        for c in self.name.trim().chars() {
            if c.is_ascii_alphanumeric() {
                slug.push(c.to_ascii_lowercase());
            } else if !slug.ends_with('-') && !slug.is_empty() {
                slug.push('-');
            }
        }
        format!("{}.json", slug.trim_end_matches('-'))
    }

    /// Write this board into `dir`, over `was` when it is an edit of that
    /// file, and return where it went.
    pub(crate) fn save(&self, dir: &Path, was: Option<&Path>) -> Result<PathBuf, String> {
        if let Some(what) = self.problem() {
            return Err(what);
        }
        let name = self.file_name();
        if name == ".json" {
            return Err("The name needs a letter or a digit.".into());
        }
        let path = dir.join(name);
        if path.exists() && was != Some(path.as_path()) {
            return Err(format!("A board is already kept as {}.", path.display()));
        }
        let failed = |e: std::io::Error| format!("Cannot write {}: {e}.", path.display());
        std::fs::create_dir_all(dir).map_err(failed)?;
        std::fs::write(&path, self.text()).map_err(failed)?;
        // A renamed board leaves its old file behind otherwise, and shows twice.
        if let Some(was) = was.filter(|was| *was != path) {
            let _ = std::fs::remove_file(was);
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests;
