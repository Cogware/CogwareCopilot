// SPDX-License-Identifier: GPL-3.0-only
//! Tests for a readout whose digits are backed, set in, gapped or slanted.

use super::tests::{FULL, count, lit_at, surf};
use super::*;
use crate::MemorySurface;

const GHOST: Color = Color::rgb(40, 40, 40);

/// Draw `text` across the whole surface, three thick, cut as `style` says.
fn drawn(text: &str, style: SegStyle, antialias: bool) -> MemorySurface {
    let mut s = surf();
    readout(
        &mut s,
        FULL,
        FULL,
        text,
        Color::WHITE,
        GHOST,
        3,
        0,
        &style,
        antialias,
    );
    s
}

fn red_at(s: &MemorySurface, x: usize, y: usize) -> u8 {
    s.pixels()[y * s.stride() + x * 4 + 2]
}

#[test]
fn a_blank_cell_shows_its_unlit_eight_until_ghosts_are_switched_off() {
    let usual = SegStyle::default();
    let faint = drawn(" ", usual, false);
    let eight = drawn("8", usual, false);
    assert!(count(&faint) > 0, "a blank cell drew nothing");
    for (x, y) in (0..64).flat_map(|y| (0..64).map(move |x| (x, y))) {
        assert_eq!(lit_at(&faint, x, y), lit_at(&eight, x, y), "at {x},{y}");
    }
    let off = SegStyle {
        ghosts: false,
        ..usual
    };
    assert_eq!(count(&drawn(" ", off, false)), 0);
    // What is lit is the same either way.
    let one = drawn("1", off, false);
    assert!(count(&one) > 0 && count(&one) < count(&eight));
}

#[test]
fn a_backing_is_a_block_a_cell_with_the_digit_set_inside_it() {
    let style = SegStyle {
        backing: Color::rgb(90, 0, 0),
        backing_gap: 4,
        pad: 5,
        ..SegStyle::default()
    };
    let s = drawn("88", style, false);
    // Two cells of 32: a block 28 wide, then four pixels of nothing.
    for y in [0, 31, 63] {
        assert_eq!(red_at(&s, 0, y), 90, "the block's edge at row {y}");
        assert_eq!(red_at(&s, 27, y), 90);
        assert!(!lit_at(&s, 29, y), "the seam is painted at row {y}");
        assert_eq!(red_at(&s, 32, y), 90);
    }
    // Nothing of the digit within five pixels of its block's top or
    // bottom, and as much block to its left as to its right: 15 pixels of
    // digit in a block of 28.
    let digit = |x, y| red_at(&s, x, y) == 255;
    for (x, y) in (0..64).flat_map(|y| (0..64).map(move |x| (x, y))) {
        let inside = (5..59).contains(&y) && ((6..21).contains(&x) || (38..53).contains(&x));
        assert!(inside || !digit(x, y), "the digit reaches {x},{y}");
    }
    assert!(
        digit(6, 20) && digit(20, 20) && digit(9, 5) && digit(9, 58),
        "the digit does not fill its inset box"
    );
}

/// The first and last columns of `s` holding a lit pixel between `from`
/// and `to`.
fn extent(s: &MemorySurface, from: usize, to: usize) -> (usize, usize) {
    let lit = |x: &usize| (0..64).any(|y| red_at(s, *x, y) > 90);
    let first = (from..to).find(lit).expect("a digit");
    (first, (from..to).rfind(lit).expect("a digit"))
}

#[test]
fn a_digit_stands_in_the_middle_of_its_block_slanted_or_not() {
    for (slant, pad, width) in [(0, 0, 0), (0, 6, 0), (12, 0, 0), (-12, 4, 0), (12, 2, 12)] {
        for antialias in [false, true] {
            let style = SegStyle {
                backing: Color::rgb(90, 0, 0),
                backing_gap: 4,
                pad,
                slant,
                width,
                ..SegStyle::default()
            };
            let s = drawn("88", style, antialias);
            for block in [0, 32] {
                let (first, last) = extent(&s, block, block + 28);
                let (before, after) = (first - block, block + 27 - last);
                assert!(
                    // A slanted digit's corners are points, which an
                    // antialiased edge leaves a pixel short either way.
                    before.abs_diff(after) <= 2,
                    "{style:?} antialias={antialias}: {before} before and {after} after"
                );
            }
        }
    }
}

#[test]
fn a_digit_that_cannot_fit_is_cut_down_and_its_block_still_drawn() {
    // 92 pixel cells with bars 16 thick, set in 10 and slanted 5 degrees.
    let style = SegStyle {
        backing: Color::rgb(90, 0, 0),
        backing_gap: 4,
        pad: 10,
        slant: 5,
        ..SegStyle::default()
    };
    let at = Rect::new(0, 0, 275, 160);
    let bars = Bars::of(at, 3, 16, &style).expect("a readout this size has bars");
    assert!(bars.has_digit() && bars.cramped, "{bars:?}");
    assert!(
        bars.inset < 10 && bars.slanted(),
        "the inset gives way first"
    );
    // Everything asked for at once in a cell far too small for it.
    let tight = SegStyle {
        pad: 30,
        slant: 40,
        ..style
    };
    let bars = Bars::of(Rect::new(0, 0, 64, 64), 2, 16, &tight).expect("bars");
    assert!(bars.has_digit() && bars.cramped, "{bars:?}");
    let s = drawn("88", tight, false);
    assert_eq!(red_at(&s, 0, 0), 90, "the block is missing");
    let (first, last) = extent(&s, 0, 28);
    assert!(last < 28 && last - first >= 4, "{first}..{last}");
}

#[test]
fn a_cell_with_no_room_for_a_digit_still_shows_its_block() {
    let style = SegStyle {
        backing: Color::rgb(90, 0, 0),
        backing_gap: 1,
        ..SegStyle::default()
    };
    let mut s = surf();
    let at = Rect::new(0, 0, 10, 20);
    readout(
        &mut s,
        at,
        FULL,
        "88",
        Color::WHITE,
        GHOST,
        3,
        0,
        &style,
        false,
    );
    assert_eq!(red_at(&s, 0, 0), 90);
    assert_eq!(red_at(&s, 5, 19), 90);
    assert!((0..20).all(|y| (0..10).all(|x| red_at(&s, x, y) != 255)));
}

#[test]
fn a_block_may_have_round_corners() {
    for antialias in [false, true] {
        let style = SegStyle {
            backing: Color::rgb(90, 0, 0),
            backing_gap: 4,
            radius: 8,
            pad: 6,
            ..SegStyle::default()
        };
        let s = drawn("88", style, antialias);
        for (x, y) in [(0, 0), (27, 0), (0, 63), (27, 63), (32, 0), (59, 63)] {
            assert_eq!(red_at(&s, x, y), 0, "corner {x},{y} antialias={antialias}");
        }
        for (x, y) in [(14, 0), (0, 32), (27, 32), (14, 63), (4, 4)] {
            assert_eq!(red_at(&s, x, y), 90, "edge {x},{y} antialias={antialias}");
        }
    }
}

#[test]
fn a_digit_given_a_width_keeps_it_when_it_slants() {
    let wide = |slant| SegStyle {
        backing: Color::rgb(90, 0, 0),
        backing_gap: 0,
        slant,
        width: 30,
        ..SegStyle::default()
    };
    let at = Rect::new(0, 0, 64, 64);
    let (upright, slanted) = (
        Bars::of(at, 1, 3, &wide(0)).expect("bars"),
        Bars::of(at, 1, 3, &wide(15)).expect("bars"),
    );
    assert_eq!((upright.digit_w, slanted.digit_w), (30, 30));
    assert!(!slanted.cramped);
    // Fitted to its cell, the slant's run comes out of the digit.
    let fitted = Bars::of(
        at,
        1,
        3,
        &SegStyle {
            width: 0,
            ..wide(15)
        },
    )
    .expect("bars");
    assert!(fitted.digit_w < 61 - 15);
    // A width with no room for it is cut down to what there is.
    let over = Bars::of(
        at,
        1,
        3,
        &SegStyle {
            width: 90,
            ..wide(15)
        },
    )
    .expect("bars");
    assert!(over.cramped && over.digit_w <= 64);
}

#[test]
fn no_backing_leaves_the_digits_where_they_always_were() {
    let gap_only = SegStyle {
        backing_gap: 9,
        ..SegStyle::default()
    };
    let (a, b) = (
        drawn("128", gap_only, true),
        drawn("128", SegStyle::default(), true),
    );
    assert!(a.pixels() == b.pixels());
}

#[test]
fn a_segment_gap_draws_the_ends_of_the_bars_back() {
    for antialias in [false, true] {
        let wide = SegStyle {
            gap: 6,
            ..SegStyle::default()
        };
        let (tight, open) = (
            drawn("8", SegStyle::default(), antialias),
            drawn("8", wide, antialias),
        );
        assert!(count(&open) < count(&tight), "antialias={antialias}");
        // The top bar starts three pixels later and is as thick as it was.
        assert!(lit_at(&tight, 4, 1) && !lit_at(&open, 4, 1));
        assert!(lit_at(&open, 30, 0) && lit_at(&open, 30, 2) && !lit_at(&open, 30, 4));
    }
}

#[test]
fn a_slant_tips_the_digit_inside_its_cell() {
    for antialias in [false, true] {
        for slant in [14, -14] {
            let style = SegStyle {
                slant,
                ..SegStyle::default()
            };
            let s = drawn("1", style, antialias);
            // The one's two bars are its right-hand edge: where that is at
            // the head of the digit and at its foot.
            let edge = |y: usize| (0..64).rfind(|&x| lit_at(&s, x, y)).expect("a lit row");
            let (head, foot) = (edge(6), edge(57));
            if slant > 0 {
                assert!(head > foot + 8, "{head} against {foot}");
            } else {
                assert!(foot > head + 8, "{head} against {foot}");
            }
            assert!(head.max(foot) < 62, "the slant left the cell");
        }
    }
}

#[test]
fn what_a_bar_can_reach_covers_every_pixel_it_paints() {
    let styles = [
        SegStyle::default(),
        SegStyle {
            slant: 20,
            pad: 3,
            gap: 2,
            ..SegStyle::default()
        },
        SegStyle {
            slant: -20,
            ..SegStyle::default()
        },
    ];
    for style in styles {
        for antialias in [false, true] {
            let s = drawn("8.", style, antialias);
            let bars = Bars::of(FULL, 1, 3, &style).expect("room for a digit");
            let reach = |x: i32, y: i32| {
                (0..7)
                    .map(|bit| bars.reach(0, 0, bit))
                    .chain([bars.point(0, 0)])
                    .any(|r| r.contains(crate::Point { x, y }))
            };
            for (x, y) in (0..64).flat_map(|y| (0..64).map(move |x| (x, y))) {
                assert!(
                    !lit_at(&s, x, y) || reach(x as i32, y as i32),
                    "{style:?} antialias={antialias}: {x},{y} is outside every bar's reach"
                );
            }
        }
    }
}
