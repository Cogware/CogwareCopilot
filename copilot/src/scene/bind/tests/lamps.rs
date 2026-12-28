// SPDX-License-Identifier: GPL-3.0-only
//! Tests for tell-tale bindings and bindings to visibility.

use super::*;
use cogware_can::MAP;
use cogware_can::indicators::Indicator;

#[test]
fn a_lamp_binds_to_the_bank_its_bit_lives_in() {
    // The scene names the lamp; which of the two bitfield gauges carries
    // it is the spec's business, not the author's.
    let s =
        scene(r#"{"type":"led","rect":[0,0,10,10],"bind":{"indicator":"OIL_PRESSURE"}}"#).unwrap();
    let b = &s.bindings[0];
    assert_eq!(b.indicator, Some(Indicator::OilPressure));
    assert_eq!(b.gauge.name, "INDICATORS1");
    assert_eq!((b.min, b.max), (0.0, 1.0), "one bit needs no range");
}

#[test]
fn a_lamp_in_the_second_bank_binds_to_the_second_gauge() {
    let s =
        scene(r#"{"type":"led","rect":[0,0,10,10],"bind":{"indicator":"PIT_LIMITER"}}"#).unwrap();
    assert_eq!(s.bindings[0].gauge.name, "INDICATORS2");
}

#[test]
fn a_lit_lamp_drives_its_widget_to_full_and_an_out_one_to_nothing() {
    let banks = crate::banks::Banks::take();
    let mut s =
        scene(r#"{"type":"led","rect":[0,0,10,10],"bind":{"indicator":"CHECK_ENGINE"}}"#).unwrap();
    banks.set(&[Indicator::CheckEngine]);
    assert_eq!(s.apply_gauges(), 1);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.reading(), Some(1.0));

    banks.set(&[]);
    assert_eq!(s.apply_gauges(), 1);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.reading(), Some(0.0));
}

#[test]
fn a_bank_nothing_has_written_leaves_the_lamp_as_authored() {
    // An unset bank is "the server has not said", not "every lamp is
    // out"; a bench scene with its lamps drawn lit must stay that way.
    let _banks = crate::banks::Banks::take();
    let mut s = scene(
        r#"{"type":"led","rect":[0,0,10,10],"level":1.0,
                "bind":{"indicator":"ABS"}}"#,
    )
    .unwrap();
    cogware_can::INDICATORS1.clear();
    assert_eq!(s.apply_gauges(), 0);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.reading(), Some(1.0));
}

#[test]
fn a_lamp_can_show_and_hide_a_symbol_rather_than_brighten_a_rectangle() {
    // What a real cluster does: the warning is a printed symbol that
    // appears. An image has no reading for a binding to land on, so the
    // property has to be named.
    let banks = crate::banks::Banks::take();
    let mut s = scene(
        r#"{"type":"image","rect":[0,0,10,10],"image":0,
                "bind":{"indicator":"LOW_FUEL","property":"visible"}}"#,
    )
    .unwrap();
    banks.set(&[Indicator::LowFuel]);
    s.apply_gauges();
    assert!(s.tree.get(top(&s)).unwrap().visible, "lit, so it shows");

    banks.set(&[]);
    s.apply_gauges();
    assert!(!s.tree.get(top(&s)).unwrap().visible, "out, so it hides");
}

#[test]
fn hiding_a_panel_hides_everything_inside_it() {
    // A whole group of widgets on one lamp, which is how a warning
    // banner with its own text and icon is authored.
    let banks = crate::banks::Banks::take();
    let mut s = scene(
        r#"{"type":"panel","rect":[0,0,100,50],
                "bind":{"indicator":"OVERHEAT","property":"visible"},
                "children":[{"type":"label","rect":[0,0,50,10],"text":"HOT","name":"word"}]}"#,
    )
    .unwrap();
    banks.set(&[]);
    s.apply_gauges();
    assert!(!s.tree.get(top(&s)).unwrap().visible);
}

#[test]
fn a_lamp_a_scene_subscribes_to_is_asked_for_by_its_bank() {
    // A display subscribes to gauge ids, and the two banks are ordinary
    // gauges, so `wanted` needs to know nothing about tell-tales.
    let s = scene(
        r#"{"type":"panel","rect":[0,0,10,10],"children":[
                 {"type":"led","rect":[0,0,5,5],"bind":{"indicator":"ABS"}},
                 {"type":"led","rect":[5,0,5,5],"bind":{"indicator":"BRAKE"}},
                 {"type":"led","rect":[0,5,5,5],"bind":{"indicator":"ANTILAG"}}]}"#,
    )
    .unwrap();
    assert_eq!(
        s.wanted(),
        alloc::vec![
            cogware_can::INDICATORS1.id as u8,
            cogware_can::INDICATORS2.id as u8
        ],
        "two banks, however many lamps"
    );
}

#[test]
fn a_lamp_nobody_has_heard_of_fails_on_the_desk() {
    assert_eq!(
        scene(r#"{"type":"led","rect":[0,0,10,10],"bind":{"indicator":"WARP_CORE"}}"#).unwrap_err(),
        BuildError::UnknownIndicator("WARP_CORE".into())
    );
}

#[test]
fn naming_both_a_lamp_and_a_gauge_is_a_file_contradicting_itself() {
    assert_eq!(
        scene(
            r#"{"type":"led","rect":[0,0,10,10],
                    "bind":{"indicator":"ABS","gauge":"RPM","max":8000}}"#
        )
        .unwrap_err(),
        BuildError::BadField { field: "indicator" }
    );
}

#[test]
fn every_lamp_the_spec_has_resolves_to_a_bank_that_holds_it() {
    // The one check that the two tables have not drifted apart: every
    // indicator must name a bank, and the bank must be one of the two.
    for ind in cogware_can::indicators::ALL_INDICATORS {
        let bank = indicator_bank(*ind);
        assert!(
            bank.name == "INDICATORS1" || bank.name == "INDICATORS2",
            "{} landed on {}",
            ind.name(),
            bank.name
        );
        assert_eq!(indicator_by_name(ind.name()), Some(*ind));
    }
}

#[test]
fn a_visible_binding_works_on_a_plain_gauge_too() {
    // Nothing about hiding a widget is specific to a tell-tale: a boost
    // readout that only appears once the turbo is doing something is the
    // same machinery.
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"label","rect":[0,0,10,10],"text":"BOOST",
                "bind":{"gauge":"MAP","property":"visible","min":100,"max":150}}"#,
    )
    .unwrap();
    MAP.set(1400);
    s.apply_gauges();
    assert!(
        s.tree.get(top(&s)).unwrap().visible,
        "40 kPa of boost shows"
    );
    MAP.set(1000);
    s.apply_gauges();
    assert!(!s.tree.get(top(&s)).unwrap().visible, "atmospheric hides");
}

#[test]
fn a_lamp_lit_from_a_value_up_is_full_or_out_and_never_dim() {
    let s = scene(r#"{"type":"led","rect":[0,0,10,10],"bind":{"gauge":"RPM","on_from":3000}}"#)
        .unwrap();
    let b = &s.bindings[0];
    assert_eq!(b.fraction(2999.0), 0.0);
    assert_eq!(b.fraction(3000.0), 1.0);
    assert_eq!(b.fraction(9000.0), 1.0);
    assert_eq!(b.fraction(f32::NAN), 0.0);
    // Ends a simulator can sweep through both states with, though the
    // scene named no range.
    assert!(b.min < 3000.0 && b.max > 3000.0);
    assert_eq!(b.fraction(b.value_at(1.0)), 1.0);
    assert_eq!(b.fraction(b.value_at(0.0)), 0.0);
}

#[test]
fn a_switch_may_have_an_upper_end_or_both() {
    let low =
        scene(r#"{"type":"led","rect":[0,0,10,10],"bind":{"gauge":"RPM","on_to":500}}"#).unwrap();
    assert_eq!(low.bindings[0].fraction(500.0), 1.0);
    assert_eq!(low.bindings[0].fraction(501.0), 0.0);
    assert_eq!(low.bindings[0].fraction(low.bindings[0].value_at(0.0)), 0.0);

    let band = scene(
        r#"{"type":"label","rect":[0,0,10,10],"text":"x","bind":{"gauge":"RPM","property":"visible","on_from":1000,"on_to":2000}}"#,
    )
    .unwrap();
    let b = &band.bindings[0];
    assert_eq!(
        [999.0, 1000.0, 2000.0, 2001.0].map(|v| b.fraction(v)),
        [0.0, 1.0, 1.0, 0.0]
    );
}

#[test]
fn a_switch_that_ends_before_it_starts_is_refused() {
    let r =
        scene(r#"{"type":"led","rect":[0,0,10,10],"bind":{"gauge":"RPM","on_from":5,"on_to":4}}"#);
    assert_eq!(r.err(), Some(BuildError::BadField { field: "on_to" }));
}
