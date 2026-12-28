// SPDX-License-Identifier: GPL-3.0-only
//! Tests for drawing a widget leaning.

use alloc::vec::Vec;

use super::*;
use crate::render::fill_rect;
use crate::{MemorySurface, Rect};

fn surf(w: u32, h: u32) -> MemorySurface {
    MemorySurface::new(Size { w, h }, PixelFormat::Bgrx8888)
}

fn is_set(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    s.pixels()[o..o + 4] != [0, 0, 0, 0]
}

const BOX: Rect = Rect::new(10, 10, 30, 10);

/// A white block filling the upright box, drawn leaning by `degrees`.
fn leaned(degrees: i8, clip: Rect, smooth: bool) -> (MemorySurface, Rect) {
    let mut s = surf(60, 30);
    let (mut lean, upright, _) = Lean::new(&mut s, BOX, clip, degrees, smooth).unwrap();
    fill_rect(&mut lean, upright, Color::WHITE);
    (s, upright)
}

fn row(s: &MemorySurface, y: usize) -> (usize, usize) {
    let set: Vec<usize> = (0..60).filter(|&x| is_set(s, x, y)).collect();
    (set[0], set[set.len() - 1])
}

#[test]
fn a_lean_to_the_right_carries_the_top_over_and_leaves_the_foot() {
    let (s, upright) = leaned(45, BOX, false);
    assert_eq!(upright, Rect::new(10, 10, 20, 10));
    // The foot starts at the box's left edge and the head ends at its right.
    assert_eq!(row(&s, 19).0, 10 + 1);
    assert_eq!(row(&s, 10).1, 39);
    assert!(row(&s, 10).0 > row(&s, 19).0);
}

#[test]
fn a_lean_to_the_left_carries_the_foot_over() {
    let (s, _) = leaned(-45, BOX, false);
    assert!(row(&s, 19).0 > row(&s, 10).0);
    assert_eq!(row(&s, 19).1, 39);
}

#[test]
fn nothing_is_painted_outside_the_box_or_the_damage() {
    for degrees in [-45, -20, 7, 45] {
        for smooth in [false, true] {
            let clip = Rect::new(15, 12, 10, 5);
            let (s, _) = leaned(degrees, clip, smooth);
            for y in 0..30 {
                for x in 0..60 {
                    let inside = clip.contains(crate::Point {
                        x: x as i32,
                        y: y as i32,
                    });
                    assert!(inside || !is_set(&s, x, y), "{degrees} at {x},{y}");
                }
            }
        }
    }
}

#[test]
fn a_smooth_lean_blends_the_part_pixel_at_each_end_of_a_row() {
    let (s, _) = leaned(20, BOX, true);
    let px = |x: usize, y: usize| s.pixels()[y * s.stride() + x * 4];
    let (first, last) = row(&s, 14);
    assert!(px(first, 14) < 255, "the leading pixel is whole");
    assert!(px(last, 14) < 255, "the trailing pixel is whole");
    assert_eq!(px(first + 1, 14), 255);
}

#[test]
fn no_lean_and_no_room_for_one_are_both_drawn_upright() {
    let mut s = surf(60, 30);
    assert!(Lean::new(&mut s, BOX, BOX, 0, true).is_none());
    let tall = Rect::new(0, 0, 5, 20);
    assert!(Lean::new(&mut s, tall, tall, 45, true).is_none());
}

#[test]
fn one_colour_sent_as_a_run_lands_where_a_blended_span_of_it_does() {
    for (color, smooth) in [
        (Color::WHITE, true),
        (Color::rgba(255, 0, 0, 90), true),
        (Color::WHITE, false),
    ] {
        let (mut run, mut span) = (surf(60, 30), surf(60, 30));
        for y in 10..20 {
            let (mut lean, upright, _) = Lean::new(&mut run, BOX, BOX, 30, smooth).unwrap();
            lean.blend_run(upright.left(), y, upright.size.w, color);
            let (mut lean, upright, _) = Lean::new(&mut span, BOX, BOX, 30, smooth).unwrap();
            lean.blend_span(upright.left(), y, &[color; 30][..upright.size.w as usize]);
        }
        assert!(run.pixels() == span.pixels(), "{color:?}, smooth {smooth}");
        assert!(is_set(&run, 20, 15));
    }
}

#[test]
fn drawing_only_what_a_clip_needs_paints_the_clip_as_drawing_it_all_does() {
    for (degrees, smooth) in [(30, true), (-30, true), (12, false), (45, true)] {
        let mut whole = surf(60, 30);
        let (mut lean, upright, within) = Lean::new(&mut whole, BOX, BOX, degrees, smooth).unwrap();
        assert_eq!(within, BOX, "all of it is needed to paint all of it");
        fill_rect(&mut lean, upright, Color::WHITE);
        for clip in [
            Rect::new(22, 12, 5, 4),
            Rect::new(10, 10, 3, 10),
            Rect::new(36, 17, 4, 3),
        ] {
            let mut part = surf(60, 30);
            let (mut lean, upright, within) =
                Lean::new(&mut part, BOX, clip, degrees, smooth).unwrap();
            assert!(within.size.w < BOX.size.w, "{clip:?} needs {within:?}");
            if let Some(needed) = upright.intersection(within) {
                fill_rect(&mut lean, needed, Color::WHITE);
            }
            for y in clip.top()..clip.bottom() {
                for x in clip.left()..clip.right() {
                    let at = (x as usize, y as usize);
                    assert_eq!(
                        is_set(&part, at.0, at.1),
                        is_set(&whole, at.0, at.1),
                        "{degrees} degrees, {clip:?}, pixel {at:?}"
                    );
                }
            }
        }
    }
}

/// One row of a 20 degree lean, drawn by `draw` into the upright box.
fn one_row(draw: impl Fn(&mut Lean<'_, MemorySurface>, i32, i32, u32)) -> MemorySurface {
    let mut s = surf(60, 30);
    for y in 10..20 {
        let (mut lean, upright, _) = Lean::new(&mut s, BOX, BOX, 20, true).unwrap();
        draw(&mut lean, upright.left(), y, upright.size.w);
    }
    s
}

#[test]
fn a_blended_span_slides_by_the_part_pixel_a_filled_one_does() {
    for color in [Color::WHITE, Color::rgb(40, 200, 90)] {
        let filled = one_row(|lean, x, y, w| lean.fill_span(x, y, w, color));
        let blended = one_row(|lean, x, y, w| lean.blend_span(x, y, &[color; 30][..w as usize]));
        let copied = one_row(|lean, x, y, w| lean.blit_span(x, y, &[color; 30][..w as usize]));
        assert!(filled.pixels() == blended.pixels(), "{color:?} blended");
        assert!(filled.pixels() == copied.pixels(), "{color:?} copied");
        // Part of a pixel at each end, which sliding by whole pixels has not.
        let px = |x: usize| filled.pixels()[14 * filled.stride() + x * 4 + 1];
        let (first, last) = row(&filled, 14);
        assert!(px(first) < color.g && px(last) < color.g && px(first + 1) == color.g);
    }
}

#[test]
fn pieces_of_a_row_that_meet_leave_no_seam_however_each_is_sent() {
    let ink = Color::rgb(255, 255, 255);
    let soft = Color::rgba(255, 255, 255, 120);
    for color in [ink, soft] {
        let whole = one_row(|lean, x, y, w| lean.blend_run(x, y, w, color));
        let run = [color; 30];
        let halves = one_row(|lean, x, y, w| {
            let half = w / 2;
            lean.blend_span(x, y, &run[..half as usize]);
            lean.blend_run(x + half as i32, y, w - half, color);
        });
        // Blended in two goes, the pixel where they meet is rounded twice.
        let apart = whole.pixels().iter().zip(halves.pixels());
        let worst = apart.map(|(a, b)| a.abs_diff(*b)).max();
        assert!(worst <= Some(1), "{color:?}, a span then a run: {worst:?}");
        let thirds = one_row(|lean, x, y, w| {
            lean.blend_span(x, y, &run[..3]);
            lean.fill_span(x + 3, y, w - 6, color);
            lean.blend_span(x + w as i32 - 3, y, &run[..3]);
        });
        if color.is_opaque() {
            assert!(
                whole.pixels() == thirds.pixels(),
                "an edge, a fill and an edge"
            );
        }
    }
}

#[test]
fn two_colours_that_meet_share_the_pixel_between_them() {
    let (red, blue) = (Color::rgb(255, 0, 0), Color::rgb(0, 0, 255));
    let s = one_row(|lean, x, y, w| {
        lean.fill_span(x, y, w / 2, red);
        lean.fill_span(x + (w / 2) as i32, y, w - w / 2, blue);
    });
    // Bgrx: nothing of the black underneath shows where the two meet.
    for x in row(&s, 14).0 + 1..row(&s, 14).1 {
        let o = 14 * s.stride() + x * 4;
        let (b, r) = (u32::from(s.pixels()[o]), u32::from(s.pixels()[o + 2]));
        assert!(b + r >= 253, "pixel {x} is {r} red and {b} blue");
    }
}

#[test]
fn a_soft_edge_keeps_its_slope_between_pixels() {
    // A ramp of alpha, as the edge of a haze is: slid by part of a pixel,
    // each pixel lies between the two it came from.
    let ramp: [Color; 8] = core::array::from_fn(|i| Color::rgba(255, 255, 255, 30 * i as u8));
    let mut s = surf(60, 30);
    let (mut lean, upright, _) = Lean::new(&mut s, BOX, BOX, 20, true).unwrap();
    for y in 10..20 {
        lean.blend_span(upright.left(), y, &ramp);
    }
    let px = |x: usize, y: usize| s.pixels()[y * s.stride() + x * 4];
    for y in 10..20 {
        let first = row(&s, y).0;
        for x in first..first + 6 {
            assert!(px(x, y) < px(x + 1, y), "row {y} steps at {x}");
            assert!(px(x + 1, y) - px(x, y) <= 31, "row {y} jumps at {x}");
        }
    }
    // Rows slide by less than a pixel each, so no two differ by a whole step.
    let column = row(&s, 19).0 + 6;
    for y in 10..19 {
        let step = i32::from(px(column, y + 1)) - i32::from(px(column, y));
        assert!(
            (1..30).contains(&step),
            "rows {y} and the next differ by {step}"
        );
    }
}
