// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the seven-segment readout.

use super::*;
use crate::{MemorySurface, PixelFormat, Size};

pub(super) const FULL: Rect = Rect::new(0, 0, 64, 64);

pub(super) fn surf() -> MemorySurface {
    MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888)
}

pub(super) fn lit_at(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    s.pixels()[o..o + 4] != [0, 0, 0, 0]
}

pub(super) fn count(s: &MemorySurface) -> usize {
    (0..64)
        .flat_map(|y| (0..64).map(move |x| (x, y)))
        .filter(|&(x, y)| lit_at(s, x, y))
        .count()
}

/// Draw one character across the whole surface and count its pixels.
pub(super) fn ink(ch: char) -> usize {
    let mut s = surf();
    let mut buf = [0u8; 4];
    seven_seg(
        &mut s,
        FULL,
        FULL,
        ch.encode_utf8(&mut buf),
        Color::WHITE,
        Color::TRANSPARENT,
        4,
        0,
        false,
    );
    count(&s)
}

#[test]
fn the_digits_light_the_segments_a_calculator_lights() {
    for (ch, want) in [
        ('0', 0x3F),
        ('1', 0x06),
        ('2', 0x5B),
        ('3', 0x4F),
        ('4', 0x66),
        ('5', 0x6D),
        ('6', 0x7D),
        ('7', 0x07),
        ('8', 0x7F),
        ('9', 0x6F),
    ] {
        assert_eq!(segments(ch), want, "{ch} lit the wrong segments");
    }
}

#[test]
fn eight_lights_everything_and_a_space_lights_nothing() {
    assert_eq!(segments('8'), 0x7F);
    assert_eq!(segments(' '), 0x00);
    assert_eq!(segments('-'), 0x40, "a minus is the middle bar alone");
}

#[test]
fn an_unknown_character_is_blank_rather_than_a_guess() {
    for ch in ['z', '@', 'Q', '\n', '\u{1F600}'] {
        assert_eq!(segments(ch), 0x00, "{ch:?} invented a shape");
    }
}

#[test]
fn every_digit_is_a_distinct_shape() {
    // Two digits sharing a mask would be indistinguishable on a dashboard.
    let mut seen = alloc::vec::Vec::new();
    for ch in "0123456789".chars() {
        let m = segments(ch);
        assert!(!seen.contains(&m), "{ch} duplicates another digit");
        seen.push(m);
    }
}

#[test]
fn eight_covers_more_than_any_other_digit() {
    let eight = ink('8');
    for ch in "0123456794-".chars() {
        assert!(eight > ink(ch), "{ch} drew at least as much as 8");
    }
}

#[test]
fn a_one_is_the_thinnest_digit() {
    let one = ink('1');
    assert!(one > 0, "a one drew nothing");
    for ch in "023456890".chars() {
        assert!(one < ink(ch), "{ch} drew no more than a 1");
    }
}

#[test]
fn a_space_draws_nothing_when_the_ghost_is_invisible() {
    assert_eq!(ink(' '), 0);
}

#[test]
fn a_lit_segment_and_an_unlit_one_look_different() {
    // The trap: colours are written, not blended -- this crate's surfaces
    // have no alpha to blend against. A ghost given as a low-alpha version
    // of the lit colour lands as the lit colour, and every digit comes out
    // an eight.
    let mut s = surf();
    seven_seg(
        &mut s,
        FULL,
        FULL,
        "1",
        Color::WHITE,
        Color::rgb(40, 40, 40),
        4,
        0,
        false,
    );
    let mut seen = alloc::vec::Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let o = y * s.stride() + x * 4;
            let p: [u8; 4] = s.pixels()[o..o + 4].try_into().unwrap();
            if p != [0, 0, 0, 0] && !seen.contains(&p) {
                seen.push(p);
            }
        }
    }
    assert_eq!(seen.len(), 2, "expected a lit and an unlit shade: {seen:?}");
}

#[test]
fn a_ghost_draws_the_unlit_segments() {
    // An unlit readout should still read as a readout, the way a real
    // panel's dark segments catch the light.
    let mut bare = surf();
    let mut ghosted = surf();
    seven_seg(
        &mut bare,
        FULL,
        FULL,
        "1",
        Color::WHITE,
        Color::TRANSPARENT,
        4,
        0,
        false,
    );
    seven_seg(
        &mut ghosted,
        FULL,
        FULL,
        "1",
        Color::WHITE,
        Color::WHITE,
        4,
        0,
        false,
    );
    assert!(count(&ghosted) > count(&bare));
    // With every segment drawn, a 1 and an 8 cover the same ground.
    let mut eight = surf();
    seven_seg(
        &mut eight,
        FULL,
        FULL,
        "8",
        Color::WHITE,
        Color::WHITE,
        4,
        0,
        false,
    );
    assert_eq!(count(&ghosted), count(&eight));
}

#[test]
fn digits_are_laid_out_left_to_right() {
    let mut s = surf();
    // A one lights only the right-hand verticals, so with two characters
    // the ink must fall in the right half of each cell.
    seven_seg(
        &mut s,
        FULL,
        FULL,
        " 1",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        0,
        false,
    );
    let left_half = (0..32).any(|x| (0..64).any(|y| lit_at(&s, x, y)));
    let right_half = (32..64).any(|x| (0..64).any(|y| lit_at(&s, x, y)));
    assert!(!left_half, "a leading space drew something");
    assert!(right_half, "the second cell drew nothing");
}

#[test]
fn more_digits_means_narrower_cells() {
    let mut one = surf();
    let mut four = surf();
    seven_seg(
        &mut one,
        FULL,
        FULL,
        "8",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        0,
        false,
    );
    seven_seg(
        &mut four,
        FULL,
        FULL,
        "8888",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        0,
        false,
    );
    // Four digits in the same box: each is a quarter as wide, so the top
    // bar of each is much shorter than the single digit's.
    assert!(count(&four) < count(&one) * 4);
    assert!(count(&four) > 0);
}

#[test]
fn a_thicker_segment_covers_more() {
    let mut thin = surf();
    let mut thick = surf();
    seven_seg(
        &mut thin,
        FULL,
        FULL,
        "8",
        Color::WHITE,
        Color::TRANSPARENT,
        2,
        0,
        false,
    );
    seven_seg(
        &mut thick,
        FULL,
        FULL,
        "8",
        Color::WHITE,
        Color::TRANSPARENT,
        6,
        0,
        false,
    );
    assert!(count(&thick) > count(&thin));
}

#[test]
fn a_readout_stays_inside_its_box() {
    let mut s = surf();
    let at = Rect::new(10, 10, 40, 40);
    seven_seg(
        &mut s,
        at,
        FULL,
        "80",
        Color::WHITE,
        Color::WHITE,
        3,
        0,
        false,
    );
    assert!(count(&s) > 0, "the readout drew nothing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit_at(&s, x, y) || (10..50).contains(&x) && (10..50).contains(&y),
                "drew at ({x}, {y}), outside the box"
            );
        }
    }
}

#[test]
fn a_readout_respects_the_clip() {
    let mut s = surf();
    seven_seg(
        &mut s,
        FULL,
        Rect::new(0, 0, 20, 20),
        "88",
        Color::WHITE,
        Color::WHITE,
        3,
        0,
        false,
    );
    assert!(count(&s) > 0, "the part inside the clip went missing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit_at(&s, x, y) || (x < 20 && y < 20),
                "drew at ({x}, {y})"
            );
        }
    }
}

#[test]
fn a_box_too_small_for_its_bars_draws_them_thinner_or_not_at_all() {
    let drawn = |side: u32, thickness: u32| {
        let mut s = surf();
        let at = Rect::new(0, 0, side, side);
        let white = Color::WHITE;
        seven_seg(&mut s, at, FULL, "8", white, white, thickness, 0, false);
        s
    };
    // One pixel thick: the top bar, and the hole under it.
    let thin = drawn(6, 4);
    assert!(lit_at(&thin, 2, 0) && !lit_at(&thin, 2, 1));
    // Three bars and the two gaps between them do not fit in four pixels,
    // and whatever came out would not be a digit.
    assert_eq!(count(&drawn(4, 1)), 0);
}

#[test]
fn an_empty_box_draws_nothing() {
    let mut s = surf();
    seven_seg(
        &mut s,
        Rect::new(5, 5, 0, 0),
        FULL,
        "8",
        Color::WHITE,
        Color::WHITE,
        2,
        0,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn empty_text_draws_nothing() {
    let mut s = surf();
    seven_seg(
        &mut s,
        FULL,
        FULL,
        "",
        Color::WHITE,
        Color::WHITE,
        2,
        0,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn a_long_string_in_a_wide_box_does_not_panic() {
    let mut s = surf();
    let many = "8".repeat(500);
    seven_seg(
        &mut s,
        Rect::new(-1000, 0, u32::MAX / 2, 64),
        FULL,
        &many,
        Color::WHITE,
        Color::WHITE,
        2,
        0,
        false,
    );
    let mut s = surf();
    seven_seg(
        &mut s,
        Rect::new(i32::MAX - 8, 0, 64, 64),
        FULL,
        "88",
        Color::WHITE,
        Color::WHITE,
        2,
        0,
        false,
    );
    assert_eq!(count(&s), 0, "a box off the right of the screen drew on it");
}

/// The readout drawn white on black, with pointed bars or square ones.
fn eights(at: Rect, clip: Rect, antialias: bool) -> MemorySurface {
    let mut s = surf();
    let ghost = Color::TRANSPARENT;
    seven_seg(&mut s, at, clip, "88", Color::WHITE, ghost, 6, 0, antialias);
    s
}

#[test]
fn a_mitred_digit_stays_inside_the_box_its_square_bars_filled() {
    // Per digit, because a readout repaints one cell at a time: a point
    // reaching into the next cell would be left behind there.
    let at = Rect::new(7, 9, 50, 44);
    let (square, mitred) = (eights(at, FULL, false), eights(at, FULL, true));
    for cell in [7..32, 32..57] {
        let extent = |s: &MemorySurface| {
            let lit = |x: usize, y: usize| cell.contains(&x) && lit_at(s, x, y);
            let xs = (0..64).filter(|x| (0..64).any(|y| lit(*x, y)));
            let ys = (0..64).filter(|y| (0..64).any(|x| lit(x, *y)));
            (xs.clone().min(), xs.max(), ys.clone().min(), ys.max())
        };
        let (a, b) = (extent(&square), extent(&mitred));
        assert!(
            b.0 >= a.0 && b.1 <= a.1 && b.2 >= a.2 && b.3 <= a.3,
            "mitred {b:?} outside square {a:?}"
        );
    }
    assert_eq!(count(&mitred), {
        let mut inside = 0;
        for y in 9..53 {
            for x in 7..57 {
                inside += usize::from(lit_at(&mitred, x, y));
            }
        }
        inside
    });
}

#[test]
fn mitred_bars_are_whole_along_their_length_and_parted_at_the_corner() {
    let at = Rect::new(0, 0, 60, 60);
    let s = eights(at, FULL, true);
    let level = |x: usize, y: usize| s.pixels()[y * s.stride() + x * 4];
    // A cell is 30 wide and its bars 6 thick, so the digit is 24 across.
    assert_eq!(level(12, 3), 255, "the middle of the top bar");
    assert_eq!(level(3, 15), 255, "the middle of the upper left bar");
    // The middle of the corner the two share is on the line between their
    // points, where the hairline is.
    assert!(level(3, 3) < 128, "the corner is filled: {}", level(3, 3));
    // Each bar's point reaches into the corner square that was empty.
    assert!(level(5, 3) > 0, "the top bar has no point");
    assert!(level(3, 5) > 0, "the left bar has no point");
}

#[test]
fn a_mitred_readout_respects_the_clip() {
    let at = Rect::new(0, 0, 60, 60);
    let clip = Rect::new(3, 2, 30, 31);
    let (whole, part) = (eights(at, FULL, true), eights(at, clip, true));
    for y in 0..64usize {
        for x in 0..64usize {
            let o = y * whole.stride() + x * 4;
            let inside = (3..33).contains(&x) && (2..33).contains(&y);
            let want = if inside { whole.pixels()[o] } else { 0 };
            assert_eq!(part.pixels()[o], want, "pixel {x},{y}");
        }
    }
}

#[test]
fn a_mitred_bar_too_short_for_a_body_is_still_drawn_and_stays_in_its_cell() {
    // The shortest box a readout will draw in: the upright bars are a pixel
    // or two long between their points.
    let at = Rect::new(5, 5, 26, 20);
    for antialias in [false, true] {
        let mut s = surf();
        let ghost = Color::TRANSPARENT;
        seven_seg(&mut s, at, FULL, "8", Color::WHITE, ghost, 6, 0, antialias);
        assert!(lit_at(&s, 15, 8), "the top bar, antialias {antialias}");
        for (x, y) in (0..64).flat_map(|y| (0..64).map(move |x| (x, y))) {
            let inside = (5..31).contains(&x) && (5..25).contains(&y);
            assert!(inside || !lit_at(&s, x, y), "ink at {x},{y}");
        }
    }
}
