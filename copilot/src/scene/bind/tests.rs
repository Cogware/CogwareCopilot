// SPDX-License-Identifier: GPL-3.0-only
//! Tests for resolving a `bind` block, and for the scene's node and shape.

use super::*;
use crate::scene::{build_scene, parse};
use crate::widget::ROOT;

mod lamps;
mod rest;
mod runtime;
mod wheels;

fn scene(root: &str) -> Result<Scene, BuildError> {
    let src = alloc::format!(r#"{{"width":100,"height":50,"root":{root}}}"#);
    build_scene(&parse(&src).expect("must parse"))
}

fn top(s: &Scene) -> NodeId {
    s.tree.get(ROOT).unwrap().children[0]
}

static READINGS_HELD: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// The live MAP and RPM rows, held for as long as this is alive.
///
/// The gauge table is one per process and the harness runs these tests in
/// parallel, so two of them writing one row would read each other's values.
struct Readings;

impl Readings {
    /// Wait for the rows, then forget whatever the last test left in them.
    fn take() -> Self {
        use core::sync::atomic::Ordering::{Acquire, Relaxed};
        while READINGS_HELD
            .compare_exchange_weak(false, true, Acquire, Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        cogware_can::MAP.clear();
        cogware_can::RPM.clear();
        Readings
    }
}

impl Drop for Readings {
    fn drop(&mut self) {
        cogware_can::MAP.clear();
        cogware_can::RPM.clear();
        READINGS_HELD.store(false, core::sync::atomic::Ordering::Release);
    }
}

#[test]
fn a_tracking_chart_takes_a_gauge_like_any_other_reading() {
    // The end of the round trip: a chart says it keeps a window, the
    // binding resolves to its reading, and the scene subscribes to the
    // frame the gauge arrives on.
    let src = r##"{ "width": 200, "height": 100, "node": "0x01",
          "root": { "type": "panel", "rect": [0,0,200,100], "children": [
            { "type": "chart", "rect": [0,0,200,100], "history": 64,
              "stroke": "#3fb950",
              "bind": { "gauge": "MAP", "min": 0.0, "max": 20.0 } } ] } }"##;
    let doc = crate::scene::parse(src).expect("the scene must parse");
    let scene = crate::scene::build_scene(&doc).expect("a bound chart must build");
    assert_eq!(scene.bindings.len(), 1);
    assert_eq!(scene.bindings[0].target, BindTarget::Reading);
    assert_eq!(scene.wanted(), alloc::vec![cogware_can::MAP.id as u8]);
}

#[test]
fn a_chart_with_no_window_is_not_a_gauge_to_bind_to() {
    let src = r##"{ "width": 200, "height": 100, "node": "0x01",
          "root": { "type": "panel", "rect": [0,0,200,100], "children": [
            { "type": "chart", "rect": [0,0,200,100], "values": [0.1, 0.2],
              "bind": { "gauge": "MAP", "min": 0.0, "max": 20.0 } } ] } }"##;
    let doc = crate::scene::parse(src).expect("the scene must parse");
    assert_eq!(
        crate::scene::build_scene(&doc).unwrap_err(),
        BuildError::BadField { field: "bind" }
    );
}

#[test]
fn a_reading_binds_in_the_gauges_own_unit() {
    let s = scene(
        r#"{"type":"bar","rect":[0,0,10,10],
                "bind":{"gauge":"RPM","max":8000}}"#,
    )
    .unwrap();
    assert_eq!(s.bindings.len(), 1);
    let b = &s.bindings[0];
    assert_eq!(b.node, top(&s));
    assert_eq!(b.gauge.name, "RPM");
    assert_eq!(b.unit, Unit::RPM);
    assert_eq!((b.min, b.max, b.decimals), (0.0, 8000.0, 0));
    assert_eq!(b.target, BindTarget::Reading);
}

#[test]
fn text_binds_with_a_display_unit_and_decimals() {
    let s = scene(
        r#"{"type":"sevenseg","rect":[0,0,10,10],"text":"0",
                "bind":{"gauge":"CLNT","unit":"°F","decimals":1}}"#,
    )
    .unwrap();
    let b = &s.bindings[0];
    assert_eq!(b.unit, Unit::FAHRENHEIT);
    assert_eq!(b.decimals, 1);
    assert_eq!(b.target, BindTarget::Text);
    // No range is needed to show a number, so the sweep span defaults.
    assert_eq!((b.min, b.max), (0.0, 100.0));
}

#[test]
fn keyboard_spellings_of_a_unit_are_accepted() {
    for (typed, want) in [
        ("F", Unit::FAHRENHEIT),
        ("C", Unit::CELSIUS),
        ("lambda", Unit::LAMBDA),
        ("kph", Unit::KMH),
        ("psi", Unit::PSI),
    ] {
        assert_eq!(unit_by_symbol(typed), Some(want), "{typed}");
    }
    assert_eq!(unit_by_symbol("furlongs"), None);
}

#[test]
fn every_unit_the_spec_has_is_in_the_table() {
    // The gauges' own units are the one enumeration the spec exposes; if
    // one of them is not in UNITS the table has fallen behind.
    for g in ALL_GAUGES {
        assert!(
            units::UNITS.contains(&g.unit),
            "{} is stored in {:?}, which unit_by_symbol cannot name",
            g.name,
            g.unit
        );
    }
    assert!(units_for(cogware_can::Quantity::Pressure).count() >= 4);
}

#[test]
fn bindings_on_children_are_collected_in_document_order() {
    let s = scene(
        r#"{"type":"panel","rect":[0,0,10,10],"children":[
                 {"type":"bar","rect":[0,0,5,5],"bind":{"gauge":"RPM","max":1}},
                 {"type":"led","rect":[5,0,5,5],"bind":{"gauge":"MAP","max":1}}]}"#,
    )
    .unwrap();
    let names: Vec<&str> = s.bindings.iter().map(|b| b.gauge.name).collect();
    assert_eq!(names, ["RPM", "MAP"]);
}

#[test]
fn a_reading_without_a_range_is_refused() {
    assert_eq!(
        scene(r#"{"type":"bar","rect":[0,0,10,10],"bind":{"gauge":"RPM"}}"#).unwrap_err(),
        BuildError::Missing { field: "max" }
    );
}

#[test]
fn a_gauge_the_spec_does_not_have_is_refused_by_name() {
    assert_eq!(
        scene(r#"{"type":"bar","rect":[0,0,10,10],"bind":{"gauge":"RMP","max":1}}"#).unwrap_err(),
        BuildError::UnknownGauge("RMP".into())
    );
    assert_eq!(
        scene(r#"{"type":"bar","rect":[0,0,10,10],"bind":{"max":1}}"#).unwrap_err(),
        BuildError::Missing { field: "gauge" }
    );
}

#[test]
fn a_unit_of_the_wrong_dimension_is_refused() {
    assert_eq!(
        scene(
            r#"{"type":"bar","rect":[0,0,10,10],
                    "bind":{"gauge":"RPM","unit":"psi","max":1}}"#
        )
        .unwrap_err(),
        BuildError::WrongUnit {
            gauge: "RPM",
            unit: "psi".into()
        }
    );
    assert_eq!(
        scene(
            r#"{"type":"bar","rect":[0,0,10,10],
                    "bind":{"gauge":"RPM","unit":"furlongs","max":1}}"#
        )
        .unwrap_err(),
        BuildError::UnknownUnit("furlongs".into())
    );
}

#[test]
fn a_widget_with_nothing_to_show_cannot_be_bound() {
    assert_eq!(
        scene(r#"{"type":"panel","rect":[0,0,10,10],"bind":{"gauge":"RPM","max":1}}"#).unwrap_err(),
        BuildError::BadField { field: "bind" }
    );
}

fn with_top(extra: &str) -> Result<Scene, BuildError> {
    let src = alloc::format!(
        r#"{{"width":10,"height":10,{extra}"root":{{"type":"panel","rect":[0,0,1,1]}}}}"#
    );
    build_scene(&parse(&src).expect("must parse"))
}

#[test]
fn a_node_address_is_read_as_a_number_or_as_hex() {
    assert_eq!(with_top(r#""node":1,"#).unwrap().node, Some(1));
    assert_eq!(with_top(r#""node":"0x01","#).unwrap().node, Some(1));
    assert_eq!(with_top(r#""node":"0X2a","#).unwrap().node, Some(42));
    assert_eq!(with_top("").unwrap().node, None);
}

#[test]
fn the_reserved_node_addresses_are_refused() {
    assert_eq!(
        with_top(r#""node":0,"#).unwrap_err(),
        BuildError::ReservedNode(0)
    );
    assert_eq!(
        with_top(r#""node":"0xff","#).unwrap_err(),
        BuildError::ReservedNode(0xff)
    );
}

#[test]
fn a_malformed_node_address_is_refused() {
    for bad in [
        r#""node":"0x1G","#,
        r#""node":"7","#,
        r#""node":300,"#,
        r#""node":true,"#,
    ] {
        assert_eq!(
            with_top(bad).unwrap_err(),
            BuildError::BadField { field: "node" },
            "{bad}"
        );
    }
}

#[test]
fn a_shape_is_read_and_defaults_to_a_rectangle() {
    assert_eq!(with_top(r#""shape":"round","#).unwrap().shape, Shape::Round);
    assert_eq!(with_top("").unwrap().shape, Shape::Rect);
    assert_eq!(
        with_top(r#""shape":"hexagon","#).unwrap_err(),
        BuildError::BadField { field: "shape" }
    );
    assert_eq!(Shape::parse(Shape::Round.name()), Some(Shape::Round));
}

/// A tachometer that gives its first thousand revs a quarter of its cells.
const BENT: &str = r#"{"type":"segbar","rect":[0,0,80,10],"segments":40,
    "bind":{"gauge":"RPM","stops":[[0,0],[1000,0.25],[7000,1]]}}"#;

#[test]
fn a_bent_scale_runs_straight_between_its_stops_and_holds_past_its_ends() {
    let s = scene(BENT).unwrap();
    let b = &s.bindings[0];
    assert_eq!(
        (b.min, b.max),
        (0.0, 7000.0),
        "the ends come from the stops"
    );
    for (shown, fraction) in [
        (-50.0, 0.0),
        (0.0, 0.0),
        (500.0, 0.125),
        (1000.0, 0.25),
        (4000.0, 0.625),
        (7000.0, 1.0),
        (9000.0, 1.0),
    ] {
        assert!((b.fraction(shown) - fraction).abs() < 1e-6, "{shown}");
    }
    assert_eq!(b.fraction(f32::NAN), 0.0);
    // Ten cells below a thousand and five to each thousand above it.
    assert_eq!(crate::widget::lit_segments(b.fraction(1000.0), 40), 10);
    assert_eq!(crate::widget::lit_segments(b.fraction(2000.0), 40), 15);
}

#[test]
fn a_fraction_reads_back_as_the_value_that_sits_there() {
    let s = scene(BENT).unwrap();
    let b = &s.bindings[0];
    for shown in [0.0, 250.0, 1000.0, 1200.0, 6999.0, 7000.0] {
        assert!(
            (b.value_at(b.fraction(shown)) - shown).abs() < 0.01,
            "{shown}"
        );
    }
    assert_eq!(b.value_at(-1.0), 0.0);
    assert_eq!(b.value_at(2.0), 7000.0);
    assert_eq!(b.value_at(f32::NAN), 0.0);

    let straight =
        scene(r#"{"type":"bar","rect":[0,0,80,10],"bind":{"gauge":"RPM","min":400,"max":7500}}"#)
            .unwrap();
    let b = &straight.bindings[0];
    assert!((b.value_at(0.0) - 400.0).abs() < 0.01);
    assert!((b.value_at(b.fraction(1000.0)) - 1000.0).abs() < 0.01);
}

#[test]
fn stops_that_double_back_or_say_too_little_are_refused() {
    for stops in [
        "[[0,0]]",
        "[[0,0],[0,1]]",
        "[[1000,0],[500,1]]",
        "[[0,0.5],[1000,0.2]]",
        "[[0,0],[1000,1.5]]",
        "[[0,0],[1000]]",
        "7",
    ] {
        let src = alloc::format!(
            r#"{{"type":"bar","rect":[0,0,80,10],"bind":{{"gauge":"RPM","stops":{stops}}}}}"#
        );
        assert_eq!(
            scene(&src).unwrap_err(),
            BuildError::BadField { field: "stops" },
            "{stops}"
        );
    }
}
