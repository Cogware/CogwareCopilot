// SPDX-License-Identifier: GPL-3.0-only
//! Lines, circles and discs against a small surface, including endpoints far
//! outside it.

use super::*;
use crate::{MemorySurface, PixelFormat, Size};

const FULL: Rect = Rect::new(0, 0, 64, 64);

fn surf() -> MemorySurface {
    MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888)
}

fn at(x: i32, y: i32) -> Point {
    Point { x, y }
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
fn a_horizontal_line_connects_its_endpoints() {
    let mut s = surf();
    line(&mut s, at(10, 20), at(30, 20), 1, Color::WHITE, FULL);
    for x in 10..=30 {
        assert!(lit(&s, x, 20), "gap at {x}");
    }
    assert!(!lit(&s, 9, 20) && !lit(&s, 31, 20), "overshot");
}

#[test]
fn a_vertical_line_connects_its_endpoints() {
    let mut s = surf();
    line(&mut s, at(20, 10), at(20, 30), 1, Color::WHITE, FULL);
    for y in 10..=30 {
        assert!(lit(&s, 20, y), "gap at {y}");
    }
}

#[test]
fn a_diagonal_has_no_gaps() {
    // The property that separates a line from a dotted line: every step
    // must touch the previous one.
    let mut s = surf();
    line(&mut s, at(5, 5), at(40, 25), 1, Color::WHITE, FULL);
    let mut prev: Option<(usize, usize)> = None;
    for x in 5..=40 {
        let y = (5..=25).find(|&y| lit(&s, x, y));
        let y = y.unwrap_or_else(|| panic!("column {x} is empty"));
        if let Some((px, py)) = prev {
            assert!(
                x.abs_diff(px) <= 1 && y.abs_diff(py) <= 1,
                "jump from {px},{py} to {x},{y}"
            );
        }
        prev = Some((x, y));
    }
}

#[test]
fn a_line_is_drawn_the_same_in_both_directions() {
    let mut a = surf();
    let mut b = surf();
    line(&mut a, at(3, 7), at(29, 41), 1, Color::WHITE, FULL);
    line(&mut b, at(29, 41), at(3, 7), 1, Color::WHITE, FULL);
    // Bresenham is not symmetric in general, but the pixel *count* must
    // match or one direction is dropping steps the other keeps.
    assert_eq!(count(&a), count(&b));
}

#[test]
fn a_single_point_line_draws_something() {
    let mut s = surf();
    line(&mut s, at(10, 10), at(10, 10), 1, Color::WHITE, FULL);
    assert!(lit(&s, 10, 10));
}

#[test]
fn a_thick_line_is_wider_than_a_thin_one() {
    let mut thin = surf();
    let mut thick = surf();
    line(&mut thin, at(10, 32), at(50, 32), 1, Color::WHITE, FULL);
    line(&mut thick, at(10, 32), at(50, 32), 5, Color::WHITE, FULL);
    assert!(count(&thick) > count(&thin) * 3);
}

#[test]
fn a_line_outside_the_clip_draws_nothing() {
    let mut s = surf();
    line(
        &mut s,
        at(0, 0),
        at(60, 60),
        1,
        Color::WHITE,
        Rect::new(0, 40, 10, 5),
    );
    // Rows 40 to 44 of this diagonal are columns 40 to 44, and the clip
    // stops at column 10.
    assert_eq!(count(&s), 0);
}

#[test]
fn a_line_crossing_the_clip_is_cut_to_it() {
    let mut s = surf();
    line(
        &mut s,
        at(0, 0),
        at(60, 60),
        1,
        Color::WHITE,
        Rect::new(40, 40, 10, 5),
    );
    for y in 0..64 {
        for x in 0..64 {
            let inside = (40..45).contains(&y) && x == y;
            assert_eq!(lit(&s, x, y), inside, "at {x},{y}");
        }
    }
}

#[test]
fn an_enormous_line_is_drawn_where_it_crosses_the_screen() {
    let (a, b) = (at(i32::MIN / 2, 0), at(i32::MAX / 2, 1));
    let mut s = surf();
    line(&mut s, a, b, 1, Color::WHITE, FULL);
    // The ideal line climbs one row over the whole span, so each column's
    // pixel is whichever of the two rows it is nearer to there.
    let run = f64::from(b.x) - f64::from(a.x);
    for x in 0..64 {
        let ideal = (f64::from(x) - f64::from(a.x)) / run;
        let row = usize::from(ideal >= 0.5);
        for y in 0..64 {
            assert_eq!(lit(&s, x as usize, y), y == row, "at {x},{y}");
        }
    }
}

/// The walk `line` is defined by, taken a step at a time from `a` with no
/// shortcut to the clip.
fn walked(a: Point, b: Point, width: u32, clip: Rect) -> MemorySurface {
    let mut s = surf();
    let dx = (i64::from(b.x) - i64::from(a.x)).abs();
    let dy = -(i64::from(b.y) - i64::from(a.y)).abs();
    let (sx, sy) = (
        if a.x < b.x { 1 } else { -1 },
        if a.y < b.y { 1 } else { -1 },
    );
    let (mut x, mut y, mut err) = (a.x, a.y, dx + dy);
    let half = (width / 2) as i32;
    loop {
        let r = Rect::new(x - half, y - half, width, width);
        if let Some(v) = r.intersection(clip) {
            fill_rect(&mut s, v, Color::WHITE);
        }
        if x == b.x && y == b.y {
            return s;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

#[test]
fn entering_at_the_clip_draws_what_walking_to_it_would() {
    let clips = [FULL, Rect::new(20, 12, 9, 30), Rect::new(3, 50, 40, 1)];
    let ends = [-700, -65, -1, 0, 31, 63, 64, 200, 900];
    for clip in clips {
        for width in [1, 2, 5] {
            for ax in ends {
                for ay in ends {
                    for bx in ends {
                        for by in [-700, -3, 17, 40, 64, 333] {
                            let (a, b) = (at(ax, ay), at(bx, by));
                            let mut s = surf();
                            line(&mut s, a, b, width, Color::WHITE, clip);
                            assert!(
                                s.pixels() == walked(a, b, width, clip).pixels(),
                                "{a:?} to {b:?}, width {width}, clip {clip:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_line_from_millions_of_pixels_away_still_crosses_the_clip() {
    // Shallow and steep, in all four directions, and far enough out that a
    // walk capped at a million steps would stop short of the screen.
    let far = [
        (at(-3_000_000, -2_000_011), at(3_000_064, 2_000_050)),
        (at(2_000_007, -5_000_000), at(-1_999_950, 5_000_063)),
        (at(4_000_000, 1_500_030), at(-4_000_001, -1_500_000)),
        (at(-1_000_003, 6_000_000), at(1_000_060, -5_999_990)),
    ];
    for (a, b) in far {
        for width in [1, 3] {
            let mut s = surf();
            line(&mut s, a, b, width, Color::WHITE, FULL);
            assert!(count(&s) > 0, "{a:?} to {b:?} left the screen empty");
            assert!(
                s.pixels() == walked(a, b, width, FULL).pixels(),
                "{a:?} to {b:?}, width {width}"
            );
        }
    }
}

#[test]
fn an_enormous_line_that_misses_the_screen_draws_nothing() {
    let mut s = surf();
    line(
        &mut s,
        at(i32::MIN, 100),
        at(i32::MAX, 101),
        1,
        Color::WHITE,
        FULL,
    );
    line(
        &mut s,
        at(i32::MIN, i32::MAX),
        at(i32::MAX, 70),
        3,
        Color::WHITE,
        FULL,
    );
    line(
        &mut s,
        at(i32::MAX, i32::MIN),
        at(i32::MIN, i32::MAX),
        1,
        Color::WHITE,
        Rect::new(0, 2, 64, 62),
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn a_circle_touches_its_four_cardinal_points() {
    let mut s = surf();
    circle(&mut s, at(32, 32), 10, 1, Color::WHITE, FULL);
    assert!(lit(&s, 42, 32), "east");
    assert!(lit(&s, 22, 32), "west");
    assert!(lit(&s, 32, 42), "south");
    assert!(lit(&s, 32, 22), "north");
}

#[test]
fn a_circle_is_hollow() {
    let mut s = surf();
    circle(&mut s, at(32, 32), 12, 1, Color::WHITE, FULL);
    assert!(!lit(&s, 32, 32), "the centre should be clear");
}

#[test]
fn a_circle_is_symmetric_about_both_axes() {
    let mut s = surf();
    circle(&mut s, at(32, 32), 14, 1, Color::WHITE, FULL);
    for d in 1..14usize {
        assert_eq!(lit(&s, 32 + d, 32), lit(&s, 32 - d, 32), "x at {d}");
        assert_eq!(lit(&s, 32, 32 + d), lit(&s, 32, 32 - d), "y at {d}");
    }
}

#[test]
fn a_zero_or_negative_radius_draws_nothing() {
    let mut s = surf();
    circle(&mut s, at(32, 32), 0, 1, Color::WHITE, FULL);
    circle(&mut s, at(32, 32), -5, 1, Color::WHITE, FULL);
    assert_eq!(count(&s), 0);
}

#[test]
fn a_disc_is_solid() {
    let mut s = surf();
    disc(&mut s, at(32, 32), 10, Color::WHITE, FULL);
    assert!(lit(&s, 32, 32), "the centre must be filled");
    assert!(lit(&s, 38, 32));
    assert!(!lit(&s, 45, 32), "outside the radius");
}

#[test]
fn a_disc_covers_roughly_pi_r_squared() {
    // A disc that is a square, or half a disc, both pass a "centre is
    // filled" check; the area is what pins the shape.
    let mut s = surf();
    let r = 15i32;
    disc(&mut s, at(32, 32), r, Color::WHITE, FULL);
    let want = (core::f64::consts::PI * (r * r) as f64) as usize;
    let got = count(&s);
    assert!(
        got > want * 9 / 10 && got < want * 11 / 10,
        "area {got}, expected about {want}"
    );
}

#[test]
fn a_disc_respects_the_clip() {
    let mut s = surf();
    disc(
        &mut s,
        at(32, 32),
        20,
        Color::WHITE,
        Rect::new(32, 32, 8, 8),
    );
    for y in 0..64 {
        for x in 0..64 {
            if lit(&s, x, y) {
                assert!(
                    (32..40).contains(&x) && (32..40).contains(&y),
                    "ink at {x},{y} escaped the clip"
                );
            }
        }
    }
}

#[test]
fn a_disc_at_the_edge_does_not_wrap() {
    // Clipping by wrapping rather than by intersection puts the left of
    // the disc on the right of the surface, which reads as corruption.
    let mut s = surf();
    disc(&mut s, at(0, 32), 10, Color::WHITE, FULL);
    for y in 0..64 {
        assert!(!lit(&s, 63, y), "wrapped onto the right edge at row {y}");
    }
}

#[test]
fn an_enormous_circle_terminates_and_does_not_panic() {
    let mut s = surf();
    circle(&mut s, at(0, 0), i32::MAX, 1, Color::WHITE, FULL);
    circle(&mut s, at(-3, 40), i32::MAX / 2, 3, Color::WHITE, FULL);
    // Both outlines pass a thousand million pixels from the screen.
    assert_eq!(count(&s), 0);
}

#[test]
fn an_enormous_disc_terminates_and_does_not_panic() {
    let mut s = surf();
    disc(&mut s, at(0, 0), i32::MAX, Color::WHITE, FULL);
    assert_eq!(count(&s), 64 * 64, "the screen is deep inside it");
    let mut s = surf();
    disc(&mut s, at(32, 32), i32::MAX / 2, Color::WHITE, FULL);
    assert_eq!(count(&s), 64 * 64);
}

#[test]
fn a_disc_larger_than_the_clip_fills_it_completely() {
    // The radius cap must not turn a covering disc into a partial one.
    let mut s = surf();
    disc(&mut s, at(32, 32), 30_000, Color::WHITE, FULL);
    assert_eq!(count(&s), 64 * 64);
}
