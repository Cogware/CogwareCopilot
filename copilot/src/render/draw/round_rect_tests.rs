// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the rounded panel.

use super::widget_tests::*;
use crate::widget::Kind;
use crate::{Color, Rect};

#[test]
fn a_roundrect_fills_its_middle_and_cuts_its_corners() {
    let mut s = surf(32, 32);
    draw(
        &mut s,
        &Kind::RoundRect {
            background: Color::WHITE,
            outline: crate::widget::outline::Outline::boxed(6),
        },
        Rect::new(0, 0, 20, 20),
    );
    assert!(lit(&s, 10, 10), "the middle should be filled");
    assert!(lit(&s, 10, 0), "the top edge should be filled");
    assert!(!lit(&s, 0, 0), "the corner should be cut");
    assert!(!lit(&s, 19, 19), "every corner should be cut");
}

#[test]
fn a_zero_radius_is_a_plain_rectangle() {
    let mut a = surf(32, 32);
    let mut b = surf(32, 32);
    draw(
        &mut a,
        &Kind::RoundRect {
            background: Color::WHITE,
            outline: crate::widget::outline::Outline::boxed(0),
        },
        Rect::new(0, 0, 10, 10),
    );
    draw(
        &mut b,
        &Kind::Panel {
            background: Color::WHITE,
        },
        Rect::new(0, 0, 10, 10),
    );
    assert_eq!(a.pixels(), b.pixels(), "radius 0 should match a panel");
}

#[test]
fn an_absurd_radius_is_clamped_rather_than_erasing_the_shape() {
    // A radius past half the shorter side would make the corner arcs
    // overlap and the middle vanish.
    let mut s = surf(32, 32);
    draw(
        &mut s,
        &Kind::RoundRect {
            background: Color::WHITE,
            outline: crate::widget::outline::Outline::boxed(9999),
        },
        Rect::new(0, 0, 20, 20),
    );
    assert!(lit(&s, 10, 10), "the middle vanished");
    // Clamped to half, so it is a disc: the corners are still cut.
    assert!(!lit(&s, 0, 0));
}

#[test]
fn a_roundrect_is_symmetric_in_both_axes() {
    let mut s = surf(32, 32);
    draw(
        &mut s,
        &Kind::RoundRect {
            background: Color::WHITE,
            outline: crate::widget::outline::Outline::boxed(5),
        },
        Rect::new(0, 0, 20, 20),
    );
    for y in 0..20 {
        for x in 0..20 {
            assert_eq!(lit(&s, x, y), lit(&s, 19 - x, y), "x mirror at {x},{y}");
            assert_eq!(lit(&s, x, y), lit(&s, x, 19 - y), "y mirror at {x},{y}");
        }
    }
}

#[test]
fn a_roundrect_covers_less_than_its_bounding_box() {
    let mut s = surf(32, 32);
    draw(
        &mut s,
        &Kind::RoundRect {
            background: Color::WHITE,
            outline: crate::widget::outline::Outline::boxed(6),
        },
        Rect::new(0, 0, 20, 20),
    );
    let n = count(&s, 32, 32);
    assert!(n < 400, "nothing was rounded: {n} of 400");
    assert!(n > 300, "too much was cut away: {n} of 400");
}

#[test]
fn a_roundrect_with_an_outline_fills_the_outline_and_rounds_it() {
    let wedge = alloc::vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)];
    let mut sharp = surf(48, 48);
    let mut round = surf(48, 48);
    for (s, radius) in [(&mut sharp, 0), (&mut round, 8)] {
        draw(
            s,
            &Kind::RoundRect {
                background: Color::WHITE,
                outline: crate::widget::outline::Outline {
                    points: wedge.clone(),

                    radius,

                    corners: alloc::vec::Vec::new(),
                    smooth: false,
                },
            },
            Rect::new(0, 0, 40, 40),
        );
    }
    assert!(lit(&sharp, 30, 10) && !lit(&sharp, 10, 30), "not the wedge");
    // The square corner at the top right is there sharp and gone rounded.
    assert!(lit(&sharp, 37, 1));
    assert!(!lit(&round, 37, 1));
    assert!(lit(&round, 30, 10));
}

#[test]
fn a_box_can_have_each_corner_cut_its_own_way() {
    use crate::widget::outline::{Corner, Outline};
    let mut s = surf(48, 48);
    draw(
        &mut s,
        &Kind::RoundRect {
            background: Color::WHITE,
            outline: Outline {
                points: alloc::vec::Vec::new(),
                radius: 0,
                corners: alloc::vec![Corner::Chamfer(10), Corner::Sharp, Corner::Fillet(10)],
                smooth: false,
            },
        },
        Rect::new(0, 0, 40, 40),
    );
    assert!(!lit(&s, 2, 2), "the top-left is chamfered");
    assert!(lit(&s, 8, 8), "but only ten pixels back");
    assert!(lit(&s, 39, 0), "the top-right is sharp");
    assert!(!lit(&s, 39, 39), "the bottom-right is filleted");
    assert!(lit(&s, 0, 39), "the bottom-left has no entry and no radius");
}
