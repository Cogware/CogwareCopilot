// SPDX-License-Identifier: GPL-3.0-only
//! Endpoints no sane scene would name, cast to coordinates without wrapping.

use super::*;
use crate::widget::{Kind, Node, ROOT};
use crate::{Color, Rect};

fn tree_with_panel() -> (Tree, NodeId) {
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
    t.clear_damage();
    (t, id)
}

/// The scene format lets an author write any float as an endpoint, and it
/// reaches `as i32` and `as u32` here. Rust saturates rather than wrapping,
/// which is the behaviour this relies on: an absurd endpoint pins the
/// widget at an extreme instead of teleporting it somewhere arbitrary.
#[test]
fn an_absurd_endpoint_saturates_rather_than_wrapping() {
    for (prop, to) in [
        (Property::X, 1.0e20f32),
        (Property::X, -1.0e20),
        (Property::Width, 1.0e20),
    ] {
        let (mut t, id) = tree_with_panel();
        let mut a = Animator::new();
        a.push(Animation::new(
            id,
            prop,
            0.0,
            to,
            10,
            Easing::Linear,
            Repeat::Once,
        ));
        a.tick(&mut t, 0);
        a.tick(&mut t, 100_000);
        let r = t.get(id).unwrap().rect;
        // The direction is the whole point: a wrapping cast would land an
        // enormous positive endpoint on a negative coordinate.
        match prop {
            Property::X if to > 0.0 => assert!(r.left() > 0, "wrapped to {}", r.left()),
            Property::X => assert!(r.left() < 0, "wrapped to {}", r.left()),
            Property::Width => assert!(r.size.w > 0, "wrapped to {}", r.size.w),
            _ => {}
        }
    }
}

#[test]
fn a_nan_endpoint_does_not_move_the_widget_somewhere_arbitrary() {
    // NaN as i32 is 0 in Rust, which is a defined and sane landing spot.
    let (mut t, id) = tree_with_panel();
    let mut a = Animator::new();
    a.push(Animation::new(
        id,
        Property::X,
        0.0,
        f32::NAN,
        10,
        Easing::Linear,
        Repeat::Once,
    ));
    a.tick(&mut t, 0);
    a.tick(&mut t, 100_000);
    let r = t.get(id).unwrap().rect;
    assert_eq!(r.left(), 0);
}
