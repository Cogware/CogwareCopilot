// SPDX-License-Identifier: GPL-3.0-only
//! A board package: a folder holding `setup.json` and whatever the board
//! needs, for a setup the editor was not built with. The package says how
//! the board is installed, so one flashed over a cable needs no card.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::process::Command;

use copilot::scene::Value;

use super::boards::{Board, Install};

/// The file that makes a folder a package.
pub(crate) const MANIFEST: &str = "setup.json";

/// How a board flashed over a cable is installed: the package's own command.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Flash {
    /// The package's folder, `{board}` in the command.
    pub folder: PathBuf,
    /// The program and its arguments, with `{…}` places to fill.
    pub command: Vec<String>,
    /// Whether the command needs a serial port, `{port}`.
    pub port: bool,
    /// What to tell the person before it runs.
    pub before: Option<String>,
}

/// What the command is told about the car.
pub(crate) struct Car<'a> {
    /// The rig's file name inside that folder.
    pub rig: &'a str,
    /// Which of the rig's displays this board is.
    pub display: &'a str,
    /// That display's address on the bus.
    pub node: u8,
    /// `standalone` or `client`.
    pub role: &'a str,
}

/// The places a command may name.
const PLACES: &[&str] = &["board", "port", "car", "rig", "display", "node", "role"];

/// The first `{name}` in `text` that is not one of [`PLACES`].
fn unknown_place(text: &str) -> Option<&str> {
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after.find('}')?;
        if !PLACES.contains(&&after[..close]) {
            return Some(&after[..close]);
        }
        rest = &after[close + 1..];
    }
    None
}

impl Flash {
    /// The command with its places filled: the port, the folder the car's
    /// files are staged in, and what `facts` says of the car.
    pub(crate) fn argv(&self, port: &str, car: &Path, facts: &Car<'_>) -> Vec<String> {
        let fill = |arg: &String| {
            arg.replace("{board}", &self.folder.to_string_lossy())
                .replace("{port}", port)
                .replace("{car}", &car.to_string_lossy())
                .replace("{rig}", facts.rig)
                .replace("{display}", facts.display)
                .replace("{node}", &facts.node.to_string())
                .replace("{role}", facts.role)
        };
        self.command.iter().map(fill).collect()
    }
}

/// Read the package in `dir` as a board.
pub(crate) fn read(dir: &Path) -> Result<Board, String> {
    let path = dir.join(MANIFEST);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("Cannot read {}: {e}.", path.display()))?;
    let doc = copilot::scene::parse(&text)
        .map_err(|e| format!("{MANIFEST} is not well formed: {e:?}."))?;
    let Value::Object(fields) = &doc else {
        return Err(format!("{MANIFEST} is not a board's setup."));
    };
    // A misspelt field would otherwise be a setting silently not applied.
    const KNOWN: &[&str] = &["name", "install", "display", "port", "before", "flash"];
    if let Some((key, _)) = fields
        .iter()
        .find(|(key, _)| !KNOWN.contains(&key.as_str()))
    {
        return Err(format!(
            "{MANIFEST} has a field called \"{key}\", which no setup has."
        ));
    }
    let word = |key: &str| doc.get(key).and_then(Value::as_str).map(str::to_owned);
    let id = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let display = match doc.get("display") {
        None => None,
        Some(val) => {
            let side = |i: usize| {
                let n = val.as_array()?.get(i)?.as_i64()?;
                u32::try_from(n).ok().filter(|n| *n > 0)
            };
            let size = side(0).zip(side(1));
            Some(size.ok_or(format!("{MANIFEST}: \"display\" is a width and a height."))?)
        }
    };
    let install = match word("install").as_deref() {
        Some("flash") => Install::Flash(flash(dir, &doc)?),
        Some("card") => card(dir)?,
        _ => return Err(format!("{MANIFEST}: \"install\" is \"card\" or \"flash\".")),
    };
    let own_file = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    Ok(Board {
        title: word("name").unwrap_or_else(|| id.clone()),
        id,
        text: own_file("board.json"),
        own: Some(dir.to_path_buf()),
        install,
        display,
    })
}

/// The `flash` half of a manifest.
fn flash(dir: &Path, doc: &Value) -> Result<Flash, String> {
    let command: Vec<String> = doc
        .get("flash")
        .and_then(Value::as_array)
        .and_then(|args| args.iter().map(|a| a.as_str().map(str::to_owned)).collect())
        .filter(|args: &Vec<String>| !args.is_empty())
        .ok_or(format!(
            "{MANIFEST}: \"flash\" is the program to run and its arguments, each in quotes."
        ))?;
    if let Some(place) = command.iter().find_map(|arg| unknown_place(arg)) {
        return Err(format!(
            "{MANIFEST}: the command names {{{place}}}; the places are {{{}}}.",
            PLACES.join("}, {")
        ));
    }
    let port = match doc.get("port").map(Value::as_str) {
        None => command.iter().any(|arg| arg.contains("{port}")),
        Some(Some("serial")) => true,
        Some(Some("none")) => false,
        Some(_) => return Err(format!("{MANIFEST}: \"port\" is \"serial\" or \"none\".")),
    };
    Ok(Flash {
        folder: dir.to_path_buf(),
        command,
        port,
        before: doc.get("before").and_then(Value::as_str).map(str::to_owned),
    })
}

/// A package installed by card: its own kernel and `config.txt`.
fn card(dir: &Path) -> Result<Install, String> {
    let need = |name: &str| {
        std::fs::read(dir.join(name))
            .map_err(|e| format!("The package's {name} cannot be read: {e}."))
    };
    let config = String::from_utf8(need("config.txt")?)
        .map_err(|_| "The package's config.txt is not text.".to_string())?;
    Ok(Install::Card {
        kernel: Cow::Owned(need("kernel8.img")?),
        config: Cow::Owned(config),
    })
}

/// The serial ports a board could be on, for `{port}`.
pub(crate) fn ports() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir("/dev")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.starts_with("ttyACM") || name.starts_with("ttyUSB"))
        .map(|name| format!("/dev/{name}"))
        .collect();
    out.sort();
    out
}

/// Put the car's files in a fresh folder for the command to read.
fn stage(car: &[(String, Vec<u8>)]) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("copilot-car-{}", std::process::id()));
    let failed = |e: std::io::Error| format!("Cannot stage the car's files: {e}.");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(failed)?;
    for (name, bytes) in car {
        std::fs::write(dir.join(name), bytes).map_err(failed)?;
    }
    Ok(dir)
}

/// Run a filled command to its end and return what it printed.
fn run(argv: &[String]) -> Result<String, String> {
    let (program, args) = argv.split_first().ok_or("The package gives no command.")?;
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("Cannot run {program}: {e}."))?;
    let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if out.status.success() {
        return Ok(said(&out.stdout));
    }
    // The end of what it said is where a flasher puts its reason.
    let mut why = said(&out.stderr);
    if why.is_empty() {
        why = said(&out.stdout);
    }
    let tail: Vec<&str> = why.lines().rev().take(6).collect();
    let tail: Vec<&str> = tail.into_iter().rev().collect();
    Err(format!("{program} failed.\n{}", tail.join("\n")))
}

/// Stage the car, run the package's command on it and say what it printed.
pub(crate) fn install(
    flash: &Flash,
    port: &str,
    car: &[(String, Vec<u8>)],
    facts: &Car<'_>,
) -> Result<String, String> {
    let dir = stage(car)?;
    let done = run(&flash.argv(port, &dir, facts));
    let _ = std::fs::remove_dir_all(&dir);
    done
}

#[cfg(test)]
mod tests;
