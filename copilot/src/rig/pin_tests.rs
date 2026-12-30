// SPDX-License-Identifier: GPL-3.0-only
//! A display's pins, as the rig declares them.

use super::transition_tests::rig_with;
use super::*;
use crate::gpio::Pin;
use cogware_can::indicators::Indicator;

#[test]
fn a_display_declares_how_many_pins_it_has_and_what_they_are_wired_to() {
    let rig = parse(
        r#"{ "modes": ["a"],
             "displays": [{ "name": "cluster", "node": "0x01",
               "gpio": 8,
               "pins": [{ "pin": 1, "indicator": "TURN_LEFT" },
                        { "pin": 6, "dir": "out", "indicator": "SHIFT_LIGHT" }],
               "scenes": { "a": "s.scene" } }] }"#,
    )
    .unwrap();
    let d = rig.display(0x01).expect("the rig has one");
    assert_eq!(d.pins.count(), 8);
    assert_eq!(d.pins.mapped().len(), 2);
    assert_eq!(
        d.pins.get(1).and_then(Pin::indicator),
        Some(Indicator::TurnLeft)
    );
    assert_eq!(d.pins.dir(6), crate::gpio::Dir::Out);
}

#[test]
fn a_display_that_says_nothing_about_pins_has_none() {
    // The `gpio` and `pins` keys are optional.
    let rig = rig_with("").unwrap();
    assert!(rig.displays[0].pins.is_empty());
}

#[test]
fn a_pin_the_display_does_not_have_names_the_display_that_claimed_it() {
    // The error has to say which screen, or a rig with four of them
    // sends someone hunting through the file.
    let err = parse(
        r#"{ "modes": ["a"],
             "displays": [{ "name": "cluster", "node": "0x01", "gpio": 4,
               "pins": [{ "pin": 9, "indicator": "ABS" }],
               "scenes": { "a": "s.scene" } }] }"#,
    )
    .unwrap_err();
    assert_eq!(
        err,
        RigError::BadPins {
            display: "cluster".into(),
            why: crate::gpio::PinError::BadPin(9)
        }
    );
}

#[test]
fn the_example_rigs_loom_is_wired_to_things_the_spec_has() {
    // The same file anyone is told to open, so the example cannot drift
    // from what the format accepts.
    let rig = parse(include_str!("../../tests/scenes/z31.rig")).unwrap();
    let pins = &rig.display(0x01).expect("the cluster").pins;
    assert_eq!(pins.count(), 8);
    assert_eq!(
        pins.get(1).and_then(Pin::indicator),
        Some(Indicator::TurnLeft)
    );
    assert_eq!(pins.get(3).map(|p| p.active), Some(crate::gpio::Level::Low));
    assert_eq!(pins.get(3).map(|p| p.pull), Some(crate::gpio::Pull::Up));
    assert!(
        pins.get(5).and_then(Pin::action).is_some(),
        "the wheel button"
    );
    assert_eq!(pins.dir(6), crate::gpio::Dir::Out);
    // Only the inputs are this display's to report; the relay is the
    // master telling us, not the other way about.
    assert_eq!(pins.reported().count(), 4);
}

#[test]
fn the_other_displays_in_the_example_declare_no_pins() {
    let rig = parse(include_str!("../../tests/scenes/z31.rig")).unwrap();
    assert!(rig.display(0x02).expect("the map gauge").pins.is_empty());
}
