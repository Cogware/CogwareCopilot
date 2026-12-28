// SPDX-License-Identifier: GPL-3.0-only
//! Tests for `animate` blocks.

use super::*;
use crate::anim::{Easing, Repeat};
use crate::scene::parse;

fn scene(root: &str) -> Scene {
    let src = alloc::format!(r#"{{"width":100,"height":50,"root":{root}}}"#);
    build_scene(&parse(&src).expect("must parse")).expect("must build")
}

/// Run a scene's animations to `ms` and read its one bar.
///
/// In steps of a tenth of a second, which is the most a single tick moves.
fn bar_after(s: &mut Scene, ms: u64) -> f32 {
    for step in 0..=ms / 100 {
        s.anims.tick(&mut s.tree, step * 100_000);
    }
    let id = s.tree.get(crate::widget::ROOT).unwrap().children[0];
    match s.tree.get(id).unwrap().kind {
        crate::widget::Kind::Bar { value, .. } => value,
        ref other => panic!("expected a bar, got {other:?}"),
    }
}

#[test]
fn a_scene_without_animation_has_none() {
    let s = scene(r#"{"type":"bar","rect":[0,0,10,10]}"#);
    assert!(s.anims.is_empty());
}

#[test]
fn an_animate_block_is_collected() {
    let s = scene(
        r#"{"type":"bar","rect":[0,0,10,10],
                "animate":{"property":"value","from":0,"to":1}}"#,
    );
    assert_eq!(s.anims.len(), 1);
}

#[test]
fn animations_on_children_are_collected_too() {
    let s = scene(
        r#"{"type":"panel","rect":[0,0,10,10],"children":[
                 {"type":"bar","rect":[0,0,5,5],
                  "animate":{"property":"value","from":0,"to":1}},
                 {"type":"bar","rect":[5,0,5,5],
                  "animate":{"property":"x","from":0,"to":9}}]}"#,
    );
    assert_eq!(s.anims.len(), 2);
}

#[test]
fn optional_fields_default() {
    // The common case is a gauge sweeping between two readings; making
    // easing, repeat and duration mandatory would put five lines of
    // boilerplate on every one of them.
    let mut s = scene(
        r#"{"type":"bar","rect":[0,0,10,10],
                "animate":{"property":"value","from":0,"to":1}}"#,
    );
    assert_eq!(s.anims.len(), 1);
    // One second, in a straight line, once.
    assert!((bar_after(&mut s, 300) - 0.3).abs() < 1e-3);
    assert!(!s.anims.is_settled());
    assert_eq!(bar_after(&mut s, 1_000), 1.0);
    assert!(s.anims.is_settled(), "it ran again instead of stopping");
}

#[test]
fn every_easing_and_repeat_name_is_accepted() {
    for e in [
        "linear",
        "in_quad",
        "out_quad",
        "in_out_quad",
        "in_cubic",
        "out_cubic",
        "in_out_cubic",
        "step",
    ] {
        let src = alloc::format!(
            r#"{{"type":"bar","rect":[0,0,1,1],
                     "animate":{{"property":"value","from":0,"to":1,"easing":"{e}"}}}}"#
        );
        let curve = Easing::parse(e).expect("a name the format lists");
        let got = bar_after(&mut scene(&src), 300);
        assert!((got - curve.apply(0.3)).abs() < 1e-3, "{e} moved to {got}");
    }
    for r in ["once", "loop", "ping_pong"] {
        let src = alloc::format!(
            r#"{{"type":"bar","rect":[0,0,1,1],
                     "animate":{{"property":"value","from":0,"to":1,"repeat":"{r}"}}}}"#
        );
        // Three tenths into the second run: stopped, started over, or on
        // the way back down.
        let want = match Repeat::parse(r).expect("a name the format lists") {
            Repeat::Once => 1.0,
            Repeat::Loop => 0.3,
            Repeat::PingPong => 0.7,
        };
        let got = bar_after(&mut scene(&src), 1_300);
        assert!((got - want).abs() < 1e-3, "{r} left the bar at {got}");
    }
}

fn bad(root: &str) -> BuildError {
    let src = alloc::format!(r#"{{"width":100,"height":50,"root":{root}}}"#);
    build_scene(&parse(&src).expect("must parse")).unwrap_err()
}

#[test]
fn a_missing_animation_field_is_reported_by_name() {
    assert_eq!(
        bad(r#"{"type":"bar","rect":[0,0,1,1],"animate":{"from":0,"to":1}}"#),
        BuildError::Missing { field: "property" }
    );
    assert_eq!(
        bad(r#"{"type":"bar","rect":[0,0,1,1],"animate":{"property":"value","to":1}}"#),
        BuildError::Missing { field: "from" }
    );
    assert_eq!(
        bad(r#"{"type":"bar","rect":[0,0,1,1],"animate":{"property":"value","from":0}}"#),
        BuildError::Missing { field: "to" }
    );
}

#[test]
fn an_unknown_property_easing_or_repeat_is_rejected() {
    assert_eq!(
        bad(r#"{"type":"bar","rect":[0,0,1,1],
                    "animate":{"property":"colour","from":0,"to":1}}"#),
        BuildError::BadField { field: "property" }
    );
    assert_eq!(
        bad(r#"{"type":"bar","rect":[0,0,1,1],
                    "animate":{"property":"value","from":0,"to":1,"easing":"bounce"}}"#),
        BuildError::BadField { field: "easing" }
    );
    assert_eq!(
        bad(r#"{"type":"bar","rect":[0,0,1,1],
                    "animate":{"property":"value","from":0,"to":1,"repeat":"forever"}}"#),
        BuildError::BadField { field: "repeat" }
    );
}

#[test]
fn a_negative_duration_is_rejected_rather_than_wrapping() {
    assert_eq!(
        bad(r#"{"type":"bar","rect":[0,0,1,1],
                    "animate":{"property":"value","from":0,"to":1,"duration_ms":-5}}"#),
        BuildError::BadField {
            field: "duration_ms"
        }
    );
}
