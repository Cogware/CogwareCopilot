// SPDX-License-Identifier: GPL-3.0-only
//! Named channels and bound gauges: syncing with the file, applying and restoring.

use super::*;
use copilot::widget::{Align, Node, ROOT, VAlign};
use copilot::{Color, Rect};

fn node(name: &str, kind: Kind) -> Node {
    Node {
        rect: Rect::new(0, 0, 10, 10),
        kind,
        visible: true,
        antialias: None,
        lean: 0,
        name: Some(name.into()),
        children: Vec::new(),
        parent: None,
    }
}

fn bar(value: f32) -> Kind {
    Kind::Bar {
        value,
        fill: Color::rgb(1, 2, 3),
        track: Color::rgb(4, 5, 6),
        zones: Vec::new(),
        vertical: false,
    }
}

fn label(text: &str) -> Kind {
    Kind::Label {
        text: text.into(),
        color: Color::rgb(1, 2, 3),
        scale: 1,
        align: Align::Left,
        valign: VAlign::Top,
        font: 0,
    }
}

/// A tree holding one named bar at `value` and one named label.
fn tree(value: f32, text: &str) -> Tree {
    let mut t = Tree::new(Rect::new(0, 0, 100, 100));
    t.push(ROOT, node("rpm", bar(value))).expect("a bar");
    t.push(ROOT, node("speed", label(text))).expect("a label");
    t
}

fn channel(min: f32, max: f32, sweep: bool) -> Channel {
    Channel {
        value: 0.3,
        min,
        max,
        sweep,
        authored: 0.3,
    }
}

#[test]
fn the_sweep_runs_between_min_and_max_and_a_held_channel_ignores_it() {
    let ch = channel(0.25, 0.75, true);
    assert_eq!(ch.current(true, 0.0), 0.25);
    assert_eq!(ch.current(true, 1.0), 0.75);
    assert_eq!(ch.current(true, 0.5), 0.5);
    assert_eq!(channel(0.0, 1.0, false).current(true, 0.9), 0.3);
    // And a sweep that is not running leaves every channel at its value.
    assert_eq!(ch.current(false, 0.9), 0.3);
}

#[test]
fn a_new_name_starts_at_the_authored_value_with_the_full_range() {
    let mut d = Driver::default();
    d.sync(&tree(0.4, "88"), &[], &[], &[]);
    let ch = d.channels.get("rpm").expect("the bar");
    assert_eq!((ch.value, ch.min, ch.max, ch.sweep), (0.4, 0.0, 1.0, true));
    assert_eq!(d.labels.get("speed").map(|t| t.text.as_str()), Some("88"));
}

#[test]
fn a_vanished_name_is_dropped() {
    let mut d = Driver::default();
    d.sync(&tree(0.4, "88"), &[], &[], &[]);
    let mut t = Tree::new(Rect::new(0, 0, 100, 100));
    t.push(ROOT, node("other", bar(0.1))).expect("a bar");
    d.sync(&t, &[], &[], &[]);
    assert!(!d.channels.contains_key("rpm"), "{:?}", d.channels);
    assert!(d.labels.is_empty());
    assert!(d.channels.contains_key("other"));
}

#[test]
fn an_untouched_slider_follows_the_file() {
    // Editing the value in the inspector must show up in the values
    // pane, or the two disagree about what the gauge reads.
    let mut d = Driver::default();
    d.sync(&tree(0.4, "88"), &[], &[], &[]);
    d.sync(&tree(0.7, "99"), &[], &[], &[]);
    assert_eq!(d.channels["rpm"].value, 0.7);
    assert_eq!(d.labels["speed"].text, "99");
}

#[test]
fn a_moved_slider_survives_an_edit_to_the_file() {
    let mut d = Driver::default();
    d.sync(&tree(0.4, "88"), &[], &[], &[]);
    d.channels.get_mut("rpm").expect("the bar").value = 0.9;
    d.labels.get_mut("speed").expect("the label").text = "123".into();
    d.sync(&tree(0.7, "99"), &[], &[], &[]);
    assert_eq!(d.channels["rpm"].value, 0.9);
    assert_eq!(d.channels["rpm"].authored(), 0.7);
    assert_eq!(d.labels["speed"].text, "123");
    assert_eq!(d.labels["speed"].authored(), "99");
    // Until a reset, which is the way back to what the file says.
    d.reset();
    assert_eq!(d.channels["rpm"].value, 0.7);
    assert_eq!(d.labels["speed"].text, "99");
}

#[test]
fn apply_then_restore_leaves_the_tree_as_it_was() {
    let mut d = Driver::default();
    let mut t = tree(0.4, "88");
    d.sync(&t, &[], &[], &[]);
    d.enabled = true;
    d.channels.get_mut("rpm").expect("the bar").value = 0.9;
    d.labels.get_mut("speed").expect("the label").text = "123".into();

    d.enabled = false;
    assert!(
        d.apply(&mut t, &[]).is_empty(),
        "a disabled driver touched the tree"
    );
    d.enabled = true;
    let saved = d.apply(&mut t, &[]);
    let rpm = t.find("rpm").expect("rpm");
    let speed = t.find("speed").expect("speed");
    assert_eq!(t.get(rpm).expect("node").kind.reading(), Some(0.9));
    assert_eq!(t.get(speed).expect("node").kind.text(), Some("123"));

    Driver::restore(&mut t, saved);
    assert_eq!(t.get(rpm).expect("node").kind.reading(), Some(0.4));
    assert_eq!(t.get(speed).expect("node").kind.text(), Some("88"));
}

#[test]
fn every_gauge_kind_has_a_reading_and_a_panel_does_not() {
    let kinds = [
        bar(0.2),
        Kind::Arc {
            start: 0,
            end: 90,
            value: 0.2,
            thickness: 1,
            fill: Color::rgb(1, 1, 1),
            track: Color::rgb(2, 2, 2),
            zones: Vec::new(),
            segments: 0,
            gap: 0,
            cursor: None,
            cursor_size: 0,
            lights: copilot::widget::Lights::Bar,
        },
        Kind::Needle {
            start: 0,
            end: 90,
            value: 0.2,
            width: 1,
            color: Color::rgb(1, 1, 1),
            hub: 0,
            shape: copilot::widget::NeedleShape::Bar,
            tip: 0,
            tail: 0,
            inset: 0,
            length: 0,
            points: Vec::new(),
            image: 0,
            pivot: None,
            hub_color: Color::rgb(1, 1, 1),
            cap: 0,
            cap_color: Color::BLACK,
        },
        Kind::Led {
            color: Color::rgb(1, 1, 1),
            level: 0.2,
            glow: 0.1,
            off: Color::TRANSPARENT,
            mask: None,
            symbol: None,
            print: Default::default(),
        },
    ];
    for k in kinds {
        assert_eq!(k.reading(), Some(0.2), "{k:?}");
        let changed = k.with_reading(0.8).expect("a reading to change");
        assert_eq!(changed.reading(), Some(0.8), "{k:?}");
    }
    let panel = Kind::Panel {
        background: Color::rgb(0, 0, 0),
    };
    assert_eq!(panel.reading(), None);
    assert!(panel.with_reading(0.5).is_none());
}

#[test]
fn a_segbar_keeps_its_profile_when_driven() {
    // The one kind with a heap field: the value must change and the
    // curve must not go missing with it.
    let src = r#"{"width":10,"height":10,"root":{"type":"segbar","rect":[0,0,10,10],
        "value":0.2,"profile":[0.5,1.0]}}"#;
    let doc = copilot::scene::parse(src).expect("parses");
    let t = copilot::scene::build(&doc).expect("builds");
    let root = t.get(ROOT).expect("root");
    let seg = &t.get(root.children[0]).expect("the segbar").kind;
    let driven = seg.with_reading(0.8).expect("a reading");
    assert_eq!(driven.reading(), Some(0.8));
    let Kind::SegBar { profile, .. } = driven else {
        panic!("kind changed");
    };
    assert_eq!(profile, vec![0.5, 1.0]);
}

/// A bar bound to RPM and a label bound to coolant in °F.
fn bound() -> (Tree, Vec<Binding>) {
    let src = r#"{"width":100,"height":100,"root":{"type":"panel","rect":[0,0,100,100],
        "children":[
          {"type":"bar","rect":[0,0,10,10],"name":"rpm","value":0.25,
           "bind":{"gauge":"RPM","max":8000}},
          {"type":"label","rect":[0,20,10,10],"text":"32",
           "bind":{"gauge":"CLNT","unit":"F","min":32,"max":212}}]}}"#;
    let doc = copilot::scene::parse(src).expect("parses");
    let s = copilot::scene::build_scene(&doc).expect("builds");
    (s.tree, s.bindings)
}

#[test]
fn a_slider_reaches_a_widget_that_divides_its_reading() {
    // The tachometer digits: the widget shows hundreds, the slider must
    // still be in rpm, and the two have to agree.
    let src = r#"{"width":100,"height":100,"root":{"type":"panel","rect":[0,0,100,100],
        "children":[
          {"type":"sevenseg","rect":[0,0,10,10],"text":"12",
           "bind":{"gauge":"RPM","divide":100,"min":0,"max":80}}]}}"#;
    let doc = copilot::scene::parse(src).expect("parses");
    let s = copilot::scene::build_scene(&doc).expect("builds");
    let (mut t, b) = (s.tree, s.bindings);

    let mut d = Driver::default();
    d.sync(&t, &b, &[], &[]);
    let ch = &d.gauges["RPM"];
    assert_eq!(
        (ch.min, ch.max),
        (0.0, 8000.0),
        "the slider is in rpm, not hundreds"
    );
    assert_eq!(
        ch.authored(),
        1200.0,
        "the file draws 12, which is 1200 rpm"
    );

    d.enabled = true;
    d.gauges.get_mut("RPM").expect("rpm").value = 4500.0;
    d.apply(&mut t, &b);
    assert_eq!(t.get(b[0].node).expect("node").kind.text(), Some("45"));
}

#[test]
fn a_bound_widget_is_driven_by_its_gauge_in_the_unit_the_bus_carries() {
    let (mut t, b) = bound();
    let mut d = Driver::default();
    d.sync(&t, &b, &[], &[]);
    // Bound widgets are the gauge's business, not a name channel's.
    assert!(!d.channels.contains_key("rpm"), "{:?}", d.channels);
    let rpm = &d.gauges["RPM"];
    assert_eq!((rpm.min, rpm.max), (0.0, 8000.0));
    assert_eq!(rpm.authored(), 2000.0, "a quarter of the bar is 2000 rpm");
    // 32..212 °F is 0..100 °C, and "32" on the label is freezing.
    let clt = &d.gauges["CLNT"];
    assert!(
        clt.min.abs() < 1e-3 && (clt.max - 100.0).abs() < 1e-3,
        "{clt:?}"
    );
    assert!(clt.authored().abs() < 1e-3, "{clt:?}");

    d.enabled = true;
    d.gauges.get_mut("RPM").expect("rpm").value = 4000.0;
    d.gauges.get_mut("CLNT").expect("clnt").value = 100.0;
    let saved = d.apply(&mut t, &b);
    let bar = t.find("rpm").expect("the bar");
    let label = b[1].node;
    assert_eq!(t.get(bar).expect("node").kind.reading(), Some(0.5));
    assert_eq!(t.get(label).expect("node").kind.text(), Some("212"));
    Driver::restore(&mut t, saved);
    assert_eq!(t.get(bar).expect("node").kind.reading(), Some(0.25));
    assert_eq!(t.get(label).expect("node").kind.text(), Some("32"));
}

/// A built scene and its driver, synced.
fn driven(root: &str) -> Driver {
    let source = format!(r#"{{"width":100,"height":50,"root":{root}}}"#);
    let scene = copilot::scene::build_scene(&copilot::scene::parse(&source).unwrap()).unwrap();
    let mut d = Driver::default();
    d.sync(&scene.tree, &scene.bindings, &[], &[]);
    d
}

#[test]
fn a_gauge_sweeps_the_scale_of_its_bar_and_not_the_default_span_of_its_readout() {
    // The readout names no range, which reads as 0..100 mph; the bar beside
    // it runs 25..80. Sweeping the wider one would park the bar at each end.
    let d = driven(
        r#"{"type":"panel","rect":[0,0,100,50],"children":[
            {"type":"sevenseg","rect":[0,0,50,20],"text":"0",
             "bind":{"gauge":"VSS","unit":"mph"}},
            {"type":"segbar","rect":[0,20,50,10],
             "bind":{"gauge":"VSS","unit":"mph","min":25,"max":80}}]}"#,
    );
    let ch = &d.gauges["VSS"];
    let mph = d.units["VSS"];
    assert_eq!(mph.symbol, "mph", "both widgets show it in mph");
    let shown = |v: f32| copilot::cogware_can::VSS.unit.convert(v, mph).unwrap();
    assert!((shown(ch.min) - 25.0).abs() < 0.01 && (shown(ch.max) - 80.0).abs() < 0.01);
}

#[test]
fn a_gauge_only_a_readout_shows_keeps_the_readouts_own_range() {
    let d = driven(
        r#"{"type":"sevenseg","rect":[0,0,50,20],"text":"0",
            "bind":{"gauge":"RPM","divide":100,"max":90}}"#,
    );
    let ch = &d.gauges["RPM"];
    assert_eq!((ch.min, ch.max), (0.0, 9000.0));
}

#[test]
fn widgets_that_disagree_about_a_unit_leave_the_row_in_the_buss_own() {
    let d = driven(
        r#"{"type":"panel","rect":[0,0,100,50],"children":[
            {"type":"bar","rect":[0,0,50,10],"bind":{"gauge":"CLNT","unit":"F","max":270}},
            {"type":"bar","rect":[0,20,50,10],"bind":{"gauge":"CLNT","max":130}}]}"#,
    );
    assert!(!d.units.contains_key("CLNT"));
    assert!(d.gauges.contains_key("CLNT"));
}

#[test]
fn a_bent_scale_offers_its_two_ends_and_reads_its_authored_value_through_the_bend() {
    let d = driven(
        r#"{"type":"segbar","rect":[0,0,50,10],"value":0.25,
            "bind":{"gauge":"RPM","stops":[[0,0],[1000,0.25],[7000,1]]}}"#,
    );
    let ch = &d.gauges["RPM"];
    assert_eq!((ch.min, ch.max, ch.authored()), (0.0, 7000.0, 1000.0));
}
