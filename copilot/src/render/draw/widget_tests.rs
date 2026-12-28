// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the ring gauge and the banded bar, and fixtures the other widget tests share.

use super::*;
use crate::asset::{AnimTable, ImageTable};
use crate::font::{Font, default_font};
use crate::widget::{Kind, Lights};
use crate::{Color, MemorySurface, PixelFormat, Rect, Size};

pub(crate) fn surf64() -> MemorySurface {
    MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888)
}

pub(crate) fn lit64(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    s.pixels()[o..o + 4] != [0, 0, 0, 0]
}

pub(crate) fn count64(s: &MemorySurface) -> usize {
    (0..64)
        .flat_map(|y| (0..64).map(move |x| (x, y)))
        .filter(|&(x, y)| lit64(s, x, y))
        .count()
}

pub(crate) fn draw64(s: &mut MemorySurface, k: &crate::widget::Kind, at: Rect) {
    let (i, a, f) = (
        crate::asset::ImageTable::new(),
        crate::asset::AnimTable::new(),
        crate::font::default_font(),
    );
    draw_kind(
        s,
        k,
        at,
        Rect::new(0, 0, 64, 64),
        Resources {
            images: &i,
            anims: &a,
            font: &f,
            menus: &[],
            fonts: &[],
        },
        false,
    );
}

pub(super) fn font() -> Font<'static> {
    default_font()
}

pub(super) fn res<'a>(i: &'a ImageTable, a: &'a AnimTable, f: &'a Font<'a>) -> Resources<'a> {
    Resources {
        images: i,
        anims: a,
        font: f,
        menus: &[],
        fonts: &[],
    }
}

pub(super) fn surf(w: u32, h: u32) -> MemorySurface {
    MemorySurface::new(Size { w, h }, PixelFormat::Bgrx8888)
}

pub(super) fn px(s: &MemorySurface, x: usize, y: usize) -> [u8; 4] {
    let o = y * s.stride() + x * 4;
    s.pixels()[o..o + 4].try_into().unwrap()
}

pub(super) fn lit(s: &MemorySurface, x: usize, y: usize) -> bool {
    px(s, x, y) != [0, 0, 0, 0]
}

pub(super) fn count(s: &MemorySurface, w: usize, h: usize) -> usize {
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| lit(s, x, y))
        .count()
}

pub(super) fn draw(s: &mut MemorySurface, k: &Kind, at: Rect) {
    let (i, a, f) = (ImageTable::new(), AnimTable::new(), font());
    draw_kind(s, k, at, Rect::new(0, 0, 64, 64), res(&i, &a, &f), false);
}

/// A segmented ring filling `value`, marked or not.
pub(super) fn ring(
    s: &mut MemorySurface,
    value: f32,
    segments: u32,
    cursor: Option<Color>,
    lights: crate::widget::Lights,
) {
    draw64(
        s,
        &Kind::Arc {
            start: 0,
            end: 360,
            value,
            thickness: 10,
            fill: Color::WHITE,
            track: Color::rgb(0, 0, 255),
            zones: alloc::vec::Vec::new(),
            segments,
            gap: 6,
            cursor,
            cursor_size: 0,
            lights,
        },
        Rect::new(0, 0, 60, 60),
    );
}

/// A smooth ring, marked or not.
pub(super) fn smooth(s: &mut MemorySurface, cursor: Option<Color>, cursor_size: u32) {
    draw64(
        s,
        &Kind::Arc {
            start: 225,
            end: 495,
            value: 0.5,
            thickness: 8,
            fill: Color::rgb(60, 60, 60),
            track: Color::rgb(20, 20, 20),
            zones: alloc::vec::Vec::new(),
            segments: 0,
            gap: 0,
            cursor,
            cursor_size,
            lights: crate::widget::Lights::Bar,
        },
        Rect::new(0, 0, 64, 64),
    );
}

/// Pixels of `want` anywhere on a 64-square surface.
pub(super) fn pixels_of(s: &MemorySurface, want: [u8; 3]) -> usize {
    (0..64)
        .flat_map(|y| (0..64).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let o = y * s.stride() + x * 4;
            s.pixels()[o..o + 3] == want
        })
        .count()
}

/// The five bands of an oil pressure gauge.
pub(super) fn five() -> alloc::vec::Vec<crate::widget::Zone> {
    use crate::widget::Zone;
    alloc::vec![
        Zone {
            at: 0.00,
            color: Color::rgb(255, 0, 0),
            cursor: None,
            track: None,
        },
        Zone {
            at: 0.15,
            color: Color::rgb(255, 255, 0),
            cursor: None,
            track: None,
        },
        Zone {
            at: 0.30,
            color: Color::rgb(0, 255, 0),
            cursor: None,
            track: None,
        },
        Zone {
            at: 0.80,
            color: Color::rgb(255, 255, 0),
            cursor: None,
            track: None,
        },
        Zone {
            at: 0.92,
            color: Color::rgb(255, 0, 0),
            cursor: None,
            track: None,
        },
    ]
}

pub(super) fn banded_bar(s: &mut MemorySurface, value: f32) {
    draw64(
        s,
        &Kind::Bar {
            value,
            fill: Color::rgb(10, 10, 10),
            track: Color::TRANSPARENT,
            zones: five(),
            vertical: false,
        },
        Rect::new(0, 0, 64, 64),
    );
}

#[test]
fn a_bar_paints_every_band_the_reading_has_passed() {
    // The whole point of a list: a reading up in the top caution band has
    // four bands behind it, and all four are on the glass.
    let mut s = surf64();
    banded_bar(&mut s, 0.85);
    // Sixty-four columns, so the bands change at 9.6, 19.2 and 51.2 and the
    // reading stops at 54.4: one column well inside each.
    let at = |x: usize| {
        let o = 32 * s.stride() + x * 4;
        [s.pixels()[o], s.pixels()[o + 1], s.pixels()[o + 2]]
    };
    assert_eq!(at(5), [0, 0, 255], "the low danger band");
    assert_eq!(at(15), [0, 255, 255], "the low caution band");
    assert_eq!(at(35), [0, 255, 0], "the normal band");
    assert_eq!(at(53), [0, 255, 255], "the high caution band");
}

#[test]
fn a_bar_paints_no_band_the_reading_has_not_reached() {
    // The top danger band starts at 0.92 and the reading is below it.
    let mut s = surf64();
    banded_bar(&mut s, 0.85);
    // 0.85 of 64 columns is 54.4, so nothing from column 55 on is lit.
    for x in 55..64 {
        assert!(!lit64(&s, x, 32), "the bar painted past its reading at {x}");
    }
    // The low danger band ends at 9.6 columns; any more red is the top one.
    let red = pixels_of(&s, [0, 0, 255]);
    assert!(red == 9 * 64 || red == 10 * 64, "{red} red pixels");
}

#[test]
fn the_bands_of_a_bar_leave_no_gap_between_them() {
    // Each band ends where the next begins, so every column short of the
    // reading at 54.4 is some band's.
    let mut s = surf64();
    banded_bar(&mut s, 0.85);
    for x in 0..54 {
        assert!(
            lit64(&s, x, 32),
            "column {x} is inside the reading and unlit"
        );
    }
}

#[test]
fn a_bar_with_no_bands_is_one_colour() {
    // What every scene drew before zones existed.
    let mut s = surf64();
    draw64(
        &mut s,
        &Kind::Bar {
            value: 1.0,
            fill: Color::rgb(0, 255, 0),
            track: Color::TRANSPARENT,
            zones: alloc::vec::Vec::new(),
            vertical: false,
        },
        Rect::new(0, 0, 64, 64),
    );
    assert_eq!(pixels_of(&s, [0, 255, 0]), 64 * 64, "the plain bar changed");
}

#[test]
fn a_dial_bands_its_sweep_the_same_way_a_bar_bands_its_length() {
    let mut s = surf64();
    draw64(
        &mut s,
        &Kind::Arc {
            start: 225,
            end: 495,
            value: 0.85,
            thickness: 10,
            fill: Color::rgb(10, 10, 10),
            track: Color::TRANSPARENT,
            zones: five(),
            segments: 0,
            gap: 0,
            cursor: None,
            cursor_size: 0,
            lights: crate::widget::Lights::Bar,
        },
        Rect::new(0, 0, 64, 64),
    );
    assert!(pixels_of(&s, [0, 0, 255]) > 0, "the low danger band");
    assert!(pixels_of(&s, [0, 255, 0]) > 0, "the normal band");
    assert!(pixels_of(&s, [0, 255, 255]) > 0, "a caution band");
}

#[test]
fn a_smooth_ring_takes_a_cursor_too() {
    // A dial left at the default `segments: 0` -- which is most of them --
    // must show its cursor as well as a segmented one does.
    let mark = Color::rgb(0, 255, 75);
    let mut s = surf64();
    smooth(&mut s, Some(mark), 0);
    assert!(
        pixels_of(&s, [75, 255, 0]) > 0,
        "a smooth ring ignored its cursor"
    );
}

#[test]
fn a_smooth_ring_with_no_cursor_is_unchanged() {
    let mut s = surf64();
    smooth(&mut s, None, 0);
    assert_eq!(pixels_of(&s, [75, 255, 0]), 0);
}

#[test]
fn a_bigger_cursor_covers_more_of_the_ring() {
    let mark = Color::rgb(0, 255, 75);
    let (mut small, mut big) = (surf64(), surf64());
    smooth(&mut small, Some(mark), 0);
    smooth(&mut big, Some(mark), 40);
    assert!(
        pixels_of(&big, [75, 255, 0]) > pixels_of(&small, [75, 255, 0]),
        "the size was ignored"
    );
}

#[test]
fn a_cursor_at_the_start_of_the_sweep_stays_on_the_dial() {
    // At a reading of zero the mark would reach back past the beginning
    // of the sweep; it has to be clipped to it rather than wrap round to
    // the far end of the dial.
    let mark = Color::rgb(0, 255, 75);
    let mut s = surf64();
    draw64(
        &mut s,
        &Kind::Arc {
            start: 225,
            end: 495,
            value: 0.0,
            thickness: 8,
            fill: Color::rgb(60, 60, 60),
            track: Color::rgb(20, 20, 20),
            zones: alloc::vec::Vec::new(),
            segments: 0,
            gap: 0,
            cursor: Some(mark),
            cursor_size: 60,
            lights: crate::widget::Lights::Bar,
        },
        Rect::new(0, 0, 64, 64),
    );
    // Nothing to mark yet, so nothing is marked -- and nothing is drawn
    // at the other end of the sweep either.
    assert_eq!(pixels_of(&s, [75, 255, 0]), 0, "the mark wrapped round");
}

#[test]
fn clipping_a_segmented_ring_paints_what_the_whole_one_would() {
    // Every segment is now rasterised against its own wedge rather than
    // against the whole damaged box, because scanning the full box once
    // per segment made a thirty-segment dial cost thirty times what it
    // needed to. That is only a saving if it is invisible: inside any
    // clip, the picture has to be the one the unclipped draw would have
    // left, so this paints both and compares every pixel.
    let full = {
        let mut s = surf64();
        ring(&mut s, 0.62, 30, Some(Color::rgb(255, 0, 0)), Lights::Bar);
        s
    };
    // A band across the middle, and a corner the ring barely reaches.
    for clip in [Rect::new(0, 26, 64, 12), Rect::new(4, 4, 20, 20)] {
        let mut part = surf64();
        let (i, a, f) = (
            crate::asset::ImageTable::new(),
            crate::asset::AnimTable::new(),
            crate::font::default_font(),
        );
        draw_kind(
            &mut part,
            &Kind::Arc {
                start: 0,
                end: 360,
                value: 0.62,
                thickness: 10,
                fill: Color::WHITE,
                track: Color::rgb(0, 0, 255),
                zones: alloc::vec::Vec::new(),
                segments: 30,
                gap: 6,
                cursor: Some(Color::rgb(255, 0, 0)),
                cursor_size: 0,
                lights: Lights::Bar,
            },
            Rect::new(0, 0, 60, 60),
            clip,
            Resources {
                images: &i,
                anims: &a,
                font: &f,
                menus: &[],
                fonts: &[],
            },
            // The same flag `draw64` uses for `full`, or the comparison
            // is between antialiasing and not, which is not what this is
            // checking.
            false,
        );
        for y in clip.top()..clip.bottom() {
            for x in clip.left()..clip.right() {
                let (px, py) = (x as usize, y as usize);
                let o = py * part.stride() + px * 4;
                assert_eq!(
                    part.pixels()[o..o + 4],
                    full.pixels()[o..o + 4],
                    "{x},{y} differs inside {clip:?}"
                );
            }
        }
    }
}

#[test]
fn a_segmented_ring_still_paints_every_pixel_it_used_to() {
    // Each segment is rasterised against its own wedge rather than the
    // whole clip, which is thirty times less work and has to be exactly
    // as many pixels. A bound drawn a shade too tight would lose the
    // outer rim of every segment -- a loss that reads as a dial gone dim
    // rather than as an obvious fault, so it is pinned by count here
    // instead of being left to the eye.
    let mut s = surf64();
    ring(&mut s, 0.62, 30, Some(Color::rgb(255, 0, 0)), Lights::Bar);
    assert_eq!(count64(&s), 789, "the segmented ring changed shape");
}

#[test]
fn a_segmented_ring_leaves_gaps_a_smooth_one_does_not() {
    // The point of the segments: a solid arc says "about this much", a
    // ring of them says "this many", and the gaps are what makes them
    // countable.
    let (mut smooth, mut cut) = (surf64(), surf64());
    ring(&mut smooth, 1.0, 0, None, crate::widget::Lights::Bar);
    ring(&mut cut, 1.0, 12, None, crate::widget::Lights::Bar);
    assert!(
        count64(&cut) < count64(&smooth),
        "the segmented ring painted as much as the smooth one"
    );
}

#[test]
fn a_smooth_ring_is_what_it_always_was() {
    // `segments: 0` is the default, and every scene written before this
    // existed has it.
    let mut s = surf64();
    ring(&mut s, 0.5, 0, None, crate::widget::Lights::Bar);
    let (fill, track) = (pixels_of(&s, [255, 255, 255]), pixels_of(&s, [255, 0, 0]));
    assert!(fill > 100, "the smooth ring stopped drawing: {fill}");
    // Half a turn each, so the two halves cover about the same.
    assert!(
        fill.abs_diff(track) < fill / 5,
        "fill {fill} against track {track}"
    );
}

#[test]
fn a_marked_ring_paints_a_colour_neither_fill_nor_track_is() {
    // The dial's third state, the same one a bank has.
    let mark = Color::rgb(255, 0, 0);
    let mut s = surf64();
    ring(&mut s, 0.5, 8, Some(mark), crate::widget::Lights::Bar);
    assert!(
        pixels_of(&s, [0, 0, 255]) > 0,
        "the marked segment was not drawn"
    );
    let mut plain = surf64();
    ring(&mut plain, 0.5, 8, None, crate::widget::Lights::Bar);
    assert_eq!(pixels_of(&plain, [0, 0, 255]), 0, "a mark nobody asked for");
}

#[test]
fn a_ring_whose_gaps_eat_its_sweep_draws_nothing_rather_than_wrapping() {
    // Twelve segments of six degrees of gap is seventy-two degrees, and a
    // ninety-degree sweep has only eighteen left to share between them.
    // Asking for more gap than sweep must not come back inside out.
    let mut s = surf64();
    draw64(
        &mut s,
        &Kind::Arc {
            start: 0,
            end: 20,
            value: 1.0,
            thickness: 10,
            fill: Color::WHITE,
            track: Color::rgb(0, 0, 255),
            zones: alloc::vec::Vec::new(),
            segments: 12,
            gap: 30,
            cursor: None,
            cursor_size: 0,
            lights: crate::widget::Lights::Bar,
        },
        Rect::new(0, 0, 60, 60),
    );
    assert_eq!(count64(&s), 0, "a sweep eaten by its gaps drew anyway");
}
