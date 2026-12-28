// SPDX-License-Identifier: GPL-3.0-only
//! Reading a display's pins from a rig, debouncing its port and driving its outputs.

use super::*;
use crate::scene::parse;

/// Read a display's pins from the fields of a `displays` entry.
fn read(src: &str) -> Result<Pins, PinError> {
    pins(&parse(src).expect("must parse"))
}

fn ok(src: &str) -> Pins {
    read(src).expect("must build")
}

/// Eight pins: the stalks on 1 and 2, a button on 5, a relay on 6.
fn loom() -> Pins {
    ok(r#"{ "gpio": 8, "pins": [
             { "pin": 1, "indicator": "TURN_LEFT", "label": "left stalk" },
             { "pin": 2, "indicator": "TURN_RIGHT" },
             { "pin": 3, "indicator": "HIGH_BEAM", "active": "low", "pull": "up" },
             { "pin": 5, "action": "emit", "name": "horn" },
             { "pin": 6, "dir": "out", "indicator": "SHIFT_LIGHT" } ] }"#)
}

#[test]
fn a_display_that_says_nothing_has_no_pins() {
    let p = ok(r#"{ "name": "x" }"#);
    assert!(p.is_empty());
    assert_eq!(p.count(), 0);
    assert!(p.mapped().is_empty());
}

#[test]
fn the_count_is_all_a_display_needs_to_declare() {
    // "just tell it how many": eight pins, none of them wired to anything
    // yet, and the numbers 1..8 are what the editor offers.
    let p = ok(r#"{ "gpio": 8 }"#);
    assert_eq!(p.count(), 8);
    assert!(p.mapped().is_empty());
    assert_eq!(p.dir(1), Dir::In, "an unassigned pin never drives anything");
    assert_eq!(p.pull(1), Pull::None);
}

#[test]
fn a_pin_carries_everything_a_board_needs_to_set_its_port_up() {
    let p = loom();
    assert_eq!(p.count(), 8);
    assert_eq!(p.mapped().len(), 5);
    let third = p.get(3).expect("pin 3 is wired");
    assert_eq!(third.active, Level::Low);
    assert_eq!(third.pull, Pull::Up);
    assert_eq!(third.dir, Dir::In);
    assert_eq!(
        p.get(1).and_then(|x| x.label.as_deref()),
        Some("left stalk")
    );
}

#[test]
fn a_pin_is_wired_to_a_lamp_or_to_a_button_and_not_to_both() {
    assert_eq!(
        read(r#"{ "gpio": 4, "pins": [{ "pin": 1 }] }"#).unwrap_err(),
        PinError::NotWired(1)
    );
    assert_eq!(
        read(
            r#"{ "gpio": 4, "pins": [
                 { "pin": 1, "indicator": "ABS", "action": "emit", "name": "x" }] }"#
        )
        .unwrap_err(),
        PinError::NotWired(1)
    );
}

#[test]
fn a_pin_past_the_count_fails_on_the_desk() {
    // The commonest mistake there is: a loom drawn for twelve pins put on
    // a board that has eight.
    assert_eq!(
        read(r#"{ "gpio": 8, "pins": [{ "pin": 9, "indicator": "ABS" }] }"#).unwrap_err(),
        PinError::BadPin(9)
    );
    assert_eq!(
        read(r#"{ "gpio": 8, "pins": [{ "pin": 0, "indicator": "ABS" }] }"#).unwrap_err(),
        PinError::BadPin(0),
        "pins are 1..n, so there is no pin zero"
    );
}

#[test]
fn two_entries_cannot_claim_one_pin() {
    assert_eq!(
        read(
            r#"{ "gpio": 8, "pins": [
                 { "pin": 2, "indicator": "ABS" },
                 { "pin": 2, "indicator": "BRAKE" }] }"#
        )
        .unwrap_err(),
        PinError::Duplicate(2)
    );
}

#[test]
fn a_lamp_nobody_has_heard_of_fails_on_the_desk() {
    assert_eq!(
        read(r#"{ "gpio": 4, "pins": [{ "pin": 1, "indicator": "WARP_CORE" }] }"#).unwrap_err(),
        PinError::UnknownIndicator("WARP_CORE".into())
    );
}

#[test]
fn a_level_or_a_pull_that_is_not_one_is_refused() {
    for (field, src) in [
        (
            "active",
            r#"{ "gpio": 4, "pins": [{"pin":1,"indicator":"ABS","active":"middling"}] }"#,
        ),
        (
            "pull",
            r#"{ "gpio": 4, "pins": [{"pin":1,"indicator":"ABS","pull":"sideways"}] }"#,
        ),
        (
            "dir",
            r#"{ "gpio": 4, "pins": [{"pin":1,"indicator":"ABS","dir":"both"}] }"#,
        ),
    ] {
        assert_eq!(
            read(src).unwrap_err(),
            PinError::BadField { field },
            "{field}"
        );
    }
}

#[test]
fn more_pins_than_a_word_holds_is_refused() {
    assert_eq!(read(r#"{ "gpio": 33 }"#).unwrap_err(), PinError::BadCount);
    assert_eq!(ok(r#"{ "gpio": 32 }"#).count(), 32, "a full word is fine");
}

#[test]
fn a_button_pin_fires_the_same_action_a_widget_does() {
    let p = ok(r#"{ "gpio": 4, "pins": [
             { "pin": 1, "action": "menu", "menu": "display", "button": "centre" }] }"#);
    assert_eq!(
        p.get(1).and_then(Pin::action),
        Some(&Action::Menu {
            menu: "display".into(),
            button: crate::menu::Button::Centre
        })
    );
}

#[test]
fn a_button_pin_turning_a_page_has_to_say_which_pager() {
    // A widget may leave it out and mean the nearest one around itself.
    // A pin is not in the tree, so there is nothing to look up from.
    assert_eq!(
        read(r#"{ "gpio": 4, "pins": [{ "pin": 1, "action": "page", "to": "next" }] }"#)
            .unwrap_err(),
        PinError::NoPager(1)
    );
    let p = ok(r#"{ "gpio": 4, "pins": [
             { "pin": 1, "action": "page", "pager": "pages", "to": "next" }] }"#);
    assert!(p.get(1).and_then(Pin::action).is_some());
}

#[test]
fn an_output_cannot_be_wired_to_an_action() {
    // An action is something that happens; there is nothing in one for a
    // pin to be driven from.
    assert_eq!(
        read(
            r#"{ "gpio": 4, "pins": [{ "pin": 1, "dir": "out", "action": "emit", "name": "x" }] }"#
        )
        .unwrap_err(),
        PinError::OutputAction(1)
    );
}

#[test]
fn an_action_the_scene_format_refuses_is_refused_here_too() {
    assert!(matches!(
        read(r#"{ "gpio": 4, "pins": [{ "pin": 1, "action": "explode" }] }"#).unwrap_err(),
        PinError::BadAction(_)
    ));
}

#[test]
fn the_first_word_is_the_port_as_found_rather_than_news() {
    // A car parked with its lights on must not look like somebody just
    // turned them on the moment the display woke up.
    let mut p = loom();
    assert!(p.feed(0b0000_0001, 0).is_empty());
    assert!(p.asserted(1), "and the state is still known");
}

#[test]
fn a_pin_that_settles_reports_once() {
    let mut p = loom();
    p.feed(0, 0);
    assert!(p.feed(0b01, 1_000).is_empty(), "still bouncing");
    let changed = p.feed(0b01, 1_000 + DEBOUNCE_US);
    assert_eq!(changed.len(), 1);
    assert!(changed.contains(1));
    assert!(p.asserted(1));
    assert!(
        p.feed(0b01, 9_000_000).is_empty(),
        "an unchanged port is not news every frame"
    );
}

#[test]
fn a_chattering_contact_reports_once_rather_than_a_dozen_times() {
    // Every accepted change is a frame on the bus, which is why this
    // matters more here than it would on a keypad.
    let mut p = loom();
    p.feed(0, 0);
    let mut reported = 0;
    for i in 0..40u64 {
        // Bouncing every 2 ms, well inside the debounce window.
        let bits = u32::from(i % 2 == 0);
        reported += p.feed(bits, i * 2_000).len();
    }
    assert_eq!(reported, 0, "a bouncing contact was reported");
    // It settles, and now it counts.
    let t = 40 * 2_000;
    p.feed(0b01, t);
    assert_eq!(p.feed(0b01, t + DEBOUNCE_US).len(), 1);
}

#[test]
fn two_pins_changing_together_come_back_together() {
    let mut p = loom();
    p.feed(0, 0);
    p.feed(0b011, 0);
    let changed = p.feed(0b011, DEBOUNCE_US);
    assert_eq!(changed.iter().collect::<Vec<_>>(), alloc::vec![1, 2]);
}

#[test]
fn an_active_low_pin_is_asserted_when_it_reads_low() {
    // Anything switched to chassis ground, which is most of a car. Pin 3
    // is the high beam feed and is wired active low.
    let mut p = loom();
    p.feed(0b1111_1111, 0);
    assert!(!p.asserted(3), "the port is high, so the switch is open");

    p.feed(0b1111_1011, 0);
    assert!(
        p.feed(0b1111_1011, DEBOUNCE_US).contains(3),
        "pin 3 going low is a change"
    );
    assert!(p.asserted(3), "switched to ground, so the beam is on");
}

#[test]
fn an_active_high_pin_reads_the_other_way_round() {
    // Same port, two conventions, which is the whole reason the field
    // exists: pin 1 is a feed off the stalk and pin 3 is a switch to
    // ground, and one word has to mean both.
    let mut p = loom();
    p.feed(0, 0);
    p.feed(0b0000_0001, 0);
    p.feed(0b0000_0001, DEBOUNCE_US);
    assert!(p.asserted(1), "pin 1 is active high and reads high");
    assert!(p.asserted(3), "pin 3 is active low and reads low");
}

#[test]
fn a_debounce_of_zero_accepts_at_once() {
    // For a board whose hardware has already done the work.
    let mut p = ok(r#"{ "gpio": 4, "debounce_us": 0,
             "pins": [{ "pin": 1, "indicator": "ABS" }] }"#);
    p.feed(0, 0);
    p.feed(0b01, 0);
    assert!(p.feed(0b01, 0).contains(1));
}

#[test]
fn a_clock_that_jumps_backwards_neither_panics_nor_sticks() {
    // `saturating_sub`: a timer that wrapped must not underflow, and must
    // not leave the display unable to report anything ever again. It
    // waits the debounce out afresh from the new stamp, and then accepts.
    let mut p = loom();
    p.feed(0, 9_000_000);
    p.feed(0b01, 5);
    assert!(p.feed(0b01, 6).is_empty(), "a microsecond is not settled");
    assert!(p.feed(0b01, 5 + DEBOUNCE_US).contains(1), "held stale");
}

#[test]
fn an_output_pin_is_never_read_back_as_an_input() {
    // Reading the display's own doing and calling it a change would have
    // it report to the master what the master just told it.
    let mut p = loom();
    p.feed(0, 0);
    p.feed(0b10_0000, 0);
    assert!(
        p.feed(0b10_0000, 9_000_000).is_empty(),
        "pin 6 is an output and answered as an input"
    );
}

#[test]
fn bits_past_the_pin_count_are_ignored() {
    // A firmware handing over a whole port register must not make a
    // display with four pins report on the other twenty-eight.
    let mut p = ok(r#"{ "gpio": 4, "pins": [{ "pin": 1, "indicator": "ABS" }] }"#);
    p.feed(0, 0);
    p.feed(u32::MAX, 0);
    let changed = p.feed(u32::MAX, DEBOUNCE_US);
    assert_eq!(changed.iter().collect::<Vec<_>>(), alloc::vec![1, 2, 3, 4]);
}

#[test]
fn forgetting_the_port_makes_the_next_word_the_port_as_found() {
    let mut p = loom();
    p.feed(0, 0);
    p.feed(0b01, 0);
    p.feed(0b01, DEBOUNCE_US);
    p.reset();
    assert!(p.feed(0, 9_000_000).is_empty(), "coming back reported news");
}

#[test]
fn an_output_follows_what_the_bus_says_the_lamp_is_doing() {
    // Not what this display thinks: the master owns the banks, and an
    // output is a bulb showing the same thing the drawn lamp shows.
    let banks = crate::banks::Banks::take();
    let p = loom();
    banks.set(&[Indicator::ShiftLight]);
    assert_eq!(p.outputs(), 0b10_0000, "pin 6 should be driven");
    banks.set(&[]);
    assert_eq!(p.outputs(), 0);
}

#[test]
fn an_input_wired_to_a_lamp_never_drives_a_pin() {
    // Every lamp this display is wired to, lit at once. Only the output
    // among them may move a pin; the three inputs are the car telling us,
    // and a display that drove those would be answering itself.
    let banks = crate::banks::Banks::take();
    let p = loom();
    banks.set(&[
        Indicator::TurnLeft,
        Indicator::TurnRight,
        Indicator::HighBeam,
        Indicator::ShiftLight,
    ]);
    assert_eq!(p.outputs(), 0b10_0000);
}

#[test]
fn a_whole_loom_can_be_handed_over_at_once_with_its_states() {
    // What a node sends after a boot or a bus drop. Seven fit one frame;
    // this display's four inputs are well inside that.
    let mut p = loom();
    // Left stalk on, high beam on (it is active low, so its pin is low).
    p.feed(0b0000_0001, 0);
    let states: Vec<_> = p.lamp_states().collect();
    assert_eq!(
        states,
        alloc::vec![
            (Indicator::TurnLeft, true),
            (Indicator::TurnRight, false),
            (Indicator::HighBeam, true),
        ],
        "the states are the ones the active level says, not the raw port"
    );
    assert!(
        states.len() <= cogware_can::bus::LAMPS_PER_MSG,
        "a loom this size must fit one frame"
    );
}

#[test]
fn the_lamps_a_display_can_report_are_its_inputs_and_not_its_outputs() {
    // What a firmware builds its first message to the master from.
    let p = loom();
    assert_eq!(
        p.reported().collect::<Vec<_>>(),
        alloc::vec![
            Indicator::TurnLeft,
            Indicator::TurnRight,
            Indicator::HighBeam
        ],
        "an output is something the master tells us, not the other way"
    );
}

#[test]
fn a_boot_sweep_walks_the_outputs_it_names_in_the_order_given() {
    let p = ok(r#"{ "gpio": 8, "boot_sweep": [6, 4], "pins": [
             { "pin": 4, "dir": "out", "indicator": "BATTERY" },
             { "pin": 6, "dir": "out", "indicator": "SHIFT_LIGHT" } ] }"#);
    assert_eq!(p.sweep_pins(), [6, 4]);
}

#[test]
fn a_boot_sweep_may_only_name_mapped_outputs() {
    // Each of these would have the sweep drive a pin that something else is
    // driving, or that nothing is known to be on.
    let sweep = |list: &str| {
        read(&alloc::format!(
            r#"{{ "gpio": 8, "boot_sweep": {list}, "pins": [
                 {{ "pin": 1, "indicator": "TURN_LEFT" }},
                 {{ "pin": 6, "dir": "out", "indicator": "SHIFT_LIGHT" }} ] }}"#
        ))
    };
    assert_eq!(sweep("[6, 1]"), Err(PinError::BadPin(1)), "an input");
    assert_eq!(sweep("[7]"), Err(PinError::BadPin(7)), "an unmapped pin");
    assert_eq!(sweep("[9]"), Err(PinError::BadPin(9)), "past the count");
    assert_eq!(sweep(r#"["6"]"#), Err(PinError::BadPin(-1)));
    assert_eq!(sweep("[6, 6]"), Err(PinError::Duplicate(6)));
    assert_eq!(sweep("6"), Err(PinError::BadList));
    assert!(sweep("null").is_ok_and(|p| p.sweep_pins().is_empty()));
}
