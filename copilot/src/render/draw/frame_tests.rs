// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the outline: its thickness and its rounded corners.

use super::widget_tests::*;
use crate::widget::Kind;
use crate::{Color, Rect};

fn frame(width: u32, radius: u32) -> Kind {
    Kind::Frame {
        color: Color::WHITE,
        width,
        radius,
    }
}

#[test]
fn a_thick_frame_is_that_deep_on_every_side_and_hollow() {
    let mut s = surf(40, 30);
    draw(&mut s, &frame(3, 0), Rect::new(0, 0, 40, 30));
    for (x, y) in [
        (20, 0),
        (20, 2),
        (20, 27),
        (20, 29),
        (0, 15),
        (2, 15),
        (37, 15),
        (39, 15),
    ] {
        assert!(lit(&s, x, y), "{x},{y} is on the outline");
    }
    for (x, y) in [(20, 3), (20, 26), (3, 15), (36, 15), (20, 15)] {
        assert!(!lit(&s, x, y), "{x},{y} is inside it");
    }
    // Corners are square and filled.
    assert!(lit(&s, 0, 0) && lit(&s, 39, 29) && lit(&s, 2, 2));
}

#[test]
fn a_frame_of_one_is_the_hairline_it_always_was() {
    let (mut thin, mut edges) = (surf(40, 30), surf(40, 30));
    draw(&mut thin, &frame(1, 0), Rect::new(5, 5, 20, 10));
    crate::render::stroke_rect(&mut edges, Rect::new(5, 5, 20, 10), Color::WHITE);
    assert_eq!(thin.pixels(), edges.pixels());
}

#[test]
fn rounded_corners_are_cut_and_the_runs_between_them_are_whole() {
    let mut s = surf(60, 40);
    draw(&mut s, &frame(4, 10), Rect::new(0, 0, 60, 40));
    for (x, y) in [(0, 0), (59, 0), (0, 39), (59, 39), (1, 1)] {
        assert!(!lit(&s, x, y), "corner {x},{y} is cut");
    }
    for (x, y) in [(30, 0), (30, 3), (30, 39), (0, 20), (59, 20), (3, 20)] {
        assert!(lit(&s, x, y), "{x},{y} is on a straight run");
    }
    // On the arc, about a stroke in from the corner along the diagonal.
    assert!(lit(&s, 4, 4) && lit(&s, 55, 35));
    assert!(
        !lit(&s, 10, 10) && !lit(&s, 30, 20),
        "hollow inside the corner"
    );
}

#[test]
fn a_rounded_frame_is_the_same_in_all_four_corners() {
    let mut s = surf(60, 40);
    draw(&mut s, &frame(4, 10), Rect::new(0, 0, 60, 40));
    for y in 0..40 {
        for x in 0..60 {
            let mirrored = [(59 - x, y), (x, 39 - y), (59 - x, 39 - y)];
            for (mx, my) in mirrored {
                assert_eq!(lit(&s, x, y), lit(&s, mx, my), "{x},{y} against {mx},{my}");
            }
        }
    }
}

#[test]
fn absurd_sizes_are_clamped_rather_than_drawn_inside_out() {
    let mut s = surf(40, 30);
    draw(&mut s, &frame(u32::MAX, u32::MAX), Rect::new(0, 0, 40, 30));
    assert!(lit(&s, 20, 15), "a stroke wider than the box fills it");
    let mut s = surf(40, 30);
    draw(&mut s, &frame(2, 4), Rect::new(0, 0, 0, 0));
    assert!(s.pixels().iter().all(|b| *b == 0));
}

/// Whether any pixel of the `w` by `h` block at `x`, `y` is lit.
fn any_lit(s: &crate::MemorySurface, x: usize, y: usize, w: usize, h: usize) -> bool {
    (y..y + h).any(|py| (x..x + w).any(|px| lit(s, px, py)))
}

#[test]
fn a_radius_of_half_the_box_draws_the_whole_circle() {
    let mut s = surf(40, 40);
    draw(&mut s, &frame(3, 20), Rect::new(0, 0, 40, 40));
    for (x, y) in [(0, 0), (20, 0), (0, 20), (20, 20)] {
        assert!(
            any_lit(&s, x, y, 20, 20),
            "no arc in the quarter at {x},{y}"
        );
    }
    for (x, y) in [(20, 1), (20, 38), (1, 20), (38, 20), (7, 7), (32, 32)] {
        assert!(lit(&s, x, y), "{x},{y} is on the ring");
    }
    assert!(!lit(&s, 20, 20) && !lit(&s, 0, 0), "hollow, and cut square");
    for y in 0..40 {
        for x in 0..40 {
            assert_eq!(lit(&s, x, y), lit(&s, 39 - x, 39 - y), "{x},{y}");
        }
    }
}

#[test]
fn a_radius_of_half_the_height_closes_both_ends_of_a_stadium() {
    let mut s = surf(60, 30);
    draw(&mut s, &frame(3, 15), Rect::new(0, 0, 60, 30));
    for (x, y) in [(0, 0), (45, 0), (0, 15), (45, 15)] {
        assert!(any_lit(&s, x, y, 15, 15), "no arc in the corner at {x},{y}");
    }
    assert!(lit(&s, 1, 15) && lit(&s, 58, 15), "the ends are closed");
    assert!(lit(&s, 30, 0) && lit(&s, 30, 29) && !lit(&s, 30, 15));
}
