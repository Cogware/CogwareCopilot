// SPDX-License-Identifier: GPL-3.0-only
//! Tests for a binding at run time: conversion, transform, range and text.

use super::*;
use cogware_can::{CLNT, EGT1, MAP, RPM};

#[test]
fn the_wanted_list_is_sorted_and_has_no_repeats() {
    let s = scene(
        r#"{"type":"panel","rect":[0,0,10,10],"children":[
                 {"type":"bar","rect":[0,0,5,5],"bind":{"gauge":"RPM","max":1}},
                 {"type":"bar","rect":[0,0,5,5],"bind":{"gauge":"MAP","max":1}},
                 {"type":"led","rect":[5,0,5,5],"bind":{"gauge":"RPM","max":1}}]}"#,
    )
    .unwrap();
    assert_eq!(s.wanted(), alloc::vec![0x24, 0x2D]);
}

#[test]
fn a_fraction_is_clamped_and_a_collapsed_range_reads_empty() {
    let s =
        scene(r#"{"type":"bar","rect":[0,0,10,10],"bind":{"gauge":"RPM","min":1000,"max":5000}}"#)
            .unwrap();
    let b = &s.bindings[0];
    assert_eq!(b.fraction(3000.0), 0.5);
    assert_eq!(b.fraction(0.0), 0.0);
    assert_eq!(b.fraction(9000.0), 1.0);
    assert_eq!(b.fraction(f32::NAN), 0.0);
    let flat = Binding {
        min: 3.0,
        max: 3.0,
        ..b.clone()
    };
    assert_eq!(flat.fraction(3.0), 0.0);
    assert_eq!(b.text(1234.567), "1235");
    assert_eq!(
        Binding {
            decimals: 2,
            ..b.clone()
        }
        .text(1234.567),
        "1234.57"
    );
    // Padded on the left, so a three-cell speedo reads "  7" and not "7  ".
    assert_eq!(
        Binding {
            pad: 3,
            ..b.clone()
        }
        .text(7.0),
        "  7"
    );
    assert_eq!(
        Binding {
            pad: 4,
            decimals: 1,
            ..b.clone()
        }
        .text(5.3),
        " 5.3"
    );
}

#[test]
fn a_reading_is_converted_and_mapped_onto_the_widget() {
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"needle","rect":[0,0,10,10],"value":0.1,
                "bind":{"gauge":"MAP","unit":"psi","min":0,"max":30}}"#,
    )
    .unwrap();
    MAP.set(1450); // 145.0 kPa, which is 21.03 psi
    assert_eq!(s.apply_gauges(), 1);
    let got = s.tree.get(top(&s)).unwrap().kind.reading().unwrap();
    assert!((got - 21.03 / 30.0).abs() < 1e-3, "got {got}");
}

#[test]
fn text_is_converted_and_formatted() {
    // CLNT is this test's alone, so it needs no lock.
    let mut s = scene(
        r#"{"type":"label","rect":[0,0,10,10],"text":"--",
                "bind":{"gauge":"CLNT","unit":"F"}}"#,
    )
    .unwrap();
    CLNT.set(870); // 87.0 °C is 188.6 °F
    assert_eq!(s.apply_gauges(), 1);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.text(), Some("189"));
}

#[test]
fn a_divisor_puts_a_reading_in_the_units_the_face_is_printed_in() {
    // The tachometer digits beside "x100r/min": the bus carries 3500 rpm
    // and the readout has to say 35.
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"sevenseg","rect":[0,0,10,10],"text":"0",
                "bind":{"gauge":"RPM","divide":100}}"#,
    )
    .unwrap();
    let b = &s.bindings[0];
    assert_eq!((b.divide, b.offset), (100.0, 0.0));
    assert_eq!(b.show(3500.0), 35.0);
    assert_eq!(b.unshow(35.0), 3500.0);

    RPM.set(3500);
    assert_eq!(s.apply_gauges(), 1);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.text(), Some("35"));
}

#[test]
fn an_offset_turns_an_absolute_pressure_into_a_gauge_one() {
    // A boost gauge reads zero at atmospheric, not 14.7.
    let s = scene(
        r#"{"type":"needle","rect":[0,0,10,10],
                "bind":{"gauge":"MAP","unit":"psi","offset":-14.7,"min":-15,"max":30}}"#,
    )
    .unwrap();
    let b = &s.bindings[0];
    // 101.3 kPa is 14.7 psi, which is no boost at all.
    assert!(b.show(14.7).abs() < 1e-4, "{}", b.show(14.7));
    // The transform runs before the range, so 0 sits a third of the way
    // up a -15..30 sweep.
    assert!((b.fraction(b.show(14.7)) - 1.0 / 3.0).abs() < 1e-3);
    assert!((b.unshow(0.0) - 14.7).abs() < 1e-4);
}

#[test]
fn the_transform_round_trips_and_a_zero_divisor_is_refused() {
    let s = scene(
        r#"{"type":"bar","rect":[0,0,10,10],
                "bind":{"gauge":"RPM","divide":1000,"offset":0.5,"max":8}}"#,
    )
    .unwrap();
    let b = &s.bindings[0];
    for v in [0.0, 1234.0, 7999.0] {
        assert!((b.unshow(b.show(v)) - v).abs() < 1e-2, "{v}");
    }
    assert_eq!(
        scene(r#"{"type":"bar","rect":[0,0,10,10],"bind":{"gauge":"RPM","divide":0,"max":1}}"#)
            .unwrap_err(),
        BuildError::BadField { field: "divide" }
    );
}

#[test]
fn a_binding_without_a_transform_shows_the_reading_itself() {
    let s =
        scene(r#"{"type":"bar","rect":[0,0,10,10],"bind":{"gauge":"RPM","max":8000}}"#).unwrap();
    let b = &s.bindings[0];
    assert_eq!((b.divide, b.offset), (1.0, 0.0));
    assert_eq!(b.show(4321.0), 4321.0);
}

#[test]
fn a_bank_can_be_bound_on_both_axes_at_once() {
    // The instrument this exists for: columns light with the revs, and
    // stand as tall as the boost.
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"segbar","rect":[0,0,10,10],"segments":10,
                "bind":[{"gauge":"RPM","max":7000},
                        {"gauge":"MAP","unit":"psi","max":20,"property":"height"}]}"#,
    )
    .unwrap();
    assert_eq!(s.bindings.len(), 2);
    assert_eq!(s.bindings[0].target, BindTarget::Reading);
    assert_eq!(s.bindings[1].target, BindTarget::Height);
    // Two gauges, so two subscriptions.
    assert_eq!(s.wanted(), alloc::vec![0x24, 0x2D]);

    RPM.set(3500);
    MAP.set(1030); // 103.0 kPa, near enough 15 psi
    assert_eq!(s.apply_gauges(), 2);
    let kind = &s.tree.get(top(&s)).unwrap().kind;
    assert_eq!(kind.reading(), Some(0.5), "half the revs, half the columns");
    let tall = kind.height().unwrap();
    // 103.0 kPa is 14.94 psi of a 20 psi scale.
    assert!((tall - 0.747).abs() < 2e-3, "boost sets the height: {tall}");
}

#[test]
fn an_axis_a_widget_does_not_have_is_refused() {
    // Only a bank has a second axis; asking a bar for one is a scene
    // that would silently do nothing.
    assert_eq!(
        scene(
            r#"{"type":"bar","rect":[0,0,10,10],
                    "bind":{"gauge":"MAP","max":20,"property":"height"}}"#
        )
        .unwrap_err(),
        BuildError::BadField { field: "property" }
    );
    assert_eq!(
        scene(
            r#"{"type":"segbar","rect":[0,0,10,10],
                    "bind":{"gauge":"MAP","max":20,"property":"sideways"}}"#
        )
        .unwrap_err(),
        BuildError::BadField { field: "property" }
    );
    // And a height binding still needs to know the top of its scale.
    assert_eq!(
        scene(
            r#"{"type":"segbar","rect":[0,0,10,10],
                    "bind":{"gauge":"MAP","property":"height"}}"#
        )
        .unwrap_err(),
        BuildError::Missing { field: "max" }
    );
}

#[test]
fn a_bank_with_no_second_reading_stands_at_full_height() {
    // What every scene written before the axis existed relies on.
    let s = scene(r#"{"type":"segbar","rect":[0,0,10,10],"value":0.5}"#).unwrap();
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.height(), Some(1.0));
}

#[test]
fn an_unset_gauge_leaves_the_widget_as_authored() {
    // EGT1 is this test's alone.
    let mut s = scene(
        r#"{"type":"bar","rect":[0,0,10,10],"value":0.4,
                "bind":{"gauge":"EGT1","max":900}}"#,
    )
    .unwrap();
    EGT1.clear();
    s.tree.clear_damage();
    assert_eq!(s.apply_gauges(), 0);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.reading(), Some(0.4));
    assert!(s.tree.damage().is_empty(), "nothing changed, nothing dirty");
}

#[test]
fn text_too_wide_for_the_stack_is_still_shown_whole() {
    let mut s = scene(
        r#"{"type":"label","rect":[0,0,10,10],"text":"--",
                "bind":{"gauge":"RPM","pad":60,"decimals":1}}"#,
    )
    .unwrap();
    let b = s.bindings[0].clone();
    assert_eq!(b.apply_value(&mut s.tree, 7.25), Some(()));
    let shown = s.tree.get(top(&s)).unwrap().kind.text().unwrap();
    assert_eq!(shown.len(), 60);
    assert_eq!(shown.trim_start(), "7.2");
    assert_eq!(shown, b.text(7.25));
}
