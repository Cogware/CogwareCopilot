// SPDX-License-Identifier: GPL-3.0-only
//! Making a boot card for a display board: the kernel built for that board,
//! the Raspberry Pi's boot files, a board file saying how it is set up, and
//! the car's rig and scenes, written as one image.

mod boards;
mod boards_ui;
mod cli;
mod drives;
mod fat;
mod flash_ui;
mod package;
mod ui;

pub(crate) use boards::{Board, boards};
pub(crate) use cli::cli;
pub(crate) use ui::CardDialog;

include!(concat!(env!("OUT_DIR"), "/bundle.rs"));

/// The extensions the display firmware reads off a card, besides its own
/// board file.
const CAR_EXTENSIONS: &[&str] = &["scene", "qoi", "cfg", "cpfn"];

/// Whether the board decides its own lamps and modes or asks a server.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Role {
    /// Nothing else on the bus serves it.
    Standalone,
    /// A server on the bus does.
    Client,
}

impl Role {
    /// The word a board file and a package's command use for it.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Role::Standalone => "standalone",
            Role::Client => "client",
        }
    }
}

/// Why a scene of `size` does not fit `board`, when its panel is fixed.
pub(crate) fn wrong_panel(board: &Board, size: (u32, u32)) -> Option<String> {
    let (w, h) = board.display.filter(|panel| *panel != size)?;
    Some(format!(
        "This board's display is {w} × {h} and the scene is {} × {}.",
        size.0, size.1
    ))
}

/// A board file with this card's panel size and role written into it.
pub(crate) fn board_file(template: &str, size: (u32, u32), role: Role) -> Option<String> {
    let text = copilot::scene::set(template, &[], "role", &format!("\"{}\"", role.word()))?;
    let text = copilot::scene::set(&text, &[], "display", &format!("[{}, {}]", size.0, size.1))?;
    copilot::board::parse(&text).ok().map(|_| text)
}

/// A `config.txt` with the panel's mode added, so the firmware grants a
/// framebuffer of exactly the scene's size.
pub(crate) fn config_file(template: &str, size: (u32, u32)) -> String {
    let (w, h) = size;
    format!(
        "{}\n\n# The panel, as the scenes on this card are drawn.\nhdmi_group=2\nhdmi_mode=87\n\
         hdmi_cvt={w} {h} 60 3 0 0 1\nhdmi_force_hotplug=1\nmax_framebuffer_width={w}\n\
         max_framebuffer_height={h}\n",
        template.trim_end()
    )
}

/// The car's own files beside `rig`: the rig itself, every scene, picture
/// and font in its folder, and the atlases in its `fonts` folder.
///
/// A card has one flat directory, so an atlas goes on it under its own name
/// and the folder a scene lists it in is dropped.
pub(crate) fn car_files(rig: &std::path::Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let read = |path: &std::path::Path| {
        let name = path.file_name()?.to_str()?.to_string();
        Some(std::fs::read(path).map(|bytes| (name, bytes)))
    };
    let unreadable = |e: std::io::Error| format!("Cannot read the rig's folder: {e}.");
    let mut out = vec![
        read(rig)
            .ok_or("The rig has no file name.")?
            .map_err(unreadable)?,
    ];
    let folder = rig.parent().unwrap_or(std::path::Path::new("."));
    let wanted = |dir: std::fs::ReadDir, extensions: &[&str]| {
        let mut found: Vec<std::path::PathBuf> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
            })
            .collect();
        found.sort();
        found
    };
    let mut rest = wanted(
        std::fs::read_dir(folder).map_err(unreadable)?,
        CAR_EXTENSIONS,
    );
    // Only the atlases: the typefaces beside them are what they were cut
    // from, and nothing on the display can read one.
    if let Ok(fonts) = std::fs::read_dir(folder.join(crate::outliner::typeface::FOLDER)) {
        rest.extend(wanted(fonts, &["cpfn"]));
    }
    for path in rest {
        out.push(
            read(&path)
                .ok_or("A file's name is not text.")?
                .map_err(unreadable)?,
        );
    }
    Ok(out)
}

/// The image of a card for `board`, set up as `role` with a panel of `size`,
/// carrying `car`.
pub(crate) fn card_image(
    board: &Board,
    role: Role,
    size: (u32, u32),
    car: &[(String, Vec<u8>)],
) -> Result<Vec<u8>, String> {
    let boards::Install::Card { kernel, config } = &board.install else {
        return Err("This board is flashed over a cable, not booted from a card.".into());
    };
    copilot::board::parse(&board.text)
        .map_err(|e| format!("This board's file cannot be used. {}", boards::why(&e)))?;
    let board_json = board_file(&board.text, size, role)
        .ok_or("This board's file cannot take the panel and the setup.")?;
    let config = config_file(config, size);
    // A card short of any one of them is written, read back and never boots.
    if let Some(missing) = ["bootcode.bin", "start.elf", "fixup.dat"]
        .iter()
        .find(|name| !BOOT.iter().any(|(have, _)| have == *name))
    {
        return Err(format!(
            "This editor was built without the Raspberry Pi's {missing}."
        ));
    }
    let mut files: Vec<fat::File<'_>> = BOOT
        .iter()
        .map(|(name, data)| fat::File { name, data })
        .collect();
    files.push(fat::File {
        name: "config.txt",
        data: config.as_bytes(),
    });
    files.push(fat::File {
        name: "kernel8.img",
        data: kernel,
    });
    files.push(fat::File {
        name: "board.json",
        data: board_json.as_bytes(),
    });
    files.extend(car.iter().map(|(name, data)| fat::File { name, data }));
    fat::image(&files).map_err(|e| format!("The card cannot be made: {e}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPLATE: &str = "// The CM3 board.\n{\n  \"name\": \"CM3 daughter board V1\",\n  \"display\": [2400, 900],\n  \"pins\": [26, 19],\n  \"lamps\": \"low\",\n}\n";

    #[test]
    fn the_board_file_takes_the_role_and_the_panel_and_keeps_its_table() {
        let text = board_file(TEMPLATE, (1280, 480), Role::Standalone).unwrap();
        let board = copilot::board::parse(&text).unwrap();
        assert_eq!(board.role, copilot::board::Role::Standalone);
        assert_eq!(board.display, Some(copilot::Size { w: 1280, h: 480 }));
        assert_eq!(board.pins.unwrap().as_slice(), [26, 19]);
        assert!(text.starts_with("// The CM3 board."));
        let client = board_file(&text, (1280, 480), Role::Client).unwrap();
        assert_eq!(
            copilot::board::parse(&client).unwrap().role,
            copilot::board::Role::Client
        );
        assert_eq!(board_file("[]", (1, 1), Role::Client), None);
    }

    #[test]
    fn the_config_asks_for_the_scenes_own_mode() {
        let config = config_file("arm_64bit=1\n\n", (2400, 900));
        assert!(config.starts_with("arm_64bit=1\n\n#"));
        assert!(config.contains("hdmi_cvt=2400 900 60 3 0 0 1\n"));
        assert!(config.ends_with("max_framebuffer_height=900\n"));
    }

    #[test]
    fn the_car_is_its_rig_and_what_sits_beside_it_and_no_other_rig() {
        let dir = std::env::temp_dir().join(format!("copilot-card-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "a.rig",
            "other.rig",
            "x.scene",
            "pic.QOI",
            "notes.txt",
            "board.json",
        ] {
            std::fs::write(dir.join(name), name).unwrap();
        }
        let names: Vec<String> = car_files(&dir.join("a.rig"))
            .unwrap()
            .into_iter()
            .map(|f| f.0)
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(names, ["a.rig", "pic.QOI", "x.scene"]);
    }

    #[test]
    fn the_car_takes_the_atlases_in_its_fonts_folder_and_not_the_typefaces() {
        let dir = std::env::temp_dir().join(format!("copilot-card-fonts-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("fonts")).unwrap();
        for name in ["a.rig", "x.scene", "fonts/din-28.cpfn", "fonts/DIN.ttf"] {
            std::fs::write(dir.join(name), name).unwrap();
        }
        let car = car_files(&dir.join("a.rig")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let names: Vec<&str> = car.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(names, ["a.rig", "x.scene", "din-28.cpfn"]);
        assert_eq!(car[2].1, b"fonts/din-28.cpfn");
    }
}
