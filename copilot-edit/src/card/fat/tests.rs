// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::process::Command;

fn sample() -> Vec<u8> {
    let kernel: Vec<u8> = (0..70_000u32).map(|i| (i * 7) as u8).collect();
    image(&[
        File {
            name: "bootcode.bin",
            data: b"boot",
        },
        File {
            name: "config.txt",
            data: b"arm_64bit=1\n",
        },
        File {
            name: "kernel8.img",
            data: &kernel,
        },
        File {
            name: "z31-normal.scene",
            data: b"{ \"width\": 1 }",
        },
        File {
            name: "z31-sport.scene",
            data: b"sport",
        },
        File {
            name: "empty.cfg",
            data: b"",
        },
    ])
    .unwrap()
}

/// The volume alone, at its declared size, in a file an outside tool can
/// open.
fn volume_file(image: &[u8], tag: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("copilot-fat-{}-{tag}.img", std::process::id()));
    std::fs::write(&path, &image[VOLUME_AT as usize..]).unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(CARD_BYTES - VOLUME_AT).unwrap();
    path
}

#[test]
fn the_card_has_one_fat32_partition_where_formatters_put_it() {
    let image = sample();
    assert_eq!(&image[510..512], &[0x55, 0xAA]);
    assert_eq!(image[446 + 4], 0x0C);
    assert_eq!(
        u32::from_le_bytes(image[454..458].try_into().unwrap()),
        2048
    );
    let volume = &image[VOLUME_AT as usize..];
    assert_eq!(&volume[82..90], b"FAT32   ");
    // Enough clusters that every reader agrees which FAT this is.
    let tables = u32::from_le_bytes(volume[36..40].try_into().unwrap());
    assert!((PART_SECTORS - RESERVED - 2 * tables) / PER_CLUSTER >= 65_525);
}

#[test]
fn boot_files_keep_the_short_names_the_boot_rom_asks_for() {
    assert_eq!(exact_short("bootcode.bin"), Some(*b"BOOTCODEBIN"));
    assert_eq!(exact_short("start.elf"), Some(*b"START   ELF"));
    assert_eq!(exact_short("z31-normal.scene"), None);
    assert_eq!(&numbered_short("z31-normal.scene", 2), b"Z31-NO~2SCE");
    let image = sample();
    let found = |name: &[u8; 11]| image.windows(11).any(|w| w == name);
    assert!(found(b"BOOTCODEBIN") && found(b"Z31-NO~1SCE") && found(b"Z31-SP~1SCE"));
}

#[test]
fn names_a_card_cannot_hold_are_refused() {
    let file = |name| [File { name, data: b"x" }];
    assert_eq!(image(&file("a/b")), Err(ImageError::BadName("a/b".into())));
    assert_eq!(image(&file("")), Err(ImageError::BadName(String::new())));
    let twice = [
        File {
            name: "A.TXT",
            data: b"",
        },
        File {
            name: "a.txt",
            data: b"",
        },
    ];
    assert_eq!(image(&twice), Err(ImageError::Duplicate("a.txt".into())));
    assert_eq!(
        image(&file("FOO.")),
        Err(ImageError::BadName("FOO.".into()))
    );
}

#[test]
fn many_long_names_with_one_beginning_each_get_a_short_name() {
    let names: Vec<String> = (0..120)
        .map(|i| format!("gauge-{i}-normal.scene"))
        .collect();
    let files: Vec<File<'_>> = names.iter().map(|name| File { name, data: b"x" }).collect();
    let image = image(&files).unwrap();
    let path = volume_file(&image, "many");
    let checked = Command::new("fsck.vfat").arg("-n").arg(&path).output();
    std::fs::remove_file(&path).unwrap();
    // Without the checker the image having been made at all is the test.
    if let Ok(out) = checked {
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
}

#[test]
fn a_file_system_checker_finds_nothing_wrong() {
    let path = volume_file(&sample(), "fsck");
    let run = Command::new("fsck.vfat").arg("-n").arg(&path).output();
    std::fs::remove_file(&path).ok();
    // Not every machine has the checker; the layout tests above still run.
    let Ok(run) = run else { return };
    let said = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{said}");
}

#[test]
fn another_implementation_reads_the_files_back_by_their_long_names() {
    let path = volume_file(&sample(), "mtools");
    let read = |name: &str| {
        Command::new("mtype")
            .arg("-i")
            .arg(&path)
            .arg(format!("::{name}"))
            .output()
    };
    let scene = read("z31-normal.scene");
    let kernel = read("kernel8.img");
    std::fs::remove_file(&path).ok();
    let (Ok(scene), Ok(kernel)) = (scene, kernel) else {
        return;
    };
    assert_eq!(scene.stdout, b"{ \"width\": 1 }");
    let expected: Vec<u8> = (0..70_000u32).map(|i| (i * 7) as u8).collect();
    assert_eq!(kernel.stdout, expected);
}
