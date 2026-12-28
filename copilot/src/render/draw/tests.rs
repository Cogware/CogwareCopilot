// SPDX-License-Identifier: GPL-3.0-only
//! Tests for drawing a single widget.

use super::*;
use crate::asset::{AnimTable, Image, ImageTable};
use crate::font::{Font, default_font};
use crate::widget::{Align, Kind, VAlign};
use crate::{Color, MemorySurface, PixelFormat, Rect, Size};
use alloc::string::String;

/// Parsed once per call; the atlas is 683 bytes and parsing is a
/// header read, so a test does not need to cache it.
pub(super) fn font() -> Font<'static> {
    default_font()
}

/// Empty tables plus the built-in font, which is what most tests need.
pub(super) fn res<'a>(
    images: &'a ImageTable,
    anims: &'a AnimTable,
    font: &'a Font<'a>,
) -> Resources<'a> {
    Resources {
        images,
        anims,
        font,
        menus: &[],
        fonts: &[],
    }
}

pub(super) fn surf(w: u32, h: u32) -> MemorySurface {
    MemorySurface::new(Size { w, h }, PixelFormat::Bgrx8888)
}

/// Pixel at (x, y) as (b, g, r, x).
pub(super) fn px(s: &MemorySurface, x: usize, y: usize) -> [u8; 4] {
    let o = y * s.stride() + x * 4;
    [
        s.pixels()[o],
        s.pixels()[o + 1],
        s.pixels()[o + 2],
        s.pixels()[o + 3],
    ]
}

pub(super) fn is_set(s: &MemorySurface, x: usize, y: usize) -> bool {
    px(s, x, y) != [0, 0, 0, 0]
}

pub(super) fn count_set(s: &MemorySurface) -> usize {
    let w = s.stride() / 4;
    let h = s.pixels().len() / s.stride();
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| is_set(s, x, y))
        .count()
}

pub(super) const FULL: Rect = Rect::new(0, 0, 100, 100);

#[test]
fn a_panel_fills_its_rectangle() {
    let mut s = surf(10, 10);
    let k = Kind::Panel {
        background: Color::WHITE,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(2, 3, 4, 2),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 8);
    assert!(is_set(&s, 2, 3) && is_set(&s, 5, 4));
    assert!(!is_set(&s, 1, 3) && !is_set(&s, 6, 3));
}

#[test]
fn a_transparent_panel_draws_nothing() {
    let mut s = surf(10, 10);
    let k = Kind::Panel {
        background: Color::TRANSPARENT,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 10, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 0);
}

#[test]
fn nothing_outside_the_clip_is_touched() {
    // The compositor's whole contract: a repaint of one damage rectangle
    // must not disturb a widget that was not dirty.
    let mut s = surf(10, 10);
    let k = Kind::Panel {
        background: Color::WHITE,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 10, 10),
        Rect::new(0, 0, 3, 3),
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 9);
    assert!(is_set(&s, 2, 2));
    assert!(!is_set(&s, 3, 0) && !is_set(&s, 0, 3));
}

#[test]
fn a_widget_disjoint_from_the_clip_draws_nothing() {
    let mut s = surf(10, 10);
    let k = Kind::Panel {
        background: Color::WHITE,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 4, 4),
        Rect::new(5, 5, 4, 4),
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 0);
}

#[test]
fn a_frame_draws_only_its_outline() {
    let mut s = surf(10, 10);
    let k = Kind::Frame {
        color: Color::WHITE,
        width: 1,
        radius: 0,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 4, 4),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    // Perimeter of a 4x4 box, corners counted once: 12.
    assert_eq!(count_set(&s), 12);
    assert!(is_set(&s, 0, 0) && is_set(&s, 3, 3));
    assert!(!is_set(&s, 1, 1), "the interior must stay clear");
}

#[test]
fn a_transparent_frame_draws_nothing() {
    let mut s = surf(10, 10);
    let k = Kind::Frame {
        color: Color::TRANSPARENT,
        width: 1,
        radius: 0,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 4, 4),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 0);
}

#[test]
fn a_label_draws_its_text() {
    let mut s = surf(40, 10);
    let k = Kind::Label {
        text: String::from("88"),
        color: Color::WHITE,
        scale: 1,
        align: Align::Left,
        valign: VAlign::Top,
        font: 0,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 40, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert!(count_set(&s) > 20, "expected glyph ink");
    assert!(is_set(&s, 1, 0), "first glyph");
    assert!(is_set(&s, 7, 0), "second glyph, one advance along");
}

#[test]
fn an_empty_label_draws_nothing() {
    let mut s = surf(40, 10);
    let k = Kind::Label {
        text: String::new(),
        color: Color::WHITE,
        scale: 1,
        align: Align::Left,
        valign: VAlign::Top,
        font: 0,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 40, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 0);
}

#[test]
fn a_transparent_label_draws_nothing() {
    let mut s = surf(40, 10);
    let k = Kind::Label {
        text: String::from("88"),
        color: Color::TRANSPARENT,
        scale: 1,
        align: Align::Left,
        valign: VAlign::Top,
        font: 0,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 40, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 0);
}

#[test]
fn a_label_is_clipped_rather_than_wrapped() {
    // A label is a fixed box in a scene; reflowing it would move things
    // the author positioned by hand.
    let mut s = surf(40, 10);
    let k = Kind::Label {
        text: String::from("8888888888"),
        color: Color::WHITE,
        scale: 1,
        align: Align::Left,
        valign: VAlign::Top,
        font: 0,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 40, 10),
        Rect::new(0, 0, 12, 10),
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert!(is_set(&s, 1, 0), "the part inside the clip went missing");
    for y in 0..10 {
        for x in 12..40 {
            assert!(!is_set(&s, x, y), "ink escaped the clip at {x},{y}");
        }
    }
}

#[test]
fn a_label_starting_left_of_the_clip_still_lands_correctly() {
    // The pen has to advance through glyphs it does not draw, or the text
    // shifts left by however many were skipped.
    let mut a = surf(40, 10);
    let mut b = surf(40, 10);
    let k = Kind::Label {
        text: String::from("18"),
        color: Color::WHITE,
        scale: 1,
        align: Align::Left,
        valign: VAlign::Top,
        font: 0,
    };
    draw_kind(
        &mut a,
        &k,
        Rect::new(0, 0, 40, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    draw_kind(
        &mut b,
        &k,
        Rect::new(0, 0, 40, 10),
        Rect::new(6, 0, 34, 10),
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    for y in 0..10 {
        for x in 6..40 {
            assert_eq!(
                is_set(&a, x, y),
                is_set(&b, x, y),
                "second glyph moved at {x},{y}"
            );
        }
    }
}

#[test]
fn an_image_with_no_table_entry_draws_the_missing_placeholder() {
    // Drawing nothing would be indistinguishable from a widget that works
    // correctly and is simply transparent -- the worst possible outcome
    // for someone debugging a wrong asset path.
    let mut s = surf(10, 10);
    draw_kind(
        &mut s,
        &Kind::Image { image: 0 },
        Rect::new(0, 0, 4, 4),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 16);
    assert_eq!(px(&s, 0, 0), [255, 0, 255, 255], "magenta placeholder");
}

#[test]
fn an_image_is_blitted_at_its_natural_size() {
    let mut s = surf(10, 10);
    let mut table = ImageTable::new();
    table.push(Image::new(2, 2, alloc::vec![Color::rgb(0, 255, 0); 4]).unwrap());
    draw_kind(
        &mut s,
        &Kind::Image { image: 0 },
        Rect::new(1, 1, 2, 2),
        FULL,
        res(&table, &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 4);
    assert_eq!(px(&s, 1, 1), [0, 255, 0, 255]);
}

#[test]
fn an_image_is_scaled_to_the_widget_rectangle() {
    // A scene authored for one panel has to render on another.
    let mut s = surf(10, 10);
    let mut table = ImageTable::new();
    table.push(Image::new(1, 1, alloc::vec![Color::rgb(0, 0, 255)]).unwrap());
    draw_kind(
        &mut s,
        &Kind::Image { image: 0 },
        Rect::new(0, 0, 6, 6),
        FULL,
        res(&table, &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 36);
}
