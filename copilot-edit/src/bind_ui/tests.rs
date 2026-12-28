// SPDX-License-Identifier: GPL-3.0-only
//! A binding written by the pane reads back as the binding it was.

use super::draft::{default_span, num};
use super::*;
use copilot::cogware_can::indicators::Indicator;
use copilot::cogware_can::{BAT_VOL, CLNT, GEAR, MAP, RPM};

/// The binding a `bind` object produces on a widget of `kind`.
fn bound(kind: &str, json: &str) -> Binding {
    let text = if kind == "label" || kind == "sevenseg" {
        r#","text":"0""#
    } else {
        ""
    };
    let src = format!(
        r#"{{"width":10,"height":10,"root":{{"type":"{kind}","rect":[0,0,10,10]{text},"bind":{json}}}}}"#
    );
    let doc = copilot::scene::parse(&src).unwrap_or_else(|e| panic!("{e:?}: {src}"));
    let mut s = copilot::scene::build_scene(&doc).unwrap_or_else(|e| panic!("{e:?}: {src}"));
    s.bindings.remove(0)
}

#[test]
fn a_fresh_binding_builds_and_spans_something() {
    for g in [&RPM, &CLNT, &MAP, &BAT_VOL, &GEAR] {
        let d = Draft::fresh(g, BindTarget::Reading);
        let b = bound("bar", &d.json(BindTarget::Reading));
        assert_eq!(b.gauge.name, g.name);
        assert_eq!(b.unit, g.unit, "fresh means the gauge's own unit");
        assert!(b.max > b.min, "{}: {:?}", g.name, d);
    }
}

#[test]
fn a_tell_tale_binding_survives_the_pane() {
    // A binding to one lamp is a binding to one *bit*. Written back as
    // `{"gauge": "INDICATORS1"}` it would light the widget whenever any of
    // that bank's thirty-two lamps is on.
    let b = bound("led", r#"{ "indicator": "OIL_PRESSURE" }"#);
    assert_eq!(b.indicator, Some(Indicator::OilPressure));

    let d = Draft::of(&b);
    let written = d.json(BindTarget::Reading);
    assert!(
        !written.contains("INDICATORS"),
        "the pane wrote the bank instead of the lamp: {written}"
    );
    let back = bound("led", &written);
    assert_eq!(
        back.indicator,
        Some(Indicator::OilPressure),
        "the lamp did not survive: {written}"
    );
    assert_eq!(Draft::of(&back), d, "what was written is what is read");
}

#[test]
fn a_lamp_writes_its_name_and_nothing_it_has_no_use_for() {
    // A bit has no unit, no range and no transform. Writing them would
    // only be a second place for the file to disagree with itself.
    let d = Draft::fresh_lamp(Indicator::LowFuel, BindTarget::Reading);
    assert_eq!(
        d.json(BindTarget::Reading),
        r#"{ "indicator": "LOW_FUEL" }"#
    );
    // The bank is worked out, never asked for.
    assert_eq!(d.gauge.name, "INDICATORS1");
    assert_eq!(
        bound("led", &d.json(BindTarget::Reading)).gauge.name,
        "INDICATORS1"
    );

    // A lamp on a second bank lands on the second gauge, still by name.
    let two = Draft::fresh_lamp(Indicator::PitLimiter, BindTarget::Reading);
    assert_eq!(two.gauge.name, "INDICATORS2");
    assert_eq!(
        bound("led", &two.json(BindTarget::Reading)).indicator,
        Some(Indicator::PitLimiter)
    );
}

#[test]
fn a_lamp_that_shows_a_widget_keeps_saying_so() {
    // The property is the one key a lamp still needs: it is what makes a
    // printed symbol appear rather than a rectangle brighten.
    let b = bound(
        "led",
        r#"{ "indicator": "OVERHEAT", "property": "visible" }"#,
    );
    let written = Draft::of(&b).json(BindTarget::Reading);
    assert_eq!(
        written,
        r#"{ "indicator": "OVERHEAT", "property": "visible" }"#
    );
    let back = bound("led", &written);
    assert_eq!(back.target, BindTarget::Visible);
    assert_eq!(back.indicator, Some(Indicator::Overheat));
}

#[test]
fn every_lamp_the_spec_has_survives_being_written_and_read() {
    // Sixty-four bits across two banks, each of which has to come back as
    // itself rather than as its neighbour or as its bank.
    for ind in copilot::cogware_can::indicators::ALL_INDICATORS {
        let d = Draft::fresh_lamp(*ind, BindTarget::Reading);
        let b = bound("led", &d.json(BindTarget::Reading));
        assert_eq!(b.indicator, Some(*ind), "{}", ind.name());
        assert_eq!((b.min, b.max), (0.0, 1.0), "{}", ind.name());
    }
}

#[test]
fn an_axis_the_widget_is_bound_on_is_never_dropped() {
    // The blocks written back are built from the axis list, so an axis
    // missing from it is an axis deleted. A led's own axis is `value`; a
    // `visible` binding is not, and still has to be listed.
    let led = copilot::widget::Kind::Led {
        color: copilot::Color::WHITE,
        level: 0.0,
        glow: 0.0,
        off: copilot::Color::TRANSPARENT,
        mask: None,
        symbol: None,
        print: Default::default(),
    };
    let b = bound(
        "led",
        r#"{ "indicator": "LOW_FUEL", "property": "visible" }"#,
    );
    assert_eq!(
        axes(&led, &[&b], false),
        vec![BindTarget::Reading, BindTarget::Visible],
        "the visible binding had nowhere to be written back from"
    );
    // And a widget bound the ordinary way grows no extra group.
    let plain = bound("led", r#"{ "indicator": "ABS" }"#);
    assert_eq!(axes(&led, &[&plain], false), vec![BindTarget::Reading]);
    assert_eq!(axes(&led, &[], false), vec![BindTarget::Reading]);
}

#[test]
fn a_gauge_and_a_lamp_are_two_different_choices() {
    // `INDICATORS1` is a real gauge and a legitimate thing to bind to --
    // it is just not what "the oil lamp" means. The picker has to be able
    // to say both, which a bare name cannot.
    let bank = Draft::fresh(&copilot::cogware_can::INDICATORS1, BindTarget::Reading);
    let lamp = Draft::fresh_lamp(Indicator::OilPressure, BindTarget::Reading);
    assert_ne!(bank.pick(), lamp.pick());
    assert_eq!(bank.gauge.name, lamp.gauge.name, "same bank, all the same");
    assert!(bank.json(BindTarget::Reading).contains(r#""gauge""#));
    assert!(lamp.json(BindTarget::Reading).contains(r#""indicator""#));
}

#[test]
fn json_leaves_defaults_out_and_round_trips() {
    let d = Draft {
        gauge: &CLNT,
        indicator: None,
        unit: Unit::FAHRENHEIT,
        divide: 1.0,
        offset: 0.0,
        min: 120.0,
        max: 270.0,
        decimals: 3,
        pad: 2,
        target: BindTarget::Reading,
        stops: Vec::new(),
        switch: None,
    };
    // A reading has no digits to format, so it never writes any.
    assert_eq!(
        d.json(BindTarget::Reading),
        r#"{ "gauge": "CLNT", "unit": "°F", "min": 120, "max": 270 }"#
    );
    let b = bound("segbar", &d.json(BindTarget::Reading));
    assert_eq!((b.unit, b.min, b.max), (Unit::FAHRENHEIT, 120.0, 270.0));

    let t = Draft {
        target: BindTarget::Text,
        min: 0.0,
        unit: Unit::CELSIUS,
        ..d
    };
    assert_eq!(
        t.json(BindTarget::Text),
        r#"{ "gauge": "CLNT", "max": 270, "decimals": 3, "pad": 2 }"#
    );
    let b = bound("sevenseg", &t.json(BindTarget::Text));
    assert_eq!((b.decimals, b.pad, b.min), (3, 2, 0.0));
    assert_eq!(Draft::of(&b), t, "what was written is what is read");
}

#[test]
fn the_property_key_is_written_only_when_it_says_something() {
    // A bank's natural axis is its reading, so a height binding has to
    // name itself and a value binding must not.
    let along = Draft::fresh(&RPM, BindTarget::Reading);
    let up = Draft::fresh(&MAP, BindTarget::Height);
    assert!(!along.json(BindTarget::Reading).contains("property"));
    assert!(
        up.json(BindTarget::Reading)
            .contains(r#""property": "height""#)
    );

    // And both survive the round trip through a two-axis widget.
    let src = format!(
        r#"{{"width":10,"height":10,"root":{{"type":"segbar","rect":[0,0,10,10],
            "bind":[{}, {}]}}}}"#,
        along.json(BindTarget::Reading),
        up.json(BindTarget::Reading)
    );
    let doc = copilot::scene::parse(&src).unwrap_or_else(|e| panic!("{e:?}: {src}"));
    let s = copilot::scene::build_scene(&doc).unwrap_or_else(|e| panic!("{e:?}: {src}"));
    assert_eq!(s.bindings.len(), 2);
    assert_eq!(Draft::of(&s.bindings[0]), along);
    assert_eq!(Draft::of(&s.bindings[1]), up);
}

#[test]
fn changing_the_unit_carries_the_range_across() {
    let mut d = Draft::fresh(&CLNT, BindTarget::Reading);
    d.min = 0.0;
    d.max = 100.0;
    d.set_unit(Unit::FAHRENHEIT);
    assert!(
        (d.min - 32.0).abs() < 1e-3 && (d.max - 212.0).abs() < 1e-3,
        "{d:?}"
    );
    // A raw gauge has nothing to convert to, and keeps its numbers.
    let mut r = Draft::fresh(&GEAR, BindTarget::Text);
    r.set_unit(Unit::RAW);
    assert_eq!(
        (r.min, r.max),
        default_span(copilot::cogware_can::Quantity::Raw)
    );
}

#[test]
fn a_transform_is_written_and_read_back() {
    let mut d = Draft::fresh(&RPM, BindTarget::Text);
    d.divide = 100.0;
    d.max = 80.0;
    assert_eq!(
        d.json(BindTarget::Text),
        r#"{ "gauge": "RPM", "divide": 100, "max": 80 }"#
    );
    assert_eq!(Draft::of(&bound("sevenseg", &d.json(BindTarget::Text))), d);

    // A default transform says nothing at all.
    let plain = Draft::fresh(&RPM, BindTarget::Reading);
    assert!(
        !plain.json(BindTarget::Reading).contains("divide"),
        "{}",
        plain.json(BindTarget::Reading)
    );
    assert!(
        !plain.json(BindTarget::Reading).contains("offset"),
        "{}",
        plain.json(BindTarget::Reading)
    );
}

#[test]
fn changing_the_unit_keeps_the_range_in_what_the_widget_shows() {
    // A coolant gauge reading in tens of °C, switched to °F: 0..15 shown
    // is 0..150 °C, which is 32..302 °F, which is 3.2..30.2 shown.
    let mut d = Draft::fresh(&CLNT, BindTarget::Reading);
    d.divide = 10.0;
    d.min = 0.0;
    d.max = 15.0;
    d.set_unit(Unit::FAHRENHEIT);
    assert!((d.min - 3.2).abs() < 1e-3, "{d:?}");
    assert!((d.max - 30.2).abs() < 1e-3, "{d:?}");
}

#[test]
fn a_number_is_written_the_short_way() {
    assert_eq!(num(8000.0), "8000");
    assert_eq!(num(-15.0), "-15");
    assert_eq!(num(14.7), "14.7");
}

#[test]
fn small_nonzero_divisors_and_offsets_survive_serialisation() {
    let mut draft = Draft::fresh(&RPM, BindTarget::Reading);
    draft.divide = 0.001;
    draft.offset = 0.0001;
    draft.min = 0.0002;
    draft.max = 0.003;
    let back = Draft::of(&bound("bar", &draft.json(BindTarget::Reading)));
    assert_eq!(back, draft);
}

#[test]
fn a_bent_scale_is_written_back_as_it_was_read() {
    let source = r#"{"width":10,"height":10,"root":{"type":"segbar","rect":[0,0,10,10],
        "bind":{"gauge":"RPM","stops":[[0,0],[1000,0.25],[7000,1]]}}}"#;
    let scene = copilot::scene::build_scene(&copilot::scene::parse(source).unwrap()).unwrap();
    let d = Draft::of(&scene.bindings[0]);
    let written = d.json(BindTarget::Reading);
    assert_eq!(
        written,
        r#"{ "gauge": "RPM", "stops": [[0, 0], [1000, 0.25], [7000, 1]] }"#
    );
    let again = source.replace(
        r#"{"gauge":"RPM","stops":[[0,0],[1000,0.25],[7000,1]]}"#,
        &written,
    );
    let back = copilot::scene::build_scene(&copilot::scene::parse(&again).unwrap()).unwrap();
    assert_eq!(Draft::of(&back.bindings[0]), d);
}

#[test]
fn a_switch_is_written_without_a_range_and_reads_back() {
    let b = bound("led", r#"{"gauge":"RPM","on_from":3000}"#);
    let d = Draft::of(&b);
    assert_eq!(
        d.json(BindTarget::Reading),
        r#"{ "gauge": "RPM", "on_from": 3000 }"#
    );
    let band = bound("led", r#"{"gauge":"RPM","on_from":1000,"on_to":2000}"#);
    assert_eq!(
        Draft::of(&band).json(BindTarget::Reading),
        r#"{ "gauge": "RPM", "on_from": 1000, "on_to": 2000 }"#
    );
}

#[test]
fn a_switch_is_carried_into_the_unit_picked() {
    let b = bound("led", r#"{"gauge":"CLNT","on_from":100}"#);
    let mut d = Draft::of(&b);
    d.set_unit(Unit::FAHRENHEIT);
    assert_eq!(d.switch.and_then(|s| s.from), Some(212.0));
}

#[test]
fn print_is_offered_its_lit_axis_once_it_has_an_unlit_colour_and_writes_it_back() {
    let label = copilot::widget::Kind::Label {
        text: "OIL".into(),
        color: copilot::Color::WHITE,
        scale: 1,
        align: copilot::widget::Align::Left,
        valign: copilot::widget::VAlign::Top,
        font: 0,
    };
    assert_eq!(axes(&label, &[], false), vec![BindTarget::Text]);
    assert_eq!(
        axes(&label, &[], true),
        vec![BindTarget::Text, BindTarget::Lit]
    );
    // A bar has no second colour to go to, whatever it is told.
    let bar = copilot::widget::Kind::Bar {
        value: 0.0,
        fill: copilot::Color::WHITE,
        track: copilot::Color::BLACK,
        vertical: false,
        zones: Vec::new(),
    };
    assert_eq!(axes(&bar, &[], true), vec![BindTarget::Reading]);

    let d = Draft::fresh_lamp(
        copilot::scene::bind::indicator_by_name("LOW_FUEL").expect("a lamp"),
        BindTarget::Lit,
    );
    let json = d.json(BindTarget::Text);
    assert!(json.contains(r#""property": "lit""#), "{json}");
    let b = bound("label", &json);
    assert_eq!(b.target, BindTarget::Lit);
    assert_eq!(axis_name(b.target), "Lit or unlit");
}
