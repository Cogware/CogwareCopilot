// SPDX-License-Identifier: GPL-3.0-only
//! Tests for typefaces, cut from the Hack the editor's own interface ships.

use std::path::PathBuf;

use super::*;

const SCENE: &str = r##"{"width":400,"height":200,"root":{"type":"panel","rect":[0,0,400,200],"name":"root","children":[
{"type":"label","rect":[10,10,100,30],"name":"one","text":"OIL","scale":1},
{"type":"label","rect":[10,50,100,30],"name":"two","text":"TEMP","font":"hack-16"},
{"type":"bar","rect":[200,50,50,100],"name":"beside"}]}}"##;

/// The TrueType file the compiled-in Hack atlases were cut from.
fn hack() -> Vec<u8> {
    egui::FontDefinitions::default().font_data["Hack"]
        .font
        .to_vec()
}

fn cut(size: u16) -> Cut {
    Cut {
        face: "hack-ttf".into(),
        size,
        width: 100,
        bold: 0,
    }
}

/// An empty folder of this test's own, with Hack beside it to pick, and an
/// editor on [`SCENE`] saved there with `name` selected.
fn saved(test: &str, name: &str) -> (PathBuf, PathBuf, App) {
    let dir = std::env::temp_dir().join(format!("copilot-face-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("elsewhere")).unwrap();
    let ttf = dir.join("elsewhere/Hack-Regular.ttf");
    std::fs::write(&ttf, hack()).unwrap();
    let mut a = crate::tests::app(SCENE, name);
    a.path = Some(dir.join("t.scene"));
    (dir, ttf, a)
}

fn font_of(a: &App, name: &str) -> String {
    let tree = a.preview.tree.as_ref().unwrap();
    let Kind::Label { font, .. } = tree.get(tree.find(name).unwrap()).unwrap().kind else {
        panic!("`{name}` is not a label");
    };
    copilot::font::name_of(font, &a.preview.font_files)
        .unwrap()
        .to_string()
}

#[test]
fn the_shared_converter_cuts_what_the_command_line_cut() {
    for (name, atlas) in copilot::font::BUILTIN.iter().take(4) {
        let size = Cut::parse(name).expect("hack-16 reads as a cut").size;
        let how = fontconv::Settings {
            size: f32::from(size),
            ..fontconv::Settings::default()
        };
        let made = fontconv::convert(&hack(), &how).unwrap();
        assert!(made.bytes == *atlas, "{name} differs");
        assert_eq!(made.clipped, 0);
    }
}

#[test]
fn a_cut_reads_back_from_its_name() {
    let plain = cut(38);
    assert_eq!(plain.name(), "hack-ttf-38");
    let all = Cut {
        face: "din-1451-b2".into(),
        size: 38,
        width: 70,
        bold: 1,
    };
    assert_eq!(all.name(), "din-1451-b2-38-w70-b1");
    let bold = Cut {
        bold: 3,
        ..plain.clone()
    };
    for c in [plain, all, bold] {
        assert_eq!(Cut::parse(&c.name()), Some(c));
    }
    for other in [
        "legend",
        "hack",
        "hack-038",
        "hack-ttf-38-w100",
        "hack-ttf-38-b9",
        "-38",
        "x-2",
    ] {
        assert_eq!(Cut::parse(other), None, "{other}");
    }
}

#[test]
fn a_face_is_named_for_its_file() {
    assert_eq!(face_of(Path::new("/x/Michroma-Regular.ttf")), "michroma");
    assert_eq!(
        face_of(Path::new("DIN 1451 Std_Bold.OTF")),
        "din-1451-std-bold"
    );
    assert_eq!(face_of(Path::new("---.ttf")), "face");
    assert_eq!(face_of(Path::new("Hack-Regular.ttf")), "hack-ttf");
    assert_eq!(face_of(Path::new("Hack-Bold.ttf")), "hack-bold-ttf");
}

#[test]
fn picking_a_typeface_writes_the_atlas_lists_it_and_undoes_in_one_step() {
    let (dir, ttf, mut a) = saved("pick", "one");
    assert_eq!(a.typeface_shown(0), Shown::Plain { size: 24 });
    assert_eq!(a.typeface_shown(1), Shown::Plain { size: 16 });
    a.set_typeface(&ttf, &cut(20)).unwrap();

    let atlas = std::fs::read(dir.join("fonts/hack-ttf-20.cpfn")).unwrap();
    let font = copilot::font::Font::parse(&atlas).unwrap();
    assert!(font.is_proportional());
    assert_eq!(
        std::fs::read(dir.join("fonts/Hack-Regular.ttf")).unwrap(),
        hack()
    );
    assert!(
        a.text.contains(r#""fonts": ["fonts/hack-ttf-20.cpfn"]"#),
        "{}",
        a.text
    );
    assert_eq!(font_of(&a, "one"), "hack-ttf-20");
    assert_eq!(font_of(&a, "two"), "hack-16");
    assert!(a.preview.missing.is_empty(), "{:?}", a.preview.missing);
    let Some(Kind::Label { font, .. }) = a.selected.and_then(|id| {
        let tree = a.preview.tree.as_ref()?;
        Some(tree.get(id)?.kind.clone())
    }) else {
        panic!("the label is still selected");
    };
    assert_eq!(
        a.typeface_shown(font),
        Shown::Made {
            cut: cut(20),
            source: dir.join("fonts/Hack-Regular.ttf")
        }
    );

    // The compiled-in Hack is nobody's cut, whatever is in the folder.
    assert_eq!(a.typeface_shown(1), Shown::Plain { size: 16 });
    assert_eq!(made(9, &["hack-ttf-20.cpfn".to_string()]), None);

    a.undo();
    assert_eq!(a.text, SCENE);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_atlas_already_there_is_used_and_listed_once() {
    let (dir, ttf, mut a) = saved("reuse", "one");
    a.set_typeface(&ttf, &cut(20)).unwrap();
    // Something no cut of Hack at 20 would write, to show it is left alone.
    let marker = copilot::font::BUILTIN[0].1;
    std::fs::write(dir.join("fonts/hack-ttf-20.cpfn"), marker).unwrap();
    let two = a.preview.tree.as_ref().unwrap().find("two").unwrap();
    a.select(Some(two));
    a.set_typeface(&dir.join("fonts/Hack-Regular.ttf"), &cut(20))
        .unwrap();
    assert_eq!(
        std::fs::read(dir.join("fonts/hack-ttf-20.cpfn")).unwrap(),
        marker
    );
    assert_eq!(
        a.text.matches("fonts/hack-ttf-20.cpfn").count(),
        1,
        "{}",
        a.text
    );
    assert_eq!(
        (font_of(&a, "one"), font_of(&a, "two")),
        ("hack-ttf-20".into(), "hack-ttf-20".into())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_selected_label_takes_the_typeface_and_nothing_else_does() {
    let (dir, ttf, mut a) = saved("many", "one");
    for name in ["two", "beside"] {
        let id = a.preview.tree.as_ref().unwrap().find(name).unwrap();
        a.toggle(id);
    }
    let narrow = Cut {
        width: 70,
        bold: 1,
        ..cut(18)
    };
    a.set_typeface(&ttf, &narrow).unwrap();
    assert_eq!(font_of(&a, "one"), "hack-ttf-18-w70-b1");
    assert_eq!(font_of(&a, "two"), "hack-ttf-18-w70-b1");
    assert_eq!(a.text.matches(r#""font""#).count(), 2, "{}", a.text);
    a.undo();
    assert_eq!(a.text, SCENE);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_scene_never_saved_says_so_and_is_left_alone() {
    let (dir, ttf, mut a) = saved("unsaved", "one");
    a.path = None;
    assert_eq!(a.typeface_shown(0), Shown::Unsaved);
    assert_eq!(a.set_typeface(&ttf, &cut(20)), Err(FaceError::Unsaved));
    assert_eq!(a.text, SCENE);
    assert!(
        FaceError::Unsaved
            .to_string()
            .starts_with("Save the scene first")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cut_that_fails_writes_nothing() {
    let (dir, ttf, mut a) = saved("fails", "one");
    let large = a.set_typeface(&ttf, &cut(120));
    assert!(
        matches!(large, Err(FaceError::TooLarge { size: 120, .. })),
        "{large:?}"
    );
    let junk = dir.join("elsewhere/Junk.ttf");
    std::fs::write(&junk, b"not a font").unwrap();
    let face = Cut {
        face: "junk".into(),
        ..cut(20)
    };
    assert_eq!(
        a.set_typeface(&junk, &face),
        Err(FaceError::NotAFont("Junk.ttf".into()))
    );
    assert_eq!(
        a.set_typeface(&dir.join("elsewhere/Gone.ttf"), &face),
        Err(FaceError::Unreadable("Gone.ttf".into()))
    );
    let beside = a.preview.tree.as_ref().unwrap().find("beside").unwrap();
    a.select(Some(beside));
    assert_eq!(a.set_typeface(&ttf, &cut(20)), Err(FaceError::NoLabel));
    assert!(!dir.join("fonts").exists());
    assert_eq!(a.text, SCENE);
    assert!(a.undo.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scaling_a_label_cuts_its_typeface_at_the_new_size() {
    let (dir, ttf, mut a) = saved("scale", "one");
    a.set_typeface(&ttf, &cut(20)).unwrap();
    let picked = a.text.clone();
    a.scale_selection(150);
    assert_eq!(font_of(&a, "one"), "hack-ttf-30");
    assert!(a.text.contains(r#""scale":1"#), "{}", a.text);
    assert!(dir.join("fonts/hack-ttf-30.cpfn").is_file());
    assert!(a.preview.missing.is_empty(), "{:?}", a.preview.missing);
    a.undo();
    assert_eq!(a.text, picked);

    // Twice as wide and no taller is the same size at twice the width.
    a.apply_rescale(800, 200);
    assert_eq!(font_of(&a, "one"), "hack-ttf-20-w200");
    assert_eq!(font_of(&a, "two"), "hack-16");
    a.undo();
    assert_eq!(a.text, picked);

    // Past what a cell holds the label keeps its atlas and is magnified.
    a.scale_selection(600);
    assert_eq!(font_of(&a, "one"), "hack-ttf-20");
    assert!(a.text.contains(r#""scale":6"#), "{}", a.text);
    assert!(a.status.contains("too large"), "{}", a.status);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_atlas_no_scene_lists_is_noted_and_kept() {
    let (dir, ttf, mut a) = saved("unused", "one");
    a.set_typeface(&ttf, &cut(20)).unwrap();
    a.set_typeface(&ttf, &cut(22)).unwrap();
    let other = SCENE.replace(
        r#"{"width""#,
        r#"{"fonts":["fonts/hack-ttf-22.cpfn"],"width""#,
    );
    std::fs::write(dir.join("other.scene"), other).unwrap();
    assert_eq!(unused_atlases(&dir, None), ["hack-ttf-20"]);
    a.undo();
    a.undo();
    assert_eq!(a.text, SCENE);
    let path = a.path.clone().unwrap();
    assert_eq!(
        unused_atlases(&dir, Some((&path, &a.text))),
        ["hack-ttf-20"]
    );
    let notes: Vec<String> = a
        .check_all()
        .into_iter()
        .map(|f| f.text)
        .filter(|text| text.contains("fonts/"))
        .collect();
    assert_eq!(
        notes,
        ["No scene in this folder uses fonts/hack-ttf-20.cpfn"]
    );
    assert!(dir.join("fonts/hack-ttf-20.cpfn").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}
