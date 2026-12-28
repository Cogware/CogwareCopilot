// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the needle and the dial scale.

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

#[test]
fn a_scale_draws_its_ticks_at_the_rim() {
    let mut s = surf();
    // Five, not four: the ends are inclusive, so the last tick lands back
    // on the first and a full turn needs five to reach the quarters.
    scale(
        &mut s,
        FULL,
        FULL,
        0,
        360,
        5,
        0,
        6,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    assert!((0..6).any(|y| lit(&s, 32, y)), "a tick at twelve o'clock");
    assert!((58..64).any(|x| lit(&s, x, 32)), "a tick at three o'clock");
}

#[test]
fn a_scale_leaves_the_middle_alone() {
    let mut s = surf();
    scale(
        &mut s,
        FULL,
        FULL,
        0,
        360,
        12,
        0,
        6,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    assert!(!lit(&s, 32, 32), "ticks are rim furniture, not a pivot");
}

#[test]
fn more_ticks_means_more_pixels() {
    let mut few = surf();
    let mut many = surf();
    scale(
        &mut few,
        FULL,
        FULL,
        0,
        360,
        4,
        0,
        6,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    scale(
        &mut many,
        FULL,
        FULL,
        0,
        360,
        16,
        0,
        6,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    assert!(count(&many) > count(&few));
}

#[test]
fn major_ticks_are_longer_than_minor_ones() {
    let mut plain = surf();
    let mut marked = surf();
    scale(
        &mut plain,
        FULL,
        FULL,
        0,
        360,
        12,
        0,
        6,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    scale(
        &mut marked,
        FULL,
        FULL,
        0,
        360,
        12,
        3,
        6,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    assert!(
        count(&marked) > count(&plain),
        "every third tick should grow"
    );
}

#[test]
fn a_scale_with_no_ticks_draws_nothing() {
    let mut s = surf();
    scale(
        &mut s,
        FULL,
        FULL,
        0,
        360,
        0,
        2,
        6,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn a_scale_of_one_tick_draws_it_at_the_start() {
    let mut s = surf();
    scale(
        &mut s,
        FULL,
        FULL,
        0,
        360,
        1,
        0,
        8,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    assert!(
        (0..8).any(|y| lit(&s, 32, y)),
        "the sole tick sits at the start angle"
    );
    assert!(count(&s) > 0);
}

#[test]
fn a_scale_respects_the_clip() {
    let mut s = surf();
    scale(
        &mut s,
        FULL,
        Rect::new(28, 0, 8, 5),
        0,
        360,
        24,
        2,
        8,
        2,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    // The first tick is at twelve o'clock and eight long; the clip keeps
    // five rows of it.
    assert!(lit(&s, 32, 2), "the tick inside the clip went missing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit(&s, x, y) || ((28..36).contains(&x) && y < 5),
                "drew at ({x}, {y}), outside the clip"
            );
        }
    }
}

#[test]
fn a_scale_in_an_empty_box_draws_nothing() {
    let mut s = surf();
    scale(
        &mut s,
        Rect::new(5, 5, 0, 0),
        FULL,
        0,
        360,
        8,
        2,
        4,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn a_tick_longer_than_the_radius_stops_at_the_pivot() {
    // It must not run out the far side and turn the dial into a starburst.
    let mut s = surf();
    scale(
        &mut s,
        FULL,
        FULL,
        0,
        360,
        4,
        0,
        200,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    assert!(lit(&s, 32, 32), "a full-length tick reaches the pivot");
    // The tick at twelve o'clock must not continue below the pivot.
    assert!(!lit(&s, 32, 50), "and must not cross to the far side");
}

#[test]
fn a_scale_with_absurd_angles_does_not_panic() {
    for (start, end, ticks) in [(i32::MIN, i32::MAX, 32), (i32::MAX, i32::MIN, 1)] {
        let mut s = surf();
        let (ink, at) = (Color::WHITE, FULL);
        scale(&mut s, at, at, start, end, ticks, 4, 6, 2, ink, ink, false);
        assert!(count(&s) > 0, "{ticks} ticks from {start} drew nothing");
        assert!(!lit(&s, 32, 32), "and they are still at the rim");
    }
}

#[test]
fn a_scale_with_an_absurd_tick_count_terminates() {
    let mut s = surf();
    scale(
        &mut s,
        FULL,
        FULL,
        0,
        360,
        4096,
        64,
        4,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
    );
    assert!(count(&s) > 0);
}
