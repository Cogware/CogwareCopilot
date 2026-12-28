// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the filled polygon.

use super::*;
use crate::{MemorySurface, PixelFormat, Size};

const FULL: Rect = Rect::new(0, 0, 64, 64);

fn surf() -> MemorySurface {
    MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888)
}

fn lit(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    s.pixels()[o..o + 4] != [0, 0, 0, 0]
}

fn count(s: &MemorySurface) -> usize {
    (0..64)
        .flat_map(|y| (0..64).map(move |x| (x, y)))
        .filter(|&(x, y)| lit(s, x, y))
        .count()
}

/// The whole box, as a square polygon.
const SQUARE: [(f32, f32); 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];

#[test]
fn a_square_polygon_fills_its_box() {
    let mut s = surf();
    polygon(&mut s, FULL, FULL, &SQUARE, Color::WHITE, false);
    // Allowing the boundary row and column: a scanline fill is inclusive
    // at one edge and exclusive at the other, and which is which is not
    // what this test is about.
    assert!(count(&s) > 60 * 60, "only filled {} pixels", count(&s));
    assert!(lit(&s, 32, 32), "the middle is empty");
}

#[test]
fn a_triangle_is_solid_below_its_apex_and_empty_beside_it() {
    // The turn-signal shape: apex at the top middle, base along the bottom.
    let tri = [(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let mut s = surf();
    polygon(&mut s, FULL, FULL, &tri, Color::WHITE, false);
    assert!(lit(&s, 32, 60), "the base should be filled");
    assert!(lit(&s, 32, 10), "under the apex should be filled");
    assert!(
        !lit(&s, 2, 2),
        "the top-left corner is outside the triangle"
    );
    assert!(!lit(&s, 61, 2), "the top-right corner is outside it");
    assert!(lit(&s, 2, 62), "the bottom-left corner is inside it");
}

#[test]
fn a_triangle_covers_about_half_the_box() {
    let tri = [(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let mut s = surf();
    polygon(&mut s, FULL, FULL, &tri, Color::WHITE, false);
    let n = count(&s);
    assert!((1400..2400).contains(&n), "a half of 4096 is not {n}");
}

#[test]
fn a_left_arrow_points_left() {
    // The Z31's turn signal: apex on the left, base on the right.
    let arrow = [(0.0, 0.5), (1.0, 0.0), (1.0, 1.0)];
    let mut s = surf();
    polygon(&mut s, FULL, FULL, &arrow, Color::WHITE, false);
    // The apex row, not the box's middle row: a fraction of 0.5 across 64
    // pixels lands on 31, and by row 32 the shape has already narrowed.
    assert!(
        (28..36).any(|y| lit(&s, 1, y)),
        "the point should reach the left edge"
    );
    assert!(!lit(&s, 2, 2), "and nothing above it");
    assert!(!lit(&s, 2, 61), "or below it");
    assert!(lit(&s, 61, 2), "the base spans the right edge");
    assert!(lit(&s, 61, 61));
}

#[test]
fn winding_order_does_not_change_the_shape() {
    let tri = [(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let reversed = [(0.0, 1.0), (1.0, 1.0), (0.5, 0.0)];
    let mut a = surf();
    let mut b = surf();
    polygon(&mut a, FULL, FULL, &tri, Color::WHITE, false);
    polygon(&mut b, FULL, FULL, &reversed, Color::WHITE, false);
    assert_eq!(a.pixels(), b.pixels());
}

#[test]
fn a_concave_shape_keeps_its_notch() {
    // An arrowhead with a notched tail: the notch must stay empty, which
    // is the whole reason for the even-odd rule.
    let chevron = [(0.5, 0.0), (1.0, 1.0), (0.5, 0.7), (0.0, 1.0)];
    let mut s = surf();
    polygon(&mut s, FULL, FULL, &chevron, Color::WHITE, false);
    assert!(lit(&s, 32, 20), "the body should be filled");
    assert!(!lit(&s, 32, 62), "the notch should be empty");
    // The tails are thin this far down; ask whether they exist at all
    // rather than guessing how wide they are.
    assert!(
        (0..12).any(|x| lit(&s, x, 60)),
        "the left tail should be filled"
    );
    assert!(
        (52..64).any(|x| lit(&s, x, 60)),
        "the right tail should be filled"
    );
}

#[test]
fn fewer_than_three_points_draws_nothing() {
    let mut s = surf();
    polygon(&mut s, FULL, FULL, &[], Color::WHITE, false);
    polygon(&mut s, FULL, FULL, &[(0.0, 0.0)], Color::WHITE, false);
    polygon(
        &mut s,
        FULL,
        FULL,
        &[(0.0, 0.0), (1.0, 1.0)],
        Color::WHITE,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn a_transparent_colour_draws_nothing() {
    let mut s = surf();
    polygon(&mut s, FULL, FULL, &SQUARE, Color::TRANSPARENT, false);
    assert_eq!(count(&s), 0);
}

#[test]
fn a_polygon_stays_inside_its_box() {
    let mut s = surf();
    let at = Rect::new(10, 10, 20, 20);
    polygon(&mut s, at, FULL, &SQUARE, Color::WHITE, false);
    assert!(lit(&s, 20, 20), "the middle of the box is empty");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit(&s, x, y) || (10..30).contains(&x) && (10..30).contains(&y),
                "drew at ({x}, {y}), outside the box"
            );
        }
    }
}

#[test]
fn a_polygon_respects_the_clip() {
    let mut s = surf();
    polygon(
        &mut s,
        FULL,
        Rect::new(0, 0, 16, 16),
        &SQUARE,
        Color::WHITE,
        false,
    );
    assert!(lit(&s, 8, 8), "the part inside the clip went missing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(!lit(&s, x, y) || (x < 16 && y < 16), "drew at ({x}, {y})");
        }
    }
}

#[test]
fn a_partial_repaint_matches_a_full_one() {
    let tri = [(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let mut full = surf();
    polygon(&mut full, FULL, FULL, &tri, Color::WHITE, false);
    let mut partial = surf();
    for band in [
        Rect::new(0, 0, 64, 21),
        Rect::new(0, 21, 64, 22),
        Rect::new(0, 43, 64, 21),
    ] {
        polygon(&mut partial, FULL, band, &tri, Color::WHITE, false);
    }
    assert_eq!(partial.pixels(), full.pixels());
}

#[test]
fn an_empty_box_draws_nothing() {
    let mut s = surf();
    polygon(
        &mut s,
        Rect::new(5, 5, 0, 0),
        FULL,
        &SQUARE,
        Color::WHITE,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn a_degenerate_polygon_draws_nothing_and_does_not_panic() {
    let mut s = surf();
    // All three points on one horizontal line: no area to fill.
    polygon(
        &mut s,
        FULL,
        FULL,
        &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5)],
        Color::WHITE,
        false,
    );
    // All three the same point.
    polygon(
        &mut s,
        FULL,
        FULL,
        &[(0.3, 0.3), (0.3, 0.3), (0.3, 0.3)],
        Color::WHITE,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn out_of_range_and_nan_vertices_are_clamped_into_the_box() {
    let mut s = surf();
    let at = Rect::new(8, 8, 16, 16);
    polygon(
        &mut s,
        at,
        FULL,
        &[(-9.0, 40.0), (f32::NAN, 2.0), (5.0, -3.0), (0.5, f32::NAN)],
        Color::WHITE,
        false,
    );
    assert!(count(&s) > 0, "the clamped shape drew nothing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit(&s, x, y) || (8..24).contains(&x) && (8..24).contains(&y),
                "drew at ({x}, {y}), outside the box"
            );
        }
    }
}

#[test]
fn a_polygon_with_more_vertices_than_the_crossing_bound_terminates() {
    let mut s = surf();
    // A star-ish shape with far more crossings than the fixed array holds.
    let many: alloc::vec::Vec<(f32, f32)> = (0..400)
        .map(|i| {
            let t = i as f32 / 400.0;
            if i % 2 == 0 { (t, 0.1) } else { (t, 0.9) }
        })
        .collect();
    polygon(&mut s, FULL, FULL, &many, Color::WHITE, false);
    assert!(count(&s) > 0, "drew nothing at all");
}

#[test]
fn a_wide_span_is_full_inside_and_measured_at_its_ends() {
    // From a quarter of the way into pixel 2 to half way into pixel 9, over
    // rows 1 and 2, and a sliver inside pixel 20 that has no inside at all.
    for (left, right, ends) in [
        (2.25, 9.5, (2, 191, 9, 128)),
        (20.25, 20.75, (20, 128, 20, 128)),
    ] {
        let mut s = surf();
        let corners = [(left, 1.0), (right, 1.0), (right, 3.0), (left, 3.0)];
        crate::render::outline::fill_outline(&mut s, FULL, |i| corners[i], 4, Color::WHITE, true);
        let red = |x: usize, y: usize| s.pixels()[y * s.stride() + x * 4 + 2];
        for y in [1, 2] {
            assert_eq!(
                (red(ends.0, y), red(ends.2, y)),
                (ends.1, ends.3),
                "row {y}"
            );
            for x in ends.0 + 1..ends.2 {
                assert_eq!(red(x, y), 255, "pixel {x},{y} is wholly inside");
            }
            assert_eq!((red(ends.0 - 1, y), red(ends.2 + 1, y)), (0, 0));
        }
        assert_eq!((red(5, 0), red(5, 3)), (0, 0));
    }
}
