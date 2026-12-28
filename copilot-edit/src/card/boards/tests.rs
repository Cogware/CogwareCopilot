// SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn draft() -> Draft {
    Draft {
        name: "Bench  Pi 3 \"B\"".into(),
        lamps: Level::High,
        pins: vec![26, 19, 4],
    }
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("copilot-boards-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_draft_writes_a_file_the_firmware_reads_back_the_same() {
    let text = draft().text();
    let board = copilot::board::parse(&text).unwrap();
    assert_eq!(board.pins.unwrap().as_slice(), [26, 19, 4]);
    assert_eq!(board.lamps, Level::High);
    assert_eq!(board.display, None);
    assert_eq!(Draft::from_text(&text).unwrap(), draft());
}

#[test]
fn a_pin_on_a_taken_or_repeated_gpio_is_named() {
    let mut d = draft();
    assert_eq!(d.problem(), None);
    d.pins = vec![26, 14, 26, 60];
    assert_eq!(d.pin_problem(0), None);
    assert_eq!(d.pin_problem(1).unwrap(), "GPIO 14 is the console's UART.");
    assert_eq!(d.pin_problem(2).unwrap(), "Pin 1 is on GPIO 26 already.");
    assert_eq!(d.pin_problem(3).unwrap(), "The last GPIO is 53.");
    assert!(d.problem().unwrap().starts_with("Pin 2: "));
    d.pins.clear();
    assert_eq!(d.problem().unwrap(), "Add at least one pin.");
    d.name = "  ".into();
    assert_eq!(d.problem().unwrap(), "Give the board a name.");
}

#[test]
fn a_new_pin_lands_on_a_gpio_nothing_uses() {
    let mut d = draft();
    d.pins = (0..8).collect();
    assert_eq!(d.spare_gpio(), Some(12));
}

#[test]
fn a_board_is_kept_under_its_name_and_never_over_another() {
    let dir = scratch("save");
    let d = draft();
    assert_eq!(d.file_name(), "bench-pi-3-b.json");
    let path = d.save(&dir, None).unwrap();
    assert!(d.save(&dir, None).unwrap_err().contains("already kept"));
    assert_eq!(d.save(&dir, Some(&path)).unwrap(), path);

    let mut renamed = d.clone();
    renamed.name = "Other".into();
    let moved = renamed.save(&dir, Some(&path)).unwrap();
    assert!(!path.exists());
    assert_eq!(moved, dir.join("other.json"));

    let mut nameless = d;
    nameless.name = "???".into();
    assert!(nameless.save(&dir, None).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_users_boards_follow_the_bundled_ones() {
    let dir = scratch("list");
    let path = draft().save(&dir, None).unwrap();
    std::fs::write(dir.join("notes.txt"), "not a board").unwrap();
    let all = boards_with(Some(&dir));
    let own: Vec<&Board> = all.iter().filter(|b| b.own.is_some()).collect();
    // An editor built without a bundle has no kernel to give a board.
    if BOARDS.is_empty() {
        assert!(all.is_empty());
    } else {
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].id, "bench-pi-3-b");
        assert_eq!(own[0].title(), "Bench  Pi 3 \"B\"");
        assert_eq!(own[0].pins(), Some(3));
        assert_eq!(from_file(&path).unwrap().pins(), Some(3));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_refused_file_says_why_in_plain_words() {
    let said = Draft::from_text("{ \"pin\": [1] }").unwrap_err();
    assert_eq!(said, "It has a field called \"pin\", which no board has.");
    let said = Draft::from_text("{ \"pins\": [4, 4] }").unwrap_err();
    assert_eq!(said, "Two pins are on GPIO 4.");
}
