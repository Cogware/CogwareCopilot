// SPDX-License-Identifier: GPL-3.0-only
//! Mode switching against the example rig, without opening a window.

use copilot::rig::Rig;

use super::*;

/// Where the test rig and its scenes are, wherever the crate is built.
fn scenes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate sits inside the workspace")
        .join("copilot/tests/scenes")
}

fn rig() -> Rig {
    let text = std::fs::read_to_string(scenes().join("z31.rig")).expect("the rig must read");
    copilot::rig::parse(&text).expect("the rig must parse")
}

/// What refusing to load a scene says, or `None` when it loaded.
fn refusal(rig: &Rig, node: u8, mode: usize) -> Option<String> {
    scene_for_mode(rig, node, mode, &scenes()).err()
}

#[test]
fn every_mode_of_the_example_rig_loads_the_left_gauge_s_own_scene() {
    let r = rig();
    assert_eq!(r.modes, ["normal", "sport", "track"]);
    for (mode, name) in r.modes.iter().enumerate() {
        let file = format!("gauge-left-{name}.scene");
        assert_eq!(r.scene_path(0x02, mode), Some(file.as_str()));
        let loaded = scene_for_mode(&r, 0x02, mode, &scenes())
            .unwrap_or_else(|e| panic!("mode {name} must load: {e}"));
        assert_eq!(loaded.node, Some(0x02), "{file} must agree about its node");
    }
}

#[test]
fn a_mode_past_the_end_of_the_list_is_reported_rather_than_wrapped() {
    let text = r#"{ "modes": ["only"], "displays": [
        { "name": "x", "node": "0x02", "scenes": { "only": "gauge-left-normal.scene" } }] }"#;
    let r = copilot::rig::parse(text).unwrap();
    assert_eq!(refusal(&r, 0x02, 0), None, "the one mode it has must load");
    assert_eq!(
        refusal(&r, 0x02, 1).as_deref(),
        Some("no scene for node 0x02 in mode ?")
    );
}

#[test]
fn a_node_the_rig_does_not_have_is_reported_rather_than_ignored() {
    assert_eq!(
        refusal(&rig(), 0x7f, 1).as_deref(),
        Some("no scene for node 0x7f in mode sport")
    );
}

#[test]
fn a_scene_s_own_mode_button_names_a_mode_the_rig_lists() {
    // What `{"action":"mode","mode":"track"}` resolves through. A name
    // the rig does not have has to answer None rather than land on 0.
    let r = rig();
    assert_eq!(r.mode_named("track"), Some(2));
    assert_eq!(r.mode_named("rockcrawl"), None);
}

#[test]
fn tab_steps_through_the_modes_and_wraps_at_the_end() {
    assert_eq!(next_mode(0, 3), Some(1));
    assert_eq!(next_mode(1, 3), Some(2));
    assert_eq!(next_mode(2, 3), Some(0));
}

#[test]
fn tab_on_a_single_mode_rig_stays_put() {
    assert_eq!(next_mode(0, 1), Some(0));
}

#[test]
fn tab_with_no_modes_has_nowhere_to_go() {
    assert_eq!(next_mode(0, 0), None);
}
