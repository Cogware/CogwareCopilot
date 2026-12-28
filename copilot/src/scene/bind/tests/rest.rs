// SPDX-License-Identifier: GPL-3.0-only
//! Tests for a widget whose reading goes away after it has had one.

use super::*;
use cogware_can::{MAP, RPM};

#[test]
fn a_needle_that_loses_its_reading_goes_back_to_where_it_was_drawn() {
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"needle","rect":[0,0,10,10],"value":0.1,
                "bind":{"gauge":"RPM","min":0,"max":8000}}"#,
    )
    .unwrap();
    RPM.set(4000);
    assert_eq!(s.apply_gauges(), 1);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.reading(), Some(0.5));
    RPM.clear();
    assert_eq!(s.apply_gauges(), 0);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.reading(), Some(0.1));
}

#[test]
fn a_readout_that_loses_its_reading_shows_its_authored_text() {
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"sevenseg","rect":[0,0,10,10],"text":"--",
                "bind":{"gauge":"RPM","divide":100}}"#,
    )
    .unwrap();
    RPM.set(3500);
    s.apply_gauges();
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.text(), Some("35"));
    RPM.clear();
    s.apply_gauges();
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.text(), Some("--"));
}

#[test]
fn it_is_put_back_once_and_then_left_to_whatever_else_moves_it() {
    // An authored animation owns a widget with no reading, so the widget is
    // put back on the frame the reading goes and not held there after.
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"bar","rect":[0,0,10,10],"value":0.25,
                "bind":{"gauge":"MAP","min":0,"max":200}}"#,
    )
    .unwrap();
    MAP.set(1000);
    s.apply_gauges();
    MAP.clear();
    s.apply_gauges();
    let id = top(&s);
    assert_eq!(s.tree.get(id).unwrap().kind.reading(), Some(0.25));
    s.tree.set_reading(id, 0.75);
    s.apply_gauges();
    assert_eq!(s.tree.get(id).unwrap().kind.reading(), Some(0.75));
}

#[test]
fn a_reading_that_returns_moves_the_widget_again() {
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"bar","rect":[0,0,10,10],"value":0.25,
                "bind":{"gauge":"MAP","min":0,"max":200}}"#,
    )
    .unwrap();
    for _ in 0..2 {
        MAP.set(1000);
        assert_eq!(s.apply_gauges(), 1);
        assert_eq!(s.tree.get(top(&s)).unwrap().kind.reading(), Some(0.5));
        MAP.clear();
        assert_eq!(s.apply_gauges(), 0);
        assert_eq!(s.tree.get(top(&s)).unwrap().kind.reading(), Some(0.25));
    }
}

#[test]
fn a_widget_shown_by_a_reading_is_hidden_again_when_the_reading_goes() {
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"panel","rect":[0,0,10,10],"visible":false,
                "bind":{"gauge":"RPM","property":"visible","min":0,"max":8000}}"#,
    )
    .unwrap();
    RPM.set(7000);
    s.apply_gauges();
    assert!(s.tree.get(top(&s)).unwrap().visible);
    RPM.clear();
    s.apply_gauges();
    assert!(!s.tree.get(top(&s)).unwrap().visible);
}

#[test]
fn a_bank_of_two_axes_puts_each_back_on_its_own() {
    let _held = Readings::take();
    let mut s = scene(
        r#"{"type":"segbar","rect":[0,0,40,10],"segments":10,"value":0.2,"height":0.4,
                "bind":[{"gauge":"RPM","min":0,"max":8000},
                        {"gauge":"MAP","property":"height","min":0,"max":200}]}"#,
    )
    .unwrap();
    RPM.set(4000);
    MAP.set(2000);
    assert_eq!(s.apply_gauges(), 2);
    MAP.clear();
    assert_eq!(s.apply_gauges(), 1);
    let kind = &s.tree.get(top(&s)).unwrap().kind;
    assert_eq!((kind.reading(), kind.height()), (Some(0.5), Some(0.4)));
}
