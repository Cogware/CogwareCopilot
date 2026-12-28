// SPDX-License-Identifier: GPL-3.0-only
//! Tell-tale switches: one per bound lamp, applied and restored with the frame.

use super::*;
use copilot::asset::Scene;
use copilot::scene::{build_scene, parse};

/// Build a scene from its root widget, as the preview does.
fn scene(root: &str) -> Scene {
    let src = format!(r#"{{"width":100,"height":100,"root":{root}}}"#);
    build_scene(&parse(&src).expect("must parse")).expect("must build")
}

/// A panel holding a led on `OIL_PRESSURE` and a label on `LOW_FUEL`.
fn lamps_scene() -> Scene {
    scene(
        r#"{"type":"panel","rect":[0,0,100,100],"children":[
             {"type":"led","rect":[0,0,10,10],"name":"oil","level":0.0,
              "bind":{"indicator":"OIL_PRESSURE"}},
             {"type":"label","rect":[0,20,60,10],"name":"fuel","text":"LOW FUEL",
              "visible":false,
              "bind":{"indicator":"LOW_FUEL","property":"visible"}}]}"#,
    )
}

#[test]
fn a_bound_lamp_gets_a_switch_and_its_bank_gets_no_slider() {
    // One slider on INDICATORS1 would drive all thirty-two of its lamps
    // together, which is not a thing anybody wants to do.
    let s = lamps_scene();
    let mut d = Driver::default();
    d.sync(&s.tree, &s.bindings, &[], &[]);
    assert_eq!(d.lamps.len(), 2);
    assert!(d.lamps.contains_key("OIL_PRESSURE"));
    assert!(d.lamps.contains_key("LOW_FUEL"));
    assert!(
        d.gauges.is_empty(),
        "a tell-tale bank turned up as a gauge slider: {:?}",
        d.gauges.keys().collect::<Vec<_>>()
    );
}

#[test]
fn a_lamp_opens_at_what_the_file_draws() {
    // Switching the driver on must change nothing until a switch moves.
    let s = scene(
        r#"{"type":"led","rect":[0,0,10,10],"level":1.0,
            "bind":{"indicator":"ABS"}}"#,
    );
    let mut d = Driver::default();
    d.sync(&s.tree, &s.bindings, &[], &[]);
    assert_eq!(d.lamps.get("ABS"), Some(&true), "the file draws it lit");
}

#[test]
fn flicking_a_switch_lights_the_widget_it_drives() {
    let mut s = lamps_scene();
    let mut d = Driver::default();
    d.sync(&s.tree, &s.bindings, &[], &[]);
    d.enabled = true;
    *d.lamps.get_mut("OIL_PRESSURE").expect("a switch") = true;

    let saved = d.apply(&mut s.tree, &s.bindings);
    let oil = s.tree.find("oil").expect("the led");
    assert_eq!(
        s.tree.get(oil).expect("it exists").kind.reading(),
        Some(1.0)
    );
    Driver::restore(&mut s.tree, saved);
    assert_eq!(
        s.tree.get(oil).expect("it exists").kind.reading(),
        Some(0.0)
    );
}

#[test]
fn a_lamp_that_hides_a_widget_is_put_back_when_the_frame_is_done() {
    // A `visible` binding moves the flag and leaves the kind alone, so a
    // restore that only put the kind back would leave the widget hidden.
    let mut s = lamps_scene();
    let mut d = Driver::default();
    d.sync(&s.tree, &s.bindings, &[], &[]);
    d.enabled = true;
    *d.lamps.get_mut("LOW_FUEL").expect("a switch") = true;

    let fuel = s.tree.find("fuel").expect("the warning");
    assert!(!s.tree.get(fuel).unwrap().visible, "the file hides it");
    let saved = d.apply(&mut s.tree, &s.bindings);
    assert!(s.tree.get(fuel).unwrap().visible, "the switch showed it");
    Driver::restore(&mut s.tree, saved);
    assert!(
        !s.tree.get(fuel).unwrap().visible,
        "the preview kept the driver's visibility after the frame"
    );
}

#[test]
fn a_lamp_that_leaves_the_scene_loses_its_switch() {
    let mut d = Driver::default();
    let s = lamps_scene();
    d.sync(&s.tree, &s.bindings, &[], &[]);
    assert_eq!(d.lamps.len(), 2);

    let fewer = scene(r#"{"type":"led","rect":[0,0,10,10],"bind":{"indicator":"OIL_PRESSURE"}}"#);
    d.sync(&fewer.tree, &fewer.bindings, &[], &[]);
    assert_eq!(d.lamps.len(), 1);
    assert!(d.lamps.contains_key("OIL_PRESSURE"));
}

#[test]
fn a_switch_keeps_its_position_across_a_reload() {
    // Editing the file must not put out a lamp somebody is looking at.
    let mut d = Driver::default();
    let s = lamps_scene();
    d.sync(&s.tree, &s.bindings, &[], &[]);
    *d.lamps.get_mut("OIL_PRESSURE").unwrap() = true;
    d.sync(&s.tree, &s.bindings, &[], &[]);
    assert_eq!(d.lamps.get("OIL_PRESSURE"), Some(&true));
}

#[test]
fn resetting_the_channels_leaves_the_lamps_alone() {
    // A reset that put every tell-tale out would undo the one thing a
    // person checking a dark panel is doing.
    let mut d = Driver::default();
    let s = lamps_scene();
    d.sync(&s.tree, &s.bindings, &[], &[]);
    *d.lamps.get_mut("OIL_PRESSURE").unwrap() = true;
    d.reset();
    assert_eq!(d.lamps.get("OIL_PRESSURE"), Some(&true));
}

#[test]
fn a_disabled_driver_touches_neither_lamp_nor_widget() {
    let mut s = lamps_scene();
    let mut d = Driver::default();
    d.sync(&s.tree, &s.bindings, &[], &[]);
    *d.lamps.get_mut("OIL_PRESSURE").unwrap() = true;
    assert!(d.apply(&mut s.tree, &s.bindings).is_empty());
    let oil = s.tree.find("oil").unwrap();
    assert_eq!(s.tree.get(oil).unwrap().kind.reading(), Some(0.0));
}
