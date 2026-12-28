// SPDX-License-Identifier: GPL-3.0-only
//! Animations advancing against a caller-supplied clock.

use super::*;
use crate::widget::{Kind, Node, ROOT};
use crate::{Color, Rect};

const MS: u64 = 1_000;

fn tree_with_bar() -> (Tree, NodeId) {
    let mut t = Tree::new(Rect::new(0, 0, 100, 100));
    let id = t
        .push(
            ROOT,
            Node {
                rect: Rect::new(0, 0, 10, 10),
                kind: Kind::Bar {
                    value: 0.0,
                    fill: Color::WHITE,
                    track: Color::BLACK,
                    zones: alloc::vec::Vec::new(),
                    vertical: false,
                },
                visible: true,
                antialias: None,
                lean: 0,
                name: None,
                children: alloc::vec::Vec::new(),
                parent: None,
            },
        )
        .unwrap();
    t.clear_damage();
    (t, id)
}

fn bar_value(t: &Tree, id: NodeId) -> f32 {
    match t.get(id).unwrap().kind {
        Kind::Bar { value, .. } => value,
        ref k => panic!("expected a bar, got {k:?}"),
    }
}

fn anim(id: NodeId, repeat: Repeat) -> Animation {
    Animation::new(
        id,
        Property::BarValue,
        0.0,
        1.0,
        100,
        Easing::Linear,
        repeat,
    )
}

#[test]
fn the_first_tick_establishes_a_baseline_and_moves_nothing() {
    // A scene loaded at an arbitrary clock value must not jump on its
    // first frame by however large that value happens to be.
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(anim(id, Repeat::Once));
    a.tick(&mut t, 9_999_999_999);
    assert_eq!(bar_value(&t, id), 0.0);
    assert!(t.damage().is_empty());
}

#[test]
fn a_value_advances_and_marks_damage() {
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(anim(id, Repeat::Once));
    a.tick(&mut t, 0);
    a.tick(&mut t, 50 * MS);
    assert!((bar_value(&t, id) - 0.5).abs() < 1e-3, "halfway");
    assert!(!t.damage().is_empty(), "a moved gauge must be repainted");
}

#[test]
fn a_value_animation_sweeps_every_kind_with_a_reading() {
    // It moved bars alone, and a dial told to demonstrate itself sat still.
    let doc = crate::scene::parse(
        r#"{ "width": 200, "height": 200, "root": { "type": "panel",
            "rect": [0, 0, 200, 200], "children": [
            { "type": "needle", "name": "n", "rect": [0, 0, 100, 100] },
            { "type": "arc", "name": "a", "rect": [100, 0, 100, 100] },
            { "type": "led", "name": "l", "rect": [0, 100, 20, 20] }
        ] } }"#,
    )
    .unwrap();
    let mut t = crate::scene::build_scene(&doc).unwrap().tree;
    t.clear_damage();
    let mut a = Animator::new();
    let ids = ["n", "a", "l"].map(|name| t.find(name).unwrap());
    for id in ids {
        a.push(anim(id, Repeat::Once));
    }
    a.tick(&mut t, 0);
    a.tick(&mut t, 50 * MS);
    for id in ids {
        let shown = t.get(id).unwrap().kind.reading().unwrap();
        assert!((shown - 0.5).abs() < 1e-3, "{id:?} shows {shown}");
    }
    assert!(!t.damage().is_empty());
}

#[test]
fn a_once_animation_stops_at_its_end_value() {
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(anim(id, Repeat::Once));
    a.tick(&mut t, 0);
    a.tick(&mut t, 100 * MS);
    assert_eq!(bar_value(&t, id), 1.0);
    assert!(a.is_settled());
    // And stays there.
    a.tick(&mut t, 200 * MS);
    assert_eq!(bar_value(&t, id), 1.0);
}

#[test]
fn a_loop_returns_to_the_start() {
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(anim(id, Repeat::Loop));
    a.tick(&mut t, 0);
    a.tick(&mut t, 75 * MS);
    assert!(bar_value(&t, id) > 0.5);
    a.tick(&mut t, 155 * MS); // 80ms on, wrapping past the end
    let wrapped = bar_value(&t, id);
    assert!(
        (wrapped - 0.55).abs() < 1e-3,
        "155 ms wraps to 55: {wrapped}"
    );
    assert!(!a.is_settled(), "a loop never settles");
}

#[test]
fn ping_pong_reverses_instead_of_jumping() {
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(anim(id, Repeat::PingPong));
    a.tick(&mut t, 0);
    a.tick(&mut t, 90 * MS);
    let near_end = bar_value(&t, id);
    a.tick(&mut t, 180 * MS);
    let after = bar_value(&t, id);
    assert!((near_end - 0.9).abs() < 1e-3, "going up: {near_end}");
    // 180 ms into a 100 ms leg is 80 ms back down. A loop that jumped to the
    // start would read 0.8 here.
    assert!((after - 0.2).abs() < 1e-3, "coming back down: {after}");
}

#[test]
fn a_stall_costs_one_frame_of_motion_not_the_whole_stall() {
    // The reason elapsed time is stored rather than a start instant. A
    // debugger breakpoint must not teleport every gauge.
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(Animation::new(
        id,
        Property::BarValue,
        0.0,
        1.0,
        10_000,
        Easing::Linear,
        Repeat::Loop,
    ));
    a.tick(&mut t, 0);
    a.tick(&mut t, 60 * 1_000_000); // sixty seconds later
    let v = bar_value(&t, id);
    let cap = MAX_STEP_US as f32 / 10_000_000.0;
    assert!((v - cap).abs() < 1e-4, "advanced {v}, not the {cap} cap");
}

#[test]
fn a_clock_that_goes_backwards_freezes_rather_than_leaping() {
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(anim(id, Repeat::Loop));
    a.tick(&mut t, 500 * MS);
    a.tick(&mut t, 550 * MS);
    let before = bar_value(&t, id);
    a.tick(&mut t, 10 * MS);
    assert_eq!(
        bar_value(&t, id),
        before,
        "a backwards clock must not move it"
    );
}

#[test]
fn a_position_animation_moves_the_node_and_dirties_both_places() {
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(Animation::new(
        id,
        Property::X,
        0.0,
        50.0,
        100,
        Easing::Linear,
        Repeat::Once,
    ));
    a.tick(&mut t, 0);
    a.tick(&mut t, 100 * MS);
    assert_eq!(t.get(id).unwrap().rect.left(), 50);
    let b = t.damage().bounds().unwrap();
    assert!(b.contains_rect(Rect::new(0, 0, 10, 10)), "old position");
    assert!(b.contains_rect(Rect::new(50, 0, 10, 10)), "new position");
}

#[test]
fn driving_a_bar_property_on_a_non_bar_leaves_it_alone() {
    // Silently doing nothing is right here: the mismatch shows up as a
    // widget that does not move, which is findable. Coercing the widget
    // into a bar would be a far stranger surprise.
    let mut t = Tree::new(Rect::new(0, 0, 100, 100));
    let id = t
        .push(
            ROOT,
            Node {
                rect: Rect::new(0, 0, 10, 10),
                kind: Kind::Panel {
                    background: Color::WHITE,
                },
                visible: true,
                antialias: None,
                lean: 0,
                name: None,
                children: alloc::vec::Vec::new(),
                parent: None,
            },
        )
        .unwrap();
    let mut a = Animator::new();
    a.push(anim(id, Repeat::Once));
    a.tick(&mut t, 0);
    a.tick(&mut t, 50 * MS);
    assert!(matches!(t.get(id).unwrap().kind, Kind::Panel { .. }));
}

#[test]
fn a_zero_duration_is_raised_rather_than_dividing_by_zero() {
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(Animation::new(
        id,
        Property::BarValue,
        0.0,
        1.0,
        0,
        Easing::Linear,
        Repeat::Once,
    ));
    a.tick(&mut t, 0);
    a.tick(&mut t, 10 * MS);
    assert_eq!(bar_value(&t, id), 1.0);
}

#[test]
fn an_animation_on_a_missing_node_is_ignored() {
    let (mut t, id) = tree_with_bar();
    let mut a = Animator::new();
    a.push(anim(NodeId(999), Repeat::Loop));
    a.tick(&mut t, 0);
    a.tick(&mut t, 50 * MS);
    assert_eq!(bar_value(&t, id), 0.0, "the bar that does exist was driven");
    assert!(t.damage().is_empty(), "nothing moved, so nothing is dirty");
}

#[test]
fn names_parse() {
    assert_eq!(Repeat::parse("loop"), Some(Repeat::Loop));
    assert_eq!(Repeat::parse("ping_pong"), Some(Repeat::PingPong));
    assert_eq!(Repeat::parse("nonsense"), None);
    assert_eq!(Property::parse("value"), Some(Property::BarValue));
    assert_eq!(Property::parse("width"), Some(Property::Width));
    assert_eq!(Property::parse("colour"), None);
}
