// SPDX-License-Identifier: GPL-3.0-only
//! Opening a rig, switching display and mode, and what happens to unsaved work.

use super::*;

/// A rig of three displays in two modes, written to a directory of its
/// own. Scene `n` in mode `m` is a panel called "d<n>-<mode>".
fn rig_on_disk() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "copilot-rig-test-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let scene = |node: u8, size: u32, name: &str| {
        format!(
            r#"{{"width":{size},"height":{size},"node":{node},
                 "root":{{"type":"panel","rect":[0,0,{size},{size}],"name":"{name}"}}}}"#
        )
    };
    for (n, node, size) in [(1, 1u8, 200u32), (2, 2, 100), (3, 3, 100)] {
        for mode in ["normal", "sport"] {
            std::fs::write(
                dir.join(format!("d{n}-{mode}.scene")),
                scene(node, size, &format!("d{n}-{mode}")),
            )
            .expect("scene");
        }
    }
    std::fs::write(
        dir.join("test.rig"),
        r#"{"modes":["normal","sport"],"displays":[
            {"name":"one","node":1,"scenes":{"normal":"d1-normal.scene","sport":"d1-sport.scene"}},
            {"name":"two","node":2,"scenes":{"normal":"d2-normal.scene","sport":"d2-sport.scene"}},
            {"name":"three","node":3,"scenes":{"normal":"d3-normal.scene","sport":"d3-sport.scene"}}]}"#,
    )
    .expect("rig");
    dir
}

fn root_name(a: &App) -> String {
    let t = a.preview.tree.as_ref().expect("a tree");
    let doc_root = t.get(copilot::widget::ROOT).unwrap().children[0];
    t.get(doc_root).unwrap().name.clone().unwrap_or_default()
}

#[test]
fn opening_a_rig_parks_every_display_but_the_first() {
    let dir = rig_on_disk();
    let mut a = App::new(None, &[]);
    a.open_rig(dir.join("test.rig"));
    let r = a.rig.as_ref().expect("a rig");
    assert_eq!((r.docs.len(), r.active, r.mode), (3, 0, 0));
    assert_eq!(root_name(&a), "d1-normal");
    assert_eq!(a.preview.scene_size(), (200, 200));
    assert!(r.docs[0].text.is_empty(), "the active slot is parked");
    assert_eq!(r.docs[1].preview.node, Some(2));
    assert!(!a.dirty, "{}", a.status);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn activating_another_display_swaps_documents_and_drops_the_selection() {
    let dir = rig_on_disk();
    let mut a = App::new(None, &[]);
    a.open_rig(dir.join("test.rig"));
    a.selected = a.preview.tree.as_ref().and_then(|t| t.find("d1-normal"));
    a.text.push(' ');
    a.dirty = true;

    a.activate(2);
    assert_eq!(root_name(&a), "d3-normal");
    assert_eq!(a.preview.scene_size(), (100, 100));
    assert!(a.selected.is_none(), "a selection names the old tree");
    assert!(!a.dirty, "the third display was never touched");
    let r = a.rig.as_ref().expect("a rig");
    assert_eq!(r.active, 2);
    assert!(
        r.docs[0].dirty,
        "the first display's edit is parked with it"
    );
    assert!(r.docs[0].text.ends_with(' '));
    assert!(r.docs[2].text.is_empty(), "the active slot is parked");

    // Back again, and the edit is still there.
    a.activate(0);
    assert!(a.dirty && a.text.ends_with(' '));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_mode_switch_reloads_every_display_and_asks_first_while_dirty() {
    let dir = rig_on_disk();
    let mut a = App::new(None, &[]);
    a.open_rig(dir.join("test.rig"));
    a.dirty = true;
    a.set_mode(1);
    assert_eq!(a.rig.as_ref().unwrap().mode, 0, "{}", a.status);
    // Not a refusal and not a dead click: a question, for the prompt.
    assert_eq!(a.switching, Some(1));

    a.dirty = false;
    a.switching = None;
    a.set_mode(1);
    let r = a.rig.as_ref().unwrap();
    assert_eq!(r.mode, 1);
    assert_eq!(root_name(&a), "d1-sport");
    assert!(
        r.docs[1].path.as_ref().unwrap().ends_with("d2-sport.scene"),
        "{:?}",
        r.docs[1].path
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Both ways through the prompt, from the same starting point: two
/// displays edited, and a mode clicked.
fn asked_to_switch(dir: &std::path::Path) -> App {
    let mut a = App::new(None, &[]);
    a.open_rig(dir.join("test.rig"));
    a.text.push(' ');
    a.dirty = true;
    let parked = &mut a.rig.as_mut().expect("a rig").docs[1];
    parked.text.push(' ');
    parked.dirty = true;
    a.set_mode(1);
    assert_eq!(a.switching, Some(1), "no question was asked");
    assert_eq!(a.unsaved(), 2, "both edits should be counted");
    a
}

#[test]
fn switching_without_saving_takes_what_is_on_disk() {
    let dir = rig_on_disk();
    let mut a = asked_to_switch(&dir);

    a.switching = None;
    a.swap_to_mode(1);
    let r = a.rig.as_ref().expect("a rig");
    assert_eq!(r.mode, 1);
    assert_eq!(root_name(&a), "d1-sport");
    assert_eq!(a.unsaved(), 0, "the edits were thrown away, not carried");
    assert!(!a.text.ends_with(' '));
    // And the files they were edits to are as they were.
    let on_disk = std::fs::read_to_string(dir.join("d1-normal.scene")).unwrap();
    assert!(!on_disk.ends_with(' '), "an unsaved edit reached the disk");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn saving_and_switching_writes_every_display_before_it_moves() {
    let dir = rig_on_disk();
    let mut a = asked_to_switch(&dir);

    a.save_and_switch(1);
    assert!(a.switching.is_none(), "the question is answered");
    assert_eq!(a.rig.as_ref().expect("a rig").mode, 1, "{}", a.status);
    assert_eq!(root_name(&a), "d1-sport");
    assert_eq!(a.unsaved(), 0);
    // The parked display's edit was written too, not just the visible one.
    for f in ["d1-normal.scene", "d2-normal.scene"] {
        let on_disk = std::fs::read_to_string(dir.join(f)).unwrap();
        assert!(
            on_disk.ends_with(' '),
            "{f} was not saved before the switch"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_switch_that_could_not_save_stays_where_it_is() {
    let dir = rig_on_disk();
    let mut a = asked_to_switch(&dir);
    // A scene that will not parse is refused by `save`, and switching
    // over the top of it would lose the work the prompt exists to keep.
    a.text.push('{');
    a.reload();

    a.save_and_switch(1);
    assert_eq!(a.rig.as_ref().expect("a rig").mode, 0, "{}", a.status);
    assert!(a.status.starts_with("Not switched:"), "{}", a.status);
    assert!(a.dirty, "the edit that could not be written is still here");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_scene_on_the_wrong_node_is_reported_where_it_sits() {
    let dir = rig_on_disk();
    // Put display three's scene where display two's should be.
    std::fs::copy(dir.join("d3-normal.scene"), dir.join("d2-normal.scene")).unwrap();
    let mut a = App::new(None, &[]);
    a.open_rig(dir.join("test.rig"));
    let r = a.rig.as_ref().unwrap();
    let err = r.docs[1].preview.error.as_deref().unwrap_or("");
    assert!(err.contains("0x03") && err.contains("0x02"), "{err}");
    assert!(a.preview.error.is_none(), "the first display is fine");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_dummy_values_reach_gauges_only_another_display_shows() {
    // The point of editing a rig at once: one slider per gauge, covering
    // every display. MAP is bound by the left gauge alone, so if the
    // driver only learned the active display it would not be offered at
    // all -- and the cluster's own CLNT would be a second slider for a
    // reading the right gauge also shows.
    let dir = std::env::temp_dir().join(format!("copilot-rig-drive-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for (name, text) in [
        (
            "test.rig",
            include_str!("../../../copilot/tests/scenes/z31.rig"),
        ),
        (
            "z31-normal.scene",
            include_str!("../../../copilot/tests/scenes/z31-normal.scene"),
        ),
        (
            "gauge-left-normal.scene",
            include_str!("../../../copilot/tests/scenes/gauge-left-normal.scene"),
        ),
        (
            "gauge-right-normal.scene",
            include_str!("../../../copilot/tests/scenes/gauge-right-normal.scene"),
        ),
    ] {
        std::fs::write(dir.join(name), text).expect("example");
    }
    // Only the normal mode's files are unpacked, so the rig is trimmed to
    // the one mode rather than pointing at scenes that are not there.
    let rig = std::fs::read_to_string(dir.join("test.rig")).unwrap();
    let one_mode = rig
        .replace(
            r#""modes": ["normal", "sport", "track"]"#,
            r#""modes": ["normal"]"#,
        )
        .replace(r#""sport":  "z31-sport.scene","#, "")
        .replace(r#""track":  "z31-track.scene""#, "")
        .replace(r#""sport":  "gauge-left-sport.scene","#, "")
        .replace(r#""track":  "gauge-left-track.scene""#, "")
        .replace(r#""sport":  "gauge-right-sport.scene","#, "")
        .replace(r#""track":  "gauge-right-track.scene""#, "");
    std::fs::write(dir.join("test.rig"), one_mode).unwrap();

    let mut a = App::new(None, &[]);
    a.open_rig(dir.join("test.rig"));
    assert!(a.rig.is_some(), "{}", a.status);
    assert!(a.preview.error.is_none(), "{:?}", a.preview.error);

    let g = &a.driver.gauges;
    assert!(g.contains_key("RPM"), "the cluster's own: {:?}", g.keys());
    assert!(
        g.contains_key("MAP"),
        "MAP is only on the left gauge, and is missing: {:?}",
        g.keys()
    );
    assert!(g.contains_key("CLNT"), "{:?}", g.keys());
    // The cluster shows coolant in °F over 120..270, the round gauge in
    // °F too; one channel, in °C, spanning what both need.
    let clnt = &g["CLNT"];
    assert!(
        clnt.min < 50.0 && clnt.max > 100.0,
        "the shared range is not in the gauge's own unit: {clnt:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_that_is_not_a_rig_leaves_the_document_alone() {
    let dir = rig_on_disk();
    let mut a = App::new(None, &[]);
    let before = a.text.clone();
    a.open_rig(dir.join("d1-normal.scene"));
    assert!(a.rig.is_none());
    assert_eq!(a.text, before);
    assert!(a.status.contains("not a rig"), "{}", a.status);
    a.open_rig(dir.join("missing.rig"));
    assert!(a.status.contains("Cannot read"), "{}", a.status);
    let _ = std::fs::remove_dir_all(dir);
}
