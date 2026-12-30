// SPDX-License-Identifier: GPL-3.0-only
//! A scene saved elsewhere keeps its fonts.

use std::path::PathBuf;

use crate::App;

/// An example opened as the menu opens it, and an empty folder to save it in.
fn opened(label: &str, test: &str) -> (App, PathBuf) {
    let (label, _, files) = crate::EXAMPLES
        .iter()
        .find(|(l, _, _)| l.contains(label))
        .expect("the example");
    let mut app = App::new(None, &[]);
    app.open_example(label, files);
    let dir = std::env::temp_dir().join(format!("copilot-assets-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    (app, dir)
}

fn clear(app_was_at: Option<PathBuf>, dir: &std::path::Path) {
    if let Some(unpacked) = app_was_at.as_ref().and_then(|p| p.parent()) {
        std::fs::remove_dir_all(unpacked).expect("remove the unpacked example");
    }
    std::fs::remove_dir_all(dir).expect("remove the folder");
}

#[test]
fn a_scene_saved_in_another_folder_takes_its_fonts() {
    let (mut app, dir) = opened("C4", "fonts");
    let unpacked = app.path.clone();
    assert!(app.write_scene(&dir.join("mine.scene")), "{}", app.status);
    app.reload();
    assert!(app.preview.missing.is_empty(), "{:?}", app.preview.missing);
    assert!(dir.join("fonts/c4-18.cpfn").exists());
    clear(unpacked, &dir);
}

#[test]
fn a_different_font_already_in_the_folder_is_kept_and_said() {
    let (mut app, dir) = opened("C4", "clash");
    let unpacked = app.path.clone();
    std::fs::create_dir_all(dir.join("fonts")).expect("fonts folder");
    std::fs::write(dir.join("fonts/c4-18.cpfn"), b"another scene's").expect("font");
    assert!(app.write_scene(&dir.join("mine.scene")));
    assert_eq!(
        std::fs::read(dir.join("fonts/c4-18.cpfn")).expect("still there"),
        b"another scene's"
    );
    assert!(app.status.contains("c4-18.cpfn"), "{}", app.status);
    clear(unpacked, &dir);
}
