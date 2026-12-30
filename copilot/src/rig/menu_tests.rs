// SPDX-License-Identifier: GPL-3.0-only
//! The menus a rig carries, listed in the file or built from the bus spec.

use super::*;
use crate::menu::{Button, Item, Value};

const RIG: &str = include_str!("../../tests/scenes/z31.rig");

#[test]
fn the_example_rig_carries_its_menus() {
    let rig = parse(RIG).expect("the example rig must parse");
    assert_eq!(rig.menus.len(), 3);
    assert_eq!(
        rig.menu("display").map(|m| m.title.as_str()),
        Some("DISPLAY")
    );
    assert!(rig.menu("nothing").is_none());

    // The touch panel picks a drive mode by row, so the order of these is
    // the order of `modes` above them in the same file.
    let drive = rig.menu("drive").expect("the rig names a drive menu");
    let labels: alloc::vec::Vec<&str> = drive.items().iter().map(|i| i.label.as_str()).collect();
    assert_eq!(labels, ["Normal", "Sport", "Track"]);
    assert_eq!(labels.len(), rig.modes.len(), "one row per mode");
}

#[test]
fn an_items_kind_comes_from_the_fields_it_has() {
    let rig = parse(RIG).unwrap();
    let m = rig.menu("display").unwrap();
    assert_eq!(m.value("display brightness"), Some(Value::Number(80.0)));
    assert_eq!(m.value("display units"), Some(Value::Choice(1)));
    let trip = rig.menu("trip").unwrap();
    assert_eq!(trip.value("trip reset"), Some(Value::Action(false)));
}

#[test]
fn a_choice_with_no_value_starts_on_its_first_option() {
    let rig = parse(RIG).unwrap();
    let m = rig.menu("display").unwrap();
    assert_eq!(m.item("display theme").and_then(Item::shown), Some("night"));
}

#[test]
fn a_host_drives_a_menu_and_reads_the_result_back() {
    // The whole point of the feature, end to end.
    let mut rig = parse(RIG).unwrap();
    let m = rig.menu_mut("display").unwrap();
    m.press(Button::Centre);
    m.press(Button::Right);
    assert_eq!(m.value("display brightness"), Some(Value::Number(90.0)));
}

#[test]
fn a_rig_with_no_menus_is_still_a_rig() {
    // The `menus` key is optional.
    let rig = parse(
        r#"{ "modes": ["a"], "displays": [
             { "name": "x", "node": "0x01", "scenes": { "a": "s.scene" } }] }"#,
    )
    .expect("menus are optional");
    assert!(rig.menus.is_empty());
}

#[test]
fn two_menus_may_not_share_a_name() {
    let text = r#"{ "modes": ["a"],
        "displays": [{ "name": "x", "node": "0x01", "scenes": { "a": "s" } }],
        "menus": [ { "name": "d", "items": [] }, { "name": "d", "items": [] } ] }"#;
    assert_eq!(parse(text), Err(RigError::DuplicateMenu("d".into())));
}

#[test]
fn a_menu_without_items_is_refused() {
    let text = r#"{ "modes": ["a"],
        "displays": [{ "name": "x", "node": "0x01", "scenes": { "a": "s" } }],
        "menus": [ { "name": "d" } ] }"#;
    assert_eq!(
        parse(text),
        Err(RigError::BadMenu {
            menu: "d".into(),
            field: "items"
        })
    );
}

#[test]
fn a_choice_with_an_empty_option_list_is_refused() {
    // It would be an item no press could ever move, which reads as a bug.
    let text = r#"{ "modes": ["a"],
        "displays": [{ "name": "x", "node": "0x01", "scenes": { "a": "s" } }],
        "menus": [ { "name": "d", "items": [ { "name": "i", "options": [] } ] } ] }"#;
    assert_eq!(
        parse(text),
        Err(RigError::BadMenu {
            menu: "d".into(),
            field: "options"
        })
    );
}

#[test]
fn a_menu_can_come_from_the_bus_spec_rather_than_from_the_file() {
    let rig = parse(
        r#"{ "modes": ["a"],
             "menus": [{ "name": "settings", "title": "Display",
                         "from": "config" }],
             "displays": [{ "name": "x", "node": "0x01",
                            "scenes": { "a": "s.scene" } }] }"#,
    )
    .unwrap();
    let m = rig.menu("settings").expect("the rig has one");
    assert_eq!(m.title, "Display");
    assert_eq!(
        m.items().len(),
        cogware_can::config::ALL_SETTINGS.len(),
        "a row per setting the spec describes"
    );
    assert!(m.item("brightness").is_some());
}

#[test]
fn a_menu_source_nobody_has_heard_of_is_refused() {
    assert_eq!(
        parse(
            r#"{ "modes": ["a"],
                 "menus": [{ "name": "m", "from": "the internet" }],
                 "displays": [{ "name": "x", "node": "0x01",
                                "scenes": { "a": "s.scene" } }] }"#
        ),
        Err(RigError::UnknownMenuSource("the internet".into()))
    );
}

#[test]
fn a_menu_that_is_both_listed_and_sourced_is_a_file_contradicting_itself() {
    // Appending the items quietly would make the order depend on which
    // half of the entry was written first.
    assert_eq!(
        parse(
            r#"{ "modes": ["a"],
                 "menus": [{ "name": "m", "from": "config",
                             "items": [{ "name": "x", "max": 10 }] }],
                 "displays": [{ "name": "x", "node": "0x01",
                                "scenes": { "a": "s.scene" } }] }"#
        ),
        Err(RigError::BadMenu {
            menu: "m".into(),
            field: "items"
        })
    );
}

#[test]
fn absurd_numbers_in_an_item_neither_panic_nor_stick() {
    // The largest magnitudes the format admits: a range built from them must
    // still clamp rather than reach `f32::clamp` with bounds it refuses.
    let numbers = ["0", "3e38", "-3e38"];
    for min in numbers {
        for max in numbers {
            for step in numbers {
                for value in numbers {
                    let text = alloc::format!(
                        r#"{{ "modes": ["a"],
                            "displays": [{{ "name": "x", "node": 1, "scenes": {{ "a": "s" }} }}],
                            "menus": [{{ "name": "d", "items": [{{ "name": "i",
                                "min": {min}, "max": {max}, "step": {step}, "value": {value} }}] }}] }}"#
                    );
                    let mut rig = parse(&text).expect("the rig parses");
                    let m = rig.menu_mut("d").expect("the menu");
                    for button in [Button::Centre, Button::Right, Button::Left, Button::Left] {
                        m.press(button);
                    }
                }
            }
        }
    }
}

/// What reading a one-item menu called `d` says, given the item's fields.
fn item_with(fields: &str) -> Result<Rig, RigError> {
    parse(&alloc::format!(
        r#"{{ "modes": ["a"],
            "displays": [{{ "name": "x", "node": 1, "scenes": {{ "a": "s" }} }}],
            "menus": [{{ "name": "d", "items": [{{ "name": "i", {fields} }}] }}] }}"#
    ))
}

fn bad(field: &'static str) -> Result<Rig, RigError> {
    Err(RigError::BadMenu {
        menu: "d".into(),
        field,
    })
}

#[test]
fn a_mistyped_number_field_is_refused_rather_than_changing_the_item_s_kind() {
    // Read as absent, a quoted `max` would make this an action and a quoted
    // `min`, `step` or `value` a default nobody wrote.
    assert_eq!(item_with(r#""max": "100""#), bad("max"));
    assert_eq!(item_with(r#""min": "10", "max": 100"#), bad("min"));
    assert_eq!(item_with(r#""max": 100, "step": true"#), bad("step"));
    assert_eq!(item_with(r#""max": 100, "value": [80]"#), bad("value"));
    assert_eq!(item_with(r#""value": "80""#), bad("value"));
}

#[test]
fn a_choice_s_starting_option_has_to_be_a_whole_number() {
    let choice = |value: &str| {
        item_with(&alloc::format!(
            r#""options": ["a", "b"], "value": {value}"#
        ))
    };
    assert_eq!(choice(r#""1""#), bad("value"));
    assert_eq!(choice("0.5"), bad("value"));
    assert_eq!(choice("-1"), bad("value"));
    let rig = choice("1").unwrap();
    assert_eq!(rig.menu("d").unwrap().value("i"), Some(Value::Choice(1)));
}

#[test]
fn a_mistyped_label_or_title_is_refused_rather_than_replaced_by_the_name() {
    assert_eq!(item_with(r#""label": 7"#), bad("label"));
    let text = r#"{ "modes": ["a"],
        "displays": [{ "name": "x", "node": 1, "scenes": { "a": "s" } }],
        "menus": [ { "name": "d", "title": 7, "items": [] } ] }"#;
    assert_eq!(parse(text), bad("title"));
}

#[test]
fn a_null_item_field_reads_as_one_left_out() {
    let rig =
        item_with(r#""label": null, "min": null, "max": 10, "step": null, "value": null"#).unwrap();
    let m = rig.menu("d").unwrap();
    assert_eq!(m.value("i"), Some(Value::Number(0.0)));
    assert_eq!(m.item("i").map(|i| i.label.as_str()), Some("i"));
    let rig = item_with(r#""max": null"#).unwrap();
    assert_eq!(
        rig.menu("d").unwrap().value("i"),
        Some(Value::Action(false))
    );
}

#[test]
fn an_item_can_be_a_row_of_the_bus_spec() {
    // Under the menu's own label and step, with the spec's range and key.
    let rig = parse(
        r#"{ "modes": ["a"], "displays": [ { "name": "d", "node": "0x01", "scenes": { "a": "a.scene" } } ],
            "menus": [ { "name": "m", "items": [
            { "setting": "shift_light_rpm", "label": "Shift at", "step": 250 },
            { "setting": "units_speed" },
            { "name": "own", "label": "Mine" } ] } ] }"#,
    )
    .unwrap();
    let items = rig.menu("m").unwrap().items();
    assert_eq!(items[0].name, "shift_light_rpm");
    assert_eq!(items[0].label, "Shift at");
    assert!(
        matches!(items[0].kind, crate::menu::ItemKind::Number { step, max, .. }
            if step == 250.0 && max == 12000.0)
    );
    assert_eq!(items[1].name, "units_speed");
    assert_eq!(items[2].value(), Value::Action(false));
}

#[test]
fn a_setting_the_spec_does_not_have_is_refused() {
    let rig = |item: &str| {
        parse(&alloc::format!(
            r#"{{ "modes": ["a"],
                "displays": [ {{ "name": "d", "node": "0x01", "scenes": {{ "a": "a.scene" }} }} ],
                "menus": [
                {{ "name": "m", "items": [ {item} ] }} ] }}"#
        ))
    };
    for item in [
        r#"{ "setting": "holographic_tint" }"#,
        r#"{ "setting": 7 }"#,
        r#"{ "setting": "brightness", "step": 0 }"#,
    ] {
        assert!(
            matches!(rig(item), Err(RigError::BadMenu { .. })),
            "{item} was accepted"
        );
    }
}
