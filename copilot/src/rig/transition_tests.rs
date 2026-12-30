// SPDX-License-Identifier: GPL-3.0-only
//! How a mode change is drawn, and which mode the bus says to draw.

use super::*;
use crate::render::Edge;

pub(super) fn rig_with(extra: &str) -> Result<Rig, RigError> {
    parse(&alloc::format!(
        r#"{{ "modes": ["a"], {extra}
             "displays": [{{ "name": "x", "node": "0x01",
                             "scenes": {{ "a": "s.scene" }} }}] }}"#
    ))
}

#[test]
fn the_example_rig_names_its_transition() {
    let rig = parse(include_str!("../../tests/scenes/z31.rig")).unwrap();
    assert_eq!(rig.transition, Transition::Slide(Edge::Left));
    assert_eq!(rig.transition_ms, 250);
}

#[test]
fn a_rig_that_names_none_cuts_instantly() {
    // The `transition` key is optional.
    let rig = rig_with("").unwrap();
    assert_eq!(rig.transition, Transition::Cut);
    assert_eq!(rig.transition_ms, 0, "a cut takes no time");
}

#[test]
fn a_transition_without_a_duration_gets_a_usable_one() {
    let rig = rig_with(r#""transition": "wipe-up","#).unwrap();
    assert_eq!(rig.transition, Transition::Wipe(Edge::Up));
    assert!(rig.transition_ms > 0, "a wipe over zero ms is a cut");
}

#[test]
fn a_transition_that_is_not_one_is_refused() {
    assert_eq!(
        rig_with(r#""transition": "dissolve","#),
        Err(RigError::BadTransition("dissolve".into()))
    );
}

/// A three-mode rig, which is the shape `mode_for` has anything to say
/// about.
fn three_modes() -> Rig {
    parse(
        r#"{ "modes": ["normal", "sport", "track"],
             "displays": [{ "name": "cluster", "node": "0x01",
               "scenes": { "normal": "n.scene", "sport": "s.scene",
                           "track": "t.scene" } }] }"#,
    )
    .unwrap()
}

fn bus(mode: u8) -> BusState {
    BusState {
        mode,
        ..BusState::default()
    }
}

#[test]
fn the_mode_the_master_broadcasts_is_the_one_the_rig_shows() {
    let rig = three_modes();
    assert_eq!(rig.mode_for(&bus(0)), Some(0));
    assert_eq!(rig.mode_for(&bus(2)), Some(2));
}

#[test]
fn a_mode_this_rig_does_not_have_is_refused_rather_than_clamped() {
    // A display told to be in a mode it has no scene for should keep
    // showing the one it has, not jump to the last one in the file.
    assert_eq!(three_modes().mode_for(&bus(9)), None);
}

#[test]
fn a_display_can_ask_straight_for_the_scene_the_bus_puts_it_in() {
    let rig = three_modes();
    assert_eq!(rig.scene_for(0x01, &bus(1)), Some("s.scene"));
    assert_eq!(rig.scene_for(0x01, &bus(9)), None, "no such mode");
    assert_eq!(rig.scene_for(0x7f, &bus(0)), None, "no such display");
}

#[test]
fn a_transition_of_the_wrong_type_is_refused_rather_than_read_as_a_cut() {
    for wrong in ["3", "true", r#"["wipe-up"]"#] {
        assert_eq!(
            rig_with(&alloc::format!(r#""transition": {wrong},"#)),
            Err(RigError::BadField {
                field: "transition"
            }),
            "{wrong}"
        );
    }
}

#[test]
fn a_duration_that_is_not_a_whole_number_of_milliseconds_is_refused() {
    for wrong in [r#""250""#, "0.5", "true", "-1", "5000000000"] {
        assert_eq!(
            rig_with(&alloc::format!(
                r#""transition": "wipe-up", "transition_ms": {wrong},"#
            )),
            Err(RigError::BadField {
                field: "transition_ms"
            }),
            "{wrong}"
        );
    }
}

#[test]
fn a_null_transition_or_duration_reads_as_one_left_out() {
    let rig = rig_with(r#""transition": null, "transition_ms": null,"#).unwrap();
    assert_eq!(rig.transition, Transition::Cut);
    assert_eq!(rig.transition_ms, 0);
}
