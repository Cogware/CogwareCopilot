// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the tell-tale symbols.

use super::*;
use crate::{MemorySurface, PixelFormat, Size};

const INK: Color = Color::rgb(250, 200, 0);
const BOX: Rect = Rect::new(20, 10, 100, 100);

fn drawn(which: Symbol, at: Rect, clip: Rect, antialias: bool) -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: 160, h: 120 }, PixelFormat::Bgrx8888);
    symbol(&mut s, at, clip, which, INK, antialias);
    s
}

fn inked(s: &MemorySurface, x: i32, y: i32) -> bool {
    let o = y as usize * s.stride() + x as usize * 4;
    s.pixels()[o..o + 3] != [0, 0, 0]
}

/// The smallest rectangle holding every pixel that was drawn, and how many.
fn extent(s: &MemorySurface) -> (Rect, u32) {
    let (mut x0, mut y0, mut x1, mut y1, mut n) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN, 0);
    for y in 0..120 {
        for x in 0..160 {
            if inked(s, x, y) {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                n += 1;
            }
        }
    }
    if n == 0 {
        return (Rect::ZERO, 0);
    }
    (
        Rect::new(x0, y0, (x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32),
        n,
    )
}

#[test]
fn every_symbol_draws_inside_its_lamp_and_fills_a_fair_part_of_it() {
    for &which in Symbol::ALL {
        for antialias in [false, true] {
            let (reach, n) = extent(&drawn(which, BOX, BOX.inset(-20), antialias));
            assert!(BOX.contains_rect(reach), "{which:?} reaches {reach:?}");
            assert!(n > 900, "{which:?} is only {n} pixels");
            assert!(
                reach.size.w > 70 && reach.size.h > 35,
                "{which:?} is small: {reach:?}"
            );
        }
    }
}

#[test]
fn the_two_turn_arrows_point_away_from_each_other() {
    let left = drawn(Symbol::TurnLeft, BOX, BOX, false);
    let right = drawn(Symbol::TurnRight, BOX, BOX, false);
    // The point of each arrow is on its own side and nowhere near the other.
    assert!(inked(&left, 28, 60) && !inked(&left, 28, 30));
    assert!(inked(&right, 112, 60) && !inked(&right, 112, 30));
    for y in 10..110 {
        for x in 20..120 {
            assert_eq!(inked(&left, x, y), inked(&right, 139 - x, y), "{x},{y}");
        }
    }
}

#[test]
fn a_symbol_is_square_and_centred_in_a_lamp_that_is_not() {
    let wide = Rect::new(0, 10, 160, 60);
    let (reach, _) = extent(&drawn(Symbol::Battery, wide, wide, false));
    assert!(reach.size.w <= 60 && reach.size.h <= 60, "{reach:?}");
    let (left, right) = (reach.left(), 160 - reach.right());
    assert!((left - right).abs() <= 2, "{reach:?}");
}

#[test]
fn nothing_is_drawn_outside_the_clip_or_in_a_colour_that_is_not_one() {
    let clip = Rect::new(60, 40, 30, 30);
    let (reach, n) = extent(&drawn(Symbol::Engine, BOX, clip, true));
    assert!(n > 0 && clip.contains_rect(reach), "{reach:?}");

    let mut s = MemorySurface::new(Size { w: 160, h: 120 }, PixelFormat::Bgrx8888);
    symbol(&mut s, BOX, BOX, Symbol::Oil, Color::TRANSPARENT, true);
    symbol(&mut s, Rect::new(5, 5, 0, 40), BOX, Symbol::Oil, INK, true);
    assert_eq!(extent(&s).1, 0);
}

#[test]
fn every_symbol_has_a_name_that_reads_back() {
    for &which in Symbol::ALL {
        assert_eq!(Symbol::parse(which.name()), Some(which));
    }
    assert_eq!(Symbol::parse("none"), None);
}
