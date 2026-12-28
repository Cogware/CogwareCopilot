// SPDX-License-Identifier: GPL-3.0-only
//! Setting up a board from the command line.

use super::{Role, boards, car_files, card_image, drives, package, wrong_panel};

/// `--card-image OUT`, `--card-write DEVICE` or `--flash [--port PORT]`, with
/// `--board ID|FILE.json|FOLDER [--role standalone|client] [--display NAME]
/// RIG`: setting up a board without the window.
pub(crate) fn cli(args: &[String]) -> Result<(), String> {
    let after = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
    };
    let flashing = args.iter().any(|a| a == "--flash");
    let target = after("--card-write");
    let out = match (after("--card-image"), target) {
        (Some(out), _) => Some(out),
        (None, Some(_)) => None,
        (None, None) if flashing => None,
        (None, None) => return Err("--card-image needs a file to write".into()),
    };
    let all = boards();
    let known = || {
        let ids: Vec<&str> = all.iter().map(|b| b.id.as_str()).collect();
        format!("--board needs a board file or one of: {}", ids.join(", "))
    };
    let board = match after("--board") {
        Some(file) if file.ends_with(".json") || std::path::Path::new(file).is_dir() => {
            boards::from_file(file.as_ref())?
        }
        Some(id) => all
            .iter()
            .find(|b| &b.id == id)
            .cloned()
            .ok_or_else(known)?,
        None => return Err(known()),
    };
    let board = &board;
    let role = match after("--role").map(String::as_str) {
        Some("client") => Role::Client,
        Some("standalone") | None => Role::Standalone,
        Some(other) => return Err(format!("--role is standalone or client, not {other}")),
    };
    let rig_path = args
        .iter()
        .find(|a| a.ends_with(".rig"))
        .map(std::path::PathBuf::from)
        .ok_or("name the car's .rig file")?;
    let read = |p: &std::path::Path| {
        std::fs::read_to_string(p).map_err(|e| format!("cannot read {}: {e}", p.display()))
    };
    let rig = copilot::rig::parse(&read(&rig_path)?).map_err(|e| format!("not a rig: {e:?}"))?;
    let display = match after("--display") {
        Some(name) => rig
            .displays
            .iter()
            .find(|d| &d.name == name)
            .ok_or_else(|| format!("the rig has no display called {name}"))?,
        None => &rig.displays[0],
    };
    if let Some(has) = board
        .pins()
        .filter(|has| usize::from(display.pins.count()) > *has)
    {
        return Err(format!(
            "the rig gives {} {} pins and the board has {has}",
            display.name,
            display.pins.count()
        ));
    }
    let scene_path = rig_path
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .join(&display.scenes[0]);
    let scene = copilot::scene::parse(&read(&scene_path)?).map_err(|e| format!("{e:?}"))?;
    let side = |key: &str| {
        scene
            .get(key)
            .and_then(copilot::scene::Value::as_i64)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("{} has no {key}", scene_path.display()))
    };
    let size = (side("width")?, side("height")?);
    if let Some(wrong) = wrong_panel(board, size) {
        return Err(wrong);
    }
    let car = car_files(&rig_path)?;
    if let boards::Install::Flash(flash) = &board.install {
        if !flashing {
            return Err(format!(
                "{} is flashed over a cable: use --flash",
                board.title()
            ));
        }
        let port = after("--port").map_or("", String::as_str);
        if flash.port && port.is_empty() {
            return Err("this board needs --port".into());
        }
        let facts = package::Car {
            rig: rig_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default(),
            display: &display.name,
            node: display.node,
            role: role.word(),
        };
        println!("{}", package::install(flash, port, &car, &facts)?);
        return Ok(());
    }
    let image = card_image(board, role, size, &car)?;
    if let Some(out) = out {
        std::fs::write(out, &image).map_err(|e| format!("cannot write {out}: {e}"))?;
        println!("{out}: {} bytes for {}", image.len(), board.title());
    }
    if let Some(device) = target {
        let found = drives::list()?;
        let drive = found
            .iter()
            .find(|d| &d.device == device)
            .ok_or_else(|| format!("{device} is not a removable card this computer can see"))?;
        println!("erasing {} for {}", drive.label(), board.title());
        drives::write(&image, drive)?;
        println!("written and read back");
    }
    Ok(())
}
