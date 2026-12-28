// SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn package(tag: &str, manifest: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("copilot-pkg-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(MANIFEST), manifest).unwrap();
    dir
}

const CAR: Car<'static> = Car {
    rig: "z31.rig",
    display: "water",
    node: 3,
    role: "client",
};

#[test]
fn a_flashed_board_brings_its_own_command() {
    let dir = package(
        "esp",
        r#"{
          // A round gauge on an ESP32-S3.
          "name": "Round gauge S3",
          "install": "flash",
          "display": [240, 240],
          "before": "Hold BOOT while plugging it in.",
          "flash": ["espflash", "flash", "--port", "{port}", "{board}/gauge.bin", "{car}/{rig}", "--node={node}"],
        }"#,
    );
    let board = read(&dir).unwrap();
    assert_eq!(board.title, "Round gauge S3");
    assert_eq!(board.display, Some((240, 240)));
    assert!(board.is_package() && board.pins().is_none());
    let Install::Flash(flash) = &board.install else {
        panic!("not flashed");
    };
    assert!(flash.port);
    assert_eq!(
        flash.before.as_deref(),
        Some("Hold BOOT while plugging it in.")
    );
    let argv = flash.argv("/dev/ttyACM0", Path::new("/tmp/car"), &CAR);
    assert_eq!(argv[3], "/dev/ttyACM0");
    assert_eq!(argv[4], format!("{}/gauge.bin", dir.display()));
    assert_eq!(&argv[5..], ["/tmp/car/z31.rig", "--node=3"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_manifest_that_cannot_work_says_what_is_wrong_with_it() {
    let said = |tag, manifest| {
        let dir = package(tag, manifest);
        let said = read(&dir).err().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        said
    };
    assert!(said("a", r#"{"install": "jtag"}"#).contains("\"card\" or \"flash\""));
    assert!(said("b", r#"{"install": "flash"}"#).contains("the program to run"));
    assert!(said("c", r#"{"install": "flash", "flash": ["x", "{prot}"]}"#).contains("{prot}"));
    assert!(said("d", r#"{"install": "flash", "flash": ["x"], "comand": 1}"#).contains("comand"));
    assert!(
        said(
            "e",
            r#"{"install": "flash", "flash": ["x"], "display": [0, 4]}"#
        )
        .contains("width")
    );
    assert!(said("f", r#"{"install": "card"}"#).contains("config.txt"));
}

#[test]
fn a_probe_flashed_board_asks_for_no_port() {
    let dir = package(
        "stm",
        r#"{"install": "flash", "flash": ["probe-rs", "download", "--chip", "STM32H743ZITx", "{board}/gauge.elf"]}"#,
    );
    let board = read(&dir).unwrap();
    let Install::Flash(flash) = &board.install else {
        panic!("not flashed");
    };
    assert!(!flash.port);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_command_is_run_on_the_cars_staged_files_and_its_failure_is_told() {
    let dir = package(
        "run",
        r#"{"install": "flash", "flash": ["sh", "-c", "cat \"$0\"", "{car}/{rig}"]}"#,
    );
    let Install::Flash(flash) = read(&dir).unwrap().install else {
        panic!("not flashed");
    };
    let car = [("z31.rig".to_string(), b"the rig".to_vec())];
    assert_eq!(install(&flash, "", &car, &CAR).unwrap(), "the rig");

    let failing = Flash {
        command: vec![
            "sh".into(),
            "-c".into(),
            "echo no chip found >&2; exit 2".into(),
        ],
        ..flash.clone()
    };
    assert_eq!(
        install(&failing, "", &car, &CAR).unwrap_err(),
        "sh failed.\nno chip found"
    );
    let absent = Flash {
        command: vec!["copilot-no-such-flasher".into()],
        ..flash
    };
    assert!(
        install(&absent, "", &car, &CAR)
            .unwrap_err()
            .starts_with("Cannot run")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_example_packages_in_the_docs_are_ones_the_editor_takes() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/board-examples");
    for name in ["esp32-round-gauge", "stm32-gauge"] {
        let board = read(&examples.join(name)).unwrap();
        assert!(matches!(board.install, Install::Flash(_)), "{name}");
        assert!(board.display.is_some(), "{name}");
    }
    // The card example carries no kernel, which is what it is told.
    let said = read(&examples.join("pi-carrier")).err().unwrap();
    assert!(said.contains("config.txt"), "{said}");
}
