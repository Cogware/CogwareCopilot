// SPDX-License-Identifier: GPL-3.0-only
//! Tests for text, plain and smoothed.

use super::*;
use crate::font::{BUILTIN, default_font};
use crate::{MemorySurface, PixelFormat, Size};
use alloc::vec::Vec;

const W: u32 = 400;
const H: u32 = 120;
const FULL: Rect = Rect::new(0, 0, W, H);
/// Off the origin, so a cell that leaked left or up would have room to show.
const AT: Rect = Rect::new(9, 7, 380, 100);
const SAMPLE: &str = "AKMRWXkvxyz%/\\4827#@";

fn hack() -> Font<'static> {
    Font::parse(BUILTIN[1].1).expect("hack-24 is compiled in")
}

fn draw(text: &str, font: &Font<'_>, scale: u8, clip: Rect, antialias: bool) -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888);
    draw_text(
        &mut s,
        text,
        Color::WHITE,
        AT,
        clip,
        font,
        scale,
        Align::Left,
        VAlign::Top,
        antialias,
    );
    s
}

/// The blue channel of every pixel, row by row: white ink on black, so it is
/// the coverage that was painted.
fn levels(s: &MemorySurface) -> Vec<u8> {
    (0..H as usize)
        .flat_map(|y| (0..W as usize).map(move |x| (x, y)))
        .map(|(x, y)| s.pixels()[y * s.stride() + x * 4])
        .collect()
}

/// The smallest rectangle holding every pixel that is not background.
fn extent(levels: &[u8]) -> (usize, usize, usize, usize) {
    let mut b = (usize::MAX, usize::MAX, 0, 0);
    for (i, _) in levels.iter().enumerate().filter(|(_, v)| **v != 0) {
        let (x, y) = (i % W as usize, i / W as usize);
        b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
    }
    b
}

#[test]
fn unsmoothed_text_is_each_ink_pixel_as_a_square() {
    // The plain path spelt out a pixel at a time, at both atlas depths: ink
    // is a pixel at least half covered, magnified into a hard square.
    for (font, scale) in [
        (default_font(), 1),
        (default_font(), 3),
        (hack(), 1),
        (hack(), 2),
    ] {
        let got = levels(&draw(SAMPLE, &font, scale, FULL, false));
        let mut want = alloc::vec![0u8; got.len()];
        let mag = usize::from(scale);
        for (n, ch) in SAMPLE.chars().enumerate() {
            let pen = AT.left() as usize + n * usize::from(font.advance) * mag;
            for y in 0..usize::from(font.cell_h) * mag {
                for x in 0..usize::from(font.cell_w) * mag {
                    let (px, py) = (pen + x, AT.top() as usize + y);
                    if px < W as usize && font.pixel(ch, (x / mag) as u32, (y / mag) as u32) {
                        want[py * W as usize + px] = 255;
                    }
                }
            }
        }
        assert!(got == want, "scale {scale}, cell height {}", font.cell_h);
    }
}

#[test]
fn a_one_bit_font_at_its_own_size_has_nothing_to_smooth() {
    let font = default_font();
    let plain = draw(SAMPLE, &font, 1, FULL, false);
    let smooth = draw(SAMPLE, &font, 1, FULL, true);
    assert!(plain.pixels() == smooth.pixels());
}

#[test]
fn a_magnified_diagonal_is_blended_rather_than_stepped() {
    let font = default_font();
    let smooth = levels(&draw("X", &font, 6, FULL, true));
    let edge = smooth.iter().filter(|v| (1..255).contains(*v)).count();
    assert!(edge > 40, "only {edge} partly covered pixels");
    // The strokes keep their weight: smoothing moves ink about the steps of
    // a staircase without thinning or fattening the stroke.
    let plain = levels(&draw("X", &font, 6, FULL, false));
    let sum = |l: &[u8]| l.iter().map(|v| usize::from(*v)).sum::<usize>() / 255;
    let (a, b) = (sum(&plain), sum(&smooth));
    assert!(a.abs_diff(b) * 8 < a, "ink went from {a} pixels to {b}");
}

#[test]
fn smoothed_magnified_text_stays_inside_the_box_it_had_unsmoothed() {
    let font = default_font();
    for scale in [2, 3, 4, 5, 8] {
        let plain = extent(&levels(&draw(SAMPLE, &font, scale, FULL, false)));
        let smooth = extent(&levels(&draw(SAMPLE, &font, scale, FULL, true)));
        assert!(
            smooth.0 >= plain.0
                && smooth.1 >= plain.1
                && smooth.2 <= plain.2
                && smooth.3 <= plain.3,
            "scale {scale}: {smooth:?} outside {plain:?}"
        );
    }
}

#[test]
fn smoothed_text_never_leaves_its_glyph_cells() {
    let font = hack();
    for scale in [1u8, 2, 3] {
        let mag = usize::from(scale);
        let got = levels(&draw(SAMPLE, &font, scale, FULL, true));
        let (left, top) = (AT.left() as usize, AT.top() as usize);
        let right = left
            + ((SAMPLE.len() - 1) * usize::from(font.advance) + usize::from(font.cell_w)) * mag;
        let bottom = top + usize::from(font.cell_h) * mag;
        let b = extent(&got);
        assert!(
            b.0 >= left && b.1 >= top && b.2 < right && b.3 < bottom,
            "scale {scale}: ink at {b:?}"
        );
    }
}

#[test]
fn a_coverage_font_at_its_own_size_paints_its_coverage() {
    let font = hack();
    let got = levels(&draw("R", &font, 1, FULL, true));
    let mut partial = 0;
    for y in 0..u32::from(font.cell_h) {
        for x in 0..u32::from(font.cell_w) {
            let want = font.coverage('R', x, y);
            let at = (AT.top() as u32 + y) * W + AT.left() as u32 + x;
            assert_eq!(got[at as usize], want, "pixel {x},{y}");
            partial += usize::from((1..255).contains(&want));
        }
    }
    assert!(partial > 20, "the atlas carries no coverage to speak of");
}

#[test]
fn a_partial_repaint_of_smoothed_text_matches_the_whole() {
    // A clip that cuts glyphs through the middle both ways: what is inside
    // must be what a full repaint put there, and nothing outside is touched.
    let clip = Rect::new(40, 20, 97, 31);
    for (font, scale) in [(default_font(), 4), (hack(), 1), (hack(), 3)] {
        let whole = levels(&draw(SAMPLE, &font, scale, FULL, true));
        let part = levels(&draw(SAMPLE, &font, scale, clip, true));
        for (i, (w, p)) in whole.iter().zip(&part).enumerate() {
            let (x, y) = ((i % W as usize) as i32, (i / W as usize) as i32);
            let inside =
                x >= clip.left() && x < clip.right() && y >= clip.top() && y < clip.bottom();
            assert_eq!(*p, if inside { *w } else { 0 }, "scale {scale} at {x},{y}");
        }
    }
}

#[test]
fn smoothed_text_off_every_edge_of_the_surface_is_clipped() {
    let font = default_font();
    let mut s = MemorySurface::new(Size { w: 30, h: 20 }, PixelFormat::Bgrx8888);
    let huge = Rect::new(-1000, -1000, 4000, 4000);
    let at = Rect::new(-20, -15, 3000, 600);
    // The stem of a T runs down the middle of what is left on the surface.
    draw_text(
        &mut s,
        "T",
        Color::WHITE,
        at,
        huge,
        &font,
        14,
        Align::Left,
        VAlign::Top,
        true,
    );
    assert!(s.pixels().iter().any(|v| *v != 0));
}

#[test]
fn a_diagonal_of_corner_to_corner_pixels_is_one_unbroken_stroke() {
    // Where two ink pixels of a one-bit glyph meet only at a corner, the
    // point they share is the middle of the stroke and not a gap in it.
    let font = default_font();
    let (x, y) = (0..4u32)
        .flat_map(|x| (0..6u32).map(move |y| (x, y)))
        .find(|&(x, y)| {
            font.pixel('/', x, y + 1)
                && font.pixel('/', x + 1, y)
                && !font.pixel('/', x, y)
                && !font.pixel('/', x + 1, y + 1)
        })
        .expect("a slash has a corner-to-corner step in it");
    let scale = 6u32;
    let got = levels(&draw("/", &font, scale as u8, FULL, true));
    let joint = (AT.top() as u32 + (y + 1) * scale) * W + AT.left() as u32 + (x + 1) * scale;
    for at in [joint, joint - 1, joint - W, joint - W - 1] {
        assert_eq!(got[at as usize], 255, "the stroke is broken at its joint");
    }
}
