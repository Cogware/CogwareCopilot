// SPDX-License-Identifier: GPL-3.0-only
//! Tests for text set in a font whose glyphs advance by different amounts.

use super::*;
use crate::{MemorySurface, PixelFormat, Size};
use alloc::vec::Vec;

const W: u32 = 60;
const H: u32 = 8;
const FULL: Rect = Rect::new(0, 0, W, H);
const AT: Rect = Rect::new(9, 2, 40, 4);

/// `A`, `B` and `C` in a 4x1 cell with the pen one pixel into it, advancing
/// 2, 5 and 3. `A` inks the pixel at the pen, `B` that and the two after it,
/// and `C` the one left of the pen, as a glyph that overhangs does.
fn atlas() -> Vec<u8> {
    let mut bytes = b"CPFN".to_vec();
    bytes.extend_from_slice(&3u16.to_le_bytes());
    bytes.extend_from_slice(&[4, 1, 6, 3]);
    bytes.extend_from_slice(&65u32.to_le_bytes());
    bytes.extend_from_slice(&3u32.to_le_bytes());
    bytes.push(1);
    bytes.extend_from_slice(&[2, 5, 3]);
    bytes.extend_from_slice(&[0x0F, 0x00, 0x0F, 0xFF, 0xF0, 0x00]);
    bytes
}

/// The columns `text` inks on the first row it is drawn on.
fn inked(text: &str, scale: u8, align: Align, clip: Rect, antialias: bool) -> Vec<i32> {
    let bytes = atlas();
    let font = Font::parse(&bytes).expect("the atlas above is well formed");
    let mut s = MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888);
    draw_text(
        &mut s,
        text,
        Color::WHITE,
        AT,
        clip,
        &font,
        scale,
        align,
        VAlign::Top,
        antialias,
    );
    let row = AT.top() as usize * s.stride();
    (0..W as i32)
        .filter(|x| s.pixels()[row + *x as usize * 4] != 0)
        .collect()
}

#[test]
fn the_pen_moves_by_each_glyphs_own_advance() {
    // Fixed, these would stand six apart; the pen starts on the box's edge
    // and not a cell's, so the first glyph is not pushed in by the origin.
    for antialias in [false, true] {
        let got = inked("ABA", 1, Align::Left, FULL, antialias);
        assert_eq!(got, [9, 11, 12, 13, 16], "antialias={antialias}");
    }
}

#[test]
fn a_run_is_aligned_by_the_sum_of_its_advances() {
    // Nine pixels of advance in a box of forty.
    assert_eq!(
        inked("ABA", 1, Align::Right, FULL, false),
        [40, 42, 43, 44, 47]
    );
    assert_eq!(
        inked("ABA", 1, Align::Center, FULL, false),
        [24, 26, 27, 28, 31]
    );
    assert_eq!(inked("B", 1, Align::Right, FULL, false), [44, 45, 46]);
}

#[test]
fn magnified_advances_are_magnified_too() {
    for antialias in [false, true] {
        let got = inked("AB", 2, Align::Left, FULL, antialias);
        assert_eq!(
            got,
            [9, 10, 13, 14, 15, 16, 17, 18],
            "antialias={antialias}"
        );
    }
}

#[test]
fn a_character_outside_the_font_advances_by_the_default() {
    assert_eq!(inked("A?A", 1, Align::Left, FULL, false), [9, 17]);
}

#[test]
fn clipping_does_not_move_a_proportional_run() {
    // Glyphs left of the clip still have to carry the pen their own way.
    let clip = Rect::new(12, 0, 20, H);
    for antialias in [false, true] {
        let got = inked("ABAB", 1, Align::Left, clip, antialias);
        assert_eq!(got, [12, 13, 16, 18, 19, 20], "antialias={antialias}");
    }
}

#[test]
fn an_overhanging_glyph_inks_left_of_its_pen() {
    assert_eq!(inked("AC", 1, Align::Left, FULL, false), [9, 10]);
    // Not past the box, though, which is all a change of text repaints.
    assert_eq!(inked("CA", 1, Align::Left, FULL, false), [12]);
    assert_eq!(
        inked("B", 1, Align::Right, Rect::new(0, 0, 46, H), false),
        [44, 45]
    );
}
