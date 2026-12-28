// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the pointer and the shapes it can take.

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

/// A plain stroke to the rim with a hub its own colour, which is what a
/// needle is until a scene says otherwise.
#[allow(clippy::too_many_arguments)] // A sweep, a reading and three numbers.
fn needle(
    s: &mut MemorySurface,
    at: Rect,
    clip: Rect,
    start: i32,
    end: i32,
    value: f32,
    width: u32,
    color: Color,
    hub: u32,
    antialias: bool,
) {
    let look = Needle {
        width,
        color,
        hub,
        hub_color: color,
        ..PLAIN
    };
    super::needle(s, at, clip, start, end, value, &look, antialias);
}

/// The look every field of which is its default.
pub(super) const PLAIN: Needle<'static> = Needle {
    shape: NeedleShape::Bar,
    width: 1,
    color: Color::WHITE,
    tip: 0,
    tail: 0,
    inset: 0,
    length: 0,
    points: &[],
    image: None,
    pivot: None,
    hub: 0,
    hub_color: Color::WHITE,
    cap: 0,
    cap_color: Color::BLACK,
};

#[test]
fn a_needle_at_the_top_points_up() {
    let mut s = surf();
    needle(&mut s, FULL, FULL, 0, 360, 0.0, 1, Color::WHITE, 0, false);
    // Twelve o'clock: the tip is above the pivot, on the pivot's column.
    assert!(lit(&s, 32, 4), "expected the tip near the top edge");
    assert!(!lit(&s, 32, 60), "nothing should be drawn below the pivot");
}

#[test]
fn a_needle_at_a_quarter_sweep_points_right() {
    let mut s = surf();
    needle(&mut s, FULL, FULL, 0, 360, 0.25, 1, Color::WHITE, 0, false);
    assert!(lit(&s, 60, 32), "expected the tip near the right edge");
    assert!(!lit(&s, 4, 32), "nothing should be drawn left of the pivot");
}

#[test]
fn a_needle_at_a_half_sweep_points_down() {
    let mut s = surf();
    needle(&mut s, FULL, FULL, 0, 360, 0.5, 1, Color::WHITE, 0, false);
    assert!(lit(&s, 32, 60), "expected the tip near the bottom edge");
    assert!(!lit(&s, 32, 4), "nothing should be drawn above the pivot");
}

#[test]
fn a_needle_sweeps_the_other_way_when_end_is_less_than_start() {
    let mut s = surf();
    needle(&mut s, FULL, FULL, 0, -360, 0.25, 1, Color::WHITE, 0, false);
    assert!(lit(&s, 4, 32), "an anticlockwise quarter sweep points left");
}

#[test]
fn a_needle_reaches_the_rim() {
    let mut s = surf();
    needle(&mut s, FULL, FULL, 0, 360, 0.25, 1, Color::WHITE, 0, false);
    // Radius is 32, pivot at x=32, so the tip lands at or just inside x=63.
    assert!(
        (60..64).any(|x| lit(&s, x, 32)),
        "the needle should run all the way out to the rim"
    );
}

#[test]
fn a_needle_starts_at_the_pivot() {
    let mut s = surf();
    needle(&mut s, FULL, FULL, 0, 360, 0.25, 1, Color::WHITE, 0, false);
    assert!(lit(&s, 33, 32), "the needle should start at the pivot");
}

#[test]
fn a_hub_fills_the_middle() {
    let mut bare = surf();
    let mut hubbed = surf();
    needle(
        &mut bare,
        FULL,
        FULL,
        0,
        360,
        0.25,
        1,
        Color::WHITE,
        0,
        false,
    );
    needle(
        &mut hubbed,
        FULL,
        FULL,
        0,
        360,
        0.25,
        1,
        Color::WHITE,
        6,
        false,
    );
    assert!(count(&hubbed) > count(&bare), "the hub adds pixels");
    assert!(
        lit(&hubbed, 32, 27),
        "the hub covers pixels above the pivot"
    );
    assert!(lit(&hubbed, 27, 32), "and to the left of it");
}

#[test]
fn a_needle_respects_the_clip() {
    let mut s = surf();
    // A clip the needle runs straight through on its way to three o'clock.
    needle(
        &mut s,
        FULL,
        Rect::new(40, 28, 8, 8),
        0,
        360,
        0.25,
        1,
        Color::WHITE,
        8,
        false,
    );
    assert!(lit(&s, 44, 32), "the needle inside the clip went missing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit(&s, x, y) || ((40..48).contains(&x) && (28..36).contains(&y)),
                "drew at ({x}, {y}), outside the clip"
            );
        }
    }
}

#[test]
fn a_needle_in_an_empty_box_draws_nothing() {
    let mut s = surf();
    needle(
        &mut s,
        Rect::new(10, 10, 0, 0),
        FULL,
        0,
        360,
        0.5,
        1,
        Color::WHITE,
        4,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn a_needle_with_absurd_angles_does_not_panic() {
    let mut s = surf();
    needle(
        &mut s,
        FULL,
        FULL,
        i32::MIN,
        i32::MAX,
        0.5,
        3,
        Color::WHITE,
        4,
        false,
    );
    assert!(
        lit(&s, 32, 32),
        "wherever it points, its hub is at the pivot"
    );
    let mut s = surf();
    needle(
        &mut s,
        FULL,
        FULL,
        i32::MAX,
        i32::MIN,
        1.0,
        1,
        Color::WHITE,
        0,
        false,
    );
    assert!(count(&s) > 0, "a needle is drawn whichever way it points");
}

#[test]
fn a_thick_needle_covers_more_than_a_thin_one() {
    let mut thin = surf();
    let mut thick = surf();
    needle(
        &mut thin,
        FULL,
        FULL,
        0,
        360,
        0.25,
        1,
        Color::WHITE,
        0,
        false,
    );
    needle(
        &mut thick,
        FULL,
        FULL,
        0,
        360,
        0.25,
        5,
        Color::WHITE,
        0,
        false,
    );
    assert!(count(&thick) > count(&thin));
}
