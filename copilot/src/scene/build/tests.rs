// SPDX-License-Identifier: GPL-3.0-only
//! Tests for building a tree: the document's shape and each kind's defaults.

use super::*;
use crate::scene::parse;
use crate::widget::{
    Align, Kind, Lights, NeedleShape, Newest, ROOT, TrackShape, Tree, VAlign, Zone,
};
use crate::{Color, Rect};

mod anim;
mod extras;
mod gauges;
mod kinds;
mod marks;
mod mech;
mod reject;
mod ruler;

/// Build from source text, so the tests read as the scene files they are.
fn go(src: &str) -> Result<Tree, BuildError> {
    build(&parse(src).expect("test document must parse"))
}

fn doc(root: &str) -> alloc::string::String {
    alloc::format!(r#"{{"width":100,"height":50,"root":{root}}}"#)
}

/// The single child of ROOT, which is where the document's root lands.
fn top(t: &Tree) -> &crate::widget::Node {
    let id = t.get(ROOT).unwrap().children[0];
    t.get(id).unwrap()
}

/// The unlit colour the builder resolved for a lamp.
fn led_off(src: &str) -> Color {
    match top(&go(&doc(src)).expect("a lamp must build")).kind {
        Kind::Led { off, .. } => off,
        ref other => panic!("expected a lamp, got {other:?}"),
    }
}

#[test]
fn a_minimal_document_builds() {
    let t = go(&doc(r#"{"type":"panel","rect":[0,0,10,10]}"#)).unwrap();
    assert_eq!(t.len(), 2, "root plus the document's node");
    assert_eq!(top(&t).rect, Rect::new(0, 0, 10, 10));
}

#[test]
fn the_document_root_becomes_a_child_of_tree_root() {
    let t = go(&doc(r#"{"type":"panel","rect":[1,2,3,4]}"#)).unwrap();
    assert_eq!(t.get(ROOT).unwrap().children.len(), 1);
    assert_eq!(top(&t).parent, Some(ROOT));
}

#[test]
fn children_are_built_in_order() {
    let t = go(&doc(r#"{"type":"panel","rect":[0,0,10,10],"children":[
                 {"type":"panel","rect":[0,0,1,1],"name":"first"},
                 {"type":"panel","rect":[0,0,2,2],"name":"second"}]}"#))
    .unwrap();
    let kids = &top(&t).children;
    assert_eq!(kids.len(), 2);
    assert_eq!(t.get(kids[0]).unwrap().name.as_deref(), Some("first"));
    assert_eq!(t.get(kids[1]).unwrap().name.as_deref(), Some("second"));
}

#[test]
fn negative_coordinates_are_allowed() {
    let t = go(&doc(r#"{"type":"panel","rect":[-5,-9,10,10]}"#)).unwrap();
    assert_eq!(top(&t).rect, Rect::new(-5, -9, 10, 10));
}

#[test]
fn visible_defaults_true_and_can_be_set_false() {
    let t = go(&doc(r#"{"type":"panel","rect":[0,0,1,1]}"#)).unwrap();
    assert!(top(&t).visible);
    let t = go(&doc(r#"{"type":"panel","rect":[0,0,1,1],"visible":false}"#)).unwrap();
    assert!(!top(&t).visible);
}

#[test]
fn panel_background_defaults_transparent() {
    let t = go(&doc(r#"{"type":"panel","rect":[0,0,1,1]}"#)).unwrap();
    assert_eq!(
        top(&t).kind,
        Kind::Panel {
            background: Color::TRANSPARENT
        }
    );
}

#[test]
fn panel_background_is_read_from_hex() {
    let t = go(&doc(
        r##"{"type":"panel","rect":[0,0,1,1],"background":"#ff0000"}"##,
    ))
    .unwrap();
    assert_eq!(
        top(&t).kind,
        Kind::Panel {
            background: Color::rgb(255, 0, 0)
        }
    );
}

#[test]
fn frame_colour_defaults_white() {
    let t = go(&doc(r#"{"type":"frame","rect":[0,0,1,1]}"#)).unwrap();
    assert_eq!(
        top(&t).kind,
        Kind::Frame {
            color: Color::WHITE,
            width: 1,
            radius: 0,
        }
    );
}

#[test]
fn label_carries_its_text() {
    let t = go(&doc(r#"{"type":"label","rect":[0,0,1,1],"text":"88 mph"}"#)).unwrap();
    match &top(&t).kind {
        Kind::Label { text, color, .. } => {
            assert_eq!(text, "88 mph");
            assert_eq!(*color, Color::WHITE);
        }
        other => panic!("expected a label, got {other:?}"),
    }
}

#[test]
fn image_carries_its_index() {
    let t = go(&doc(r#"{"type":"image","rect":[0,0,1,1],"image":7}"#)).unwrap();
    assert_eq!(top(&t).kind, Kind::Image { image: 7 });
}

#[test]
fn bar_defaults_are_applied() {
    let t = go(&doc(r#"{"type":"bar","rect":[0,0,1,1]}"#)).unwrap();
    match top(&t).kind {
        Kind::Bar {
            value, vertical, ..
        } => {
            assert_eq!(value, 0.0);
            assert!(!vertical);
        }
        ref other => panic!("expected a bar, got {other:?}"),
    }
}

#[test]
fn a_bar_value_outside_the_range_clamps_rather_than_failing() {
    // A scene author typing 1.5 means "full", not "reject my file".
    for (input, want) in [("1.5", 1.0f32), ("-2", 0.0), ("0.25", 0.25)] {
        let src = alloc::format!(r#"{{"type":"bar","rect":[0,0,1,1],"value":{input}}}"#);
        let t = go(&doc(&src)).unwrap();
        match top(&t).kind {
            Kind::Bar { value, .. } => assert_eq!(value, want, "for {input}"),
            ref other => panic!("{other:?}"),
        }
    }
}

#[test]
fn an_integer_is_accepted_where_a_float_is_expected() {
    let t = go(&doc(r#"{"type":"bar","rect":[0,0,1,1],"value":1}"#)).unwrap();
    match top(&t).kind {
        Kind::Bar { value, .. } => assert_eq!(value, 1.0),
        ref other => panic!("{other:?}"),
    }
}
