// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the counter of wheels.

use alloc::string::ToString;

use super::*;
use crate::font::default_font;
use crate::{MemorySurface, PixelFormat, Size};

const W: u32 = 64;
const H: u32 = 30;
const FULL: Rect = Rect::new(0, 0, W, H);
const UNPAINTED: (u8, u8, u8) = (1, 2, 3);
const INK: Color = Color::rgb(250, 250, 250);
const WHEEL: Color = Color::rgb(40, 40, 40);

fn px(s: &MemorySurface, x: i32, y: i32) -> (u8, u8, u8) {
    let o = y as usize * s.stride() + x as usize * 4;
    let p = &s.pixels()[o..o + 4];
    (p[2], p[1], p[0])
}

/// Two whole wheels and one after the point, 20 wide with 2 between.
fn look(text: &str, shade: f32) -> Drum {
    Drum {
        text: text.to_string(),
        digits: 2,
        decimals: 1,
        color: INK,
        drum: WHEEL,
        decimal_color: Color::rgb(0, 0, 200),
        decimal_drum: Color::rgb(200, 200, 0),
        gap: 2,
        scale: 2,
        font: 0,
        shade,
        bulb: Color::WHITE,
    }
}

fn drawn(look: &Drum, clip: Rect) -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888);
    s.clear(Color::rgb(1, 2, 3));
    drum(&mut s, FULL, clip, look, &default_font());
    s
}

/// How many pixels of wheel `i` in rows `rows` are the figure's colour.
fn ink(s: &MemorySurface, i: i32, rows: core::ops::Range<i32>, color: Color) -> usize {
    let want = (color.r, color.g, color.b);
    rows.flat_map(|y| (i * 22..i * 22 + 20).map(move |x| (x, y)))
        .filter(|&(x, y)| px(s, x, y) == want)
        .count()
}

#[test]
fn each_wheel_is_painted_and_the_gaps_are_left_alone() {
    let s = drawn(&look("12.3", 0.0), FULL);
    assert_eq!(px(&s, 0, 0), (40, 40, 40));
    assert_eq!(px(&s, 22, 29), (40, 40, 40));
    assert_eq!(px(&s, 44, 0), (200, 200, 0), "the wheel after the point");
    for x in [20, 21, 42, 43] {
        assert_eq!(px(&s, x, 15), UNPAINTED, "the gap at {x}");
    }
    assert!(ink(&s, 0, 0..30, INK) > 0 && ink(&s, 1, 0..30, INK) > 0);
    assert!(ink(&s, 2, 0..30, Color::rgb(0, 0, 200)) > 0);
}

#[test]
fn a_wheel_at_rest_shows_one_figure_in_its_middle() {
    let s = drawn(&look("11.0", 0.0), FULL);
    // The figure is 14 tall in a wheel of 30.
    assert_eq!(ink(&s, 0, 0..8, INK) + ink(&s, 0, 22..30, INK), 0);
    assert!(ink(&s, 0, 8..22, INK) > 0);
}

#[test]
fn a_turning_wheel_shows_the_next_figure_coming_up_from_below() {
    // Half way from one to two: the one is leaving by the top and the two
    // has reached the bottom half.
    let s = drawn(&look("0.15", 0.0), FULL);
    let (top, bottom) = (
        ink(&s, 2, 0..7, Color::rgb(0, 0, 200)),
        ink(&s, 2, 23..30, Color::rgb(0, 0, 200)),
    );
    assert!(top > 0 && bottom > 0, "{top} {bottom}");
    // The wheels above it have not moved.
    let still = drawn(&look("0.1", 0.0), FULL);
    assert_eq!(ink(&s, 1, 0..30, INK), ink(&still, 1, 0..30, INK));
}

#[test]
fn a_wheel_darkens_towards_its_top_and_bottom() {
    let s = drawn(&look("00.0", 1.0), FULL);
    let (mid, quarter, top, bottom) = (
        px(&s, 0, 15).0,
        px(&s, 0, 7).0,
        px(&s, 0, 0).0,
        px(&s, 0, 29).0,
    );
    assert!(mid >= 39, "{mid}");
    assert!(mid > quarter && quarter > top, "{mid} {quarter} {top}");
    assert!(top <= 4 && top == bottom, "{top} {bottom}");
    let flat = drawn(&look("00.0", 0.0), FULL);
    assert_eq!(px(&flat, 0, 0), (40, 40, 40));
}

#[test]
fn a_coloured_bulb_lights_white_paint_its_own_colour_and_leaves_black_black() {
    let mut night = look("12.3", 0.0);
    night.color = Color::WHITE;
    night.drum = Color::BLACK;
    night.decimal_color = Color::BLACK;
    night.decimal_drum = Color::WHITE;
    night.bulb = Color::rgb(40, 250, 90);
    let s = drawn(&night, FULL);
    assert_eq!(px(&s, 0, 0), (0, 0, 0), "a black wheel");
    assert_eq!(px(&s, 44, 0), (40, 250, 90), "a white one");
    assert!(
        ink(&s, 0, 0..30, Color::rgb(40, 250, 90)) > 0,
        "white figures"
    );
    assert!(ink(&s, 2, 0..30, Color::BLACK) > 0, "black ones");
}

#[test]
fn a_figure_too_big_for_its_wheel_stays_inside_it() {
    let mut big = look("88.8", 0.0);
    big.scale = 9;
    let s = drawn(&big, FULL);
    for x in [20, 21, 42, 43] {
        for y in 0..H as i32 {
            assert_eq!(px(&s, x, y), UNPAINTED, "at {x},{y}");
        }
    }
}

#[test]
fn a_partial_repaint_matches_the_same_pixels_of_a_whole_one() {
    let clip = Rect::new(9, 4, 37, 19);
    let turning = look("19.95", 0.8);
    let (whole, some) = (drawn(&turning, FULL), drawn(&turning, clip));
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            let want = if clip.contains(crate::Point { x, y }) {
                px(&whole, x, y)
            } else {
                UNPAINTED
            };
            assert_eq!(px(&some, x, y), want, "at {x},{y}");
        }
    }
}

#[test]
fn nonsense_draws_nothing_and_does_not_panic() {
    let none = Drum {
        digits: 0,
        decimals: 0,
        ..look("12", 0.5)
    };
    assert_eq!(px(&drawn(&none, FULL), 5, 5), UNPAINTED);
    let mut s = MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888);
    let wild = Drum {
        gap: u32::MAX,
        shade: f32::NAN,
        ..look("12", 0.5)
    };
    for at in [
        Rect::new(0, 0, 0, 0),
        Rect::new(-9000, -9000, 16_384, 16_384),
        Rect::new(3, 3, 2, 1),
    ] {
        drum(&mut s, at, FULL, &wild, &default_font());
        drum(&mut s, at, FULL, &look("99.99", 1.0), &default_font());
    }
}
