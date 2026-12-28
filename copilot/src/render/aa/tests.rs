// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the antialiased primitives.

use super::*;
use crate::{MemorySurface, PixelFormat, Size};

const W: Color = Color::WHITE;
const AREA: Rect = Rect::new(0, 0, 32, 32);

fn surf() -> MemorySurface {
    MemorySurface::new(Size { w: 32, h: 32 }, PixelFormat::Bgrx8888)
}

/// The red channel at a pixel, which for white on black is its coverage.
fn level(s: &MemorySurface, x: usize, y: usize) -> u8 {
    s.pixels()[y * s.stride() + x * 4 + 2]
}

#[test]
fn rounding_helpers_agree_with_the_mathematics_below_zero() {
    assert_eq!(floor_i(-0.5), -1);
    assert_eq!(floor_i(2.0), 2);
    assert_eq!(ceil_i(-0.5), 0);
    assert_eq!(ceil_i(2.0), 2);
    assert_eq!(ceil_i(2.1), 3);
    assert_eq!(round_i(-1.5), -1);
    assert_eq!(round_i(1.5), 2);
    assert_eq!(round_i(1.49), 1);
}

#[test]
fn a_fractional_rect_paints_its_edges_by_coverage() {
    let mut s = surf();
    frac_rect(&mut s, AREA, 2.5, 2.0, 5.5, 4.0, W, true);
    assert_eq!(level(&s, 3, 2), 255, "the inside is solid");
    assert!(
        (120..=135).contains(&level(&s, 2, 2)),
        "left edge {}",
        level(&s, 2, 2)
    );
    assert!(
        (120..=135).contains(&level(&s, 5, 2)),
        "right edge {}",
        level(&s, 5, 2)
    );
    assert_eq!(level(&s, 1, 2), 0);
    assert_eq!(level(&s, 6, 2), 0);
    assert_eq!(level(&s, 3, 4), 0, "the row below is untouched");
}

#[test]
fn a_fractional_rect_without_antialiasing_rounds_to_pixels() {
    let mut s = surf();
    frac_rect(&mut s, AREA, 2.5, 2.0, 5.4, 4.0, W, false);
    assert_eq!(level(&s, 2, 2), 0, "2.5 rounds up to 3");
    assert_eq!(level(&s, 3, 2), 255);
    assert_eq!(level(&s, 4, 2), 255);
    assert_eq!(level(&s, 5, 2), 0, "5.4 rounds down to 5");
}

#[test]
fn two_abutting_fractional_rects_leave_a_faint_seam() {
    // The cell boundary at 4.3: the pixel takes 0.3 of one and 0.7 of
    // the other. Coverage composes as alpha, so the second blend covers
    // 0.7 of what the first left, and the seam pixel reaches 79% rather
    // than full. That is why a bargraph with no gap between its cells
    // keeps rounded edges: a seam is worse than a pixel of unevenness.
    let mut s = surf();
    frac_rect(&mut s, AREA, 1.0, 1.0, 4.3, 3.0, W, true);
    frac_rect(&mut s, AREA, 4.3, 1.0, 8.0, 3.0, W, true);
    let seam = level(&s, 4, 1);
    assert!((190..=210).contains(&seam), "seam pixel {seam}");
}

#[test]
fn a_line_has_soft_edges_and_a_solid_core() {
    let mut s = surf();
    // Half a width of 2.5 either side of 16.5 reaches from 15.25 to
    // 17.75: row 16 is wholly inside and rows 15 and 17 are three
    // quarters covered.
    line(&mut s, AREA, (3.0, 16.5), (30.0, 16.5), 2.5, W, true);
    assert_eq!(level(&s, 16, 16), 255, "the core is solid");
    let edge = level(&s, 16, 15);
    assert!(edge > 0 && edge < 255, "edge {edge}");
    assert_eq!(level(&s, 16, 14), 0);
    assert_eq!(level(&s, 0, 16), 0, "before the start and its round cap");
}

#[test]
fn a_diagonal_line_covers_its_corner_pixels_partly() {
    let mut s = surf();
    line(&mut s, AREA, (1.0, 1.0), (30.0, 30.0), 1.0, W, true);
    let on = level(&s, 15, 15);
    let beside = level(&s, 16, 15);
    assert!(on > 0, "nothing on the diagonal");
    assert!(beside > 0 && beside < on, "beside {beside}, on {on}");
}

#[test]
fn a_disc_is_solid_inside_and_soft_at_the_rim() {
    let mut s = surf();
    // The centre sits on a pixel corner, so a radius of 5.5 cuts pixel
    // row 10 -- which spans 5 to 6 away -- down the middle.
    disc(&mut s, AREA, (16.0, 16.0), 5.5, W, true);
    assert_eq!(level(&s, 16, 16), 255);
    assert_eq!(level(&s, 16, 24), 0);
    let rim = level(&s, 16, 10);
    assert!(rim > 0 && rim < 255, "rim {rim}");
}

#[test]
fn an_arc_stays_within_its_sweep() {
    let mut s = surf();
    // A quarter turn from twelve o'clock, clockwise: the top-right.
    let top = -(TURN / 4);
    arc(
        &mut s,
        AREA,
        (16.0, 16.0),
        8.0,
        12.0,
        top,
        TURN / 4,
        W,
        true,
    );
    assert!(level(&s, 23, 9) > 0, "the top-right quadrant is empty");
    assert_eq!(level(&s, 9, 23), 0, "the bottom-left quadrant was painted");
    assert_eq!(level(&s, 16, 16), 0, "the hole was painted");
}

#[test]
fn a_reflex_arc_is_the_complement_of_the_small_one() {
    let mut s = surf();
    let top = -(TURN / 4);
    arc(
        &mut s,
        AREA,
        (16.0, 16.0),
        8.0,
        12.0,
        top,
        TURN * 3 / 4,
        W,
        true,
    );
    assert!(level(&s, 23, 9) > 0, "top-right");
    assert!(level(&s, 23, 23) > 0, "bottom-right");
    assert!(level(&s, 9, 23) > 0, "bottom-left");
    assert_eq!(level(&s, 9, 9), 0, "top-left is the part left out");
}

#[test]
fn a_full_turn_is_a_whole_ring() {
    let mut s = surf();
    arc(&mut s, AREA, (16.0, 16.0), 8.0, 12.0, 0, TURN, W, true);
    for (x, y) in [(23, 9), (23, 23), (9, 23), (9, 9)] {
        assert!(level(&s, x, y) > 0, "({x}, {y}) is empty");
    }
}

#[test]
fn nothing_lands_outside_the_clip() {
    let mut s = surf();
    let clip = Rect::new(0, 0, 16, 32);
    line(
        &mut s,
        AREA,
        (2.0, 16.0),
        (30.0, 16.0),
        3.0,
        Color::BLACK,
        true,
    );
    line(&mut s, clip, (2.0, 16.0), (30.0, 16.0), 3.0, W, true);
    disc(&mut s, clip, (16.0, 4.0), 6.0, W, true);
    frac_rect(&mut s, clip, 10.0, 24.5, 30.0, 28.5, W, true);
    for y in 0..32 {
        for x in 16..32 {
            assert_eq!(level(&s, x, y), 0, "({x}, {y}) was painted");
        }
    }
}

#[test]
fn a_surface_that_cannot_be_read_gets_whole_pixels() {
    // The fallback in `blend_span`: half-covered or more is written
    // solid, less is left alone.
    struct WriteOnly(MemorySurface);
    impl Surface for WriteOnly {
        fn size(&self) -> Size {
            self.0.size()
        }
        fn format(&self) -> PixelFormat {
            self.0.format()
        }
        fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
            self.0.fill_span(x, y, count, color);
        }
        fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
            self.0.blit_span(x, y, src);
        }
        fn present(&mut self, _: Option<Rect>) {}
    }
    let mut s = WriteOnly(surf());
    frac_rect(&mut s, AREA, 2.0, 2.0, 5.75, 3.0, W, true);
    assert_eq!(level(&s.0, 4, 2), 255);
    assert_eq!(level(&s.0, 5, 2), 255, "three quarters covered is written");
    frac_rect(&mut s, AREA, 2.0, 5.0, 5.25, 6.0, W, true);
    assert_eq!(level(&s.0, 5, 5), 0, "a quarter covered is left alone");
}

#[test]
fn a_rectangle_thinner_than_a_pixel_is_blended_once() {
    // Four tenths of column 5: 0.4 * 255 = 102. Blended twice it would be
    // 102 + 0.4 * (255 - 102) = 163.
    let mut s = surf();
    frac_rect(&mut s, AREA, 5.3, 2.0, 5.7, 4.0, W, true);
    assert_eq!(level(&s, 5, 2), 102);
    assert_eq!(level(&s, 4, 2), 0);
    assert_eq!(level(&s, 6, 2), 0);
}

#[test]
fn a_clip_that_leaves_only_an_edge_column_blends_it_once() {
    // The rectangle ends three eighths into column 14, and the clip begins
    // there: 0.375 * 255 = 95.6.
    let mut s = surf();
    frac_rect(
        &mut s,
        Rect::new(14, 0, 18, 32),
        10.0,
        2.0,
        14.375,
        4.0,
        W,
        true,
    );
    assert_eq!(level(&s, 14, 2), 96);
    assert_eq!(level(&s, 13, 2), 0, "the clip keeps the rest out");
}
