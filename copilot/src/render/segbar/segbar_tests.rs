// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the segmented bar.

use super::*;
use crate::{MemorySurface, PixelFormat, Size};

pub(super) const FULL: Rect = Rect::new(0, 0, 64, 64);
pub(super) const LIT: Color = Color::rgb(0, 255, 0);
pub(super) const OFF: Color = Color::rgb(20, 20, 20);
pub(super) const WARN: Color = Color::rgb(255, 200, 0);
pub(super) const DANGER: Color = Color::rgb(255, 0, 0);

pub(super) fn surf() -> MemorySurface {
    MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888)
}

/// The (b, g, r) at a pixel.
pub(super) fn px(s: &MemorySurface, x: usize, y: usize) -> [u8; 3] {
    let o = y * s.stride() + x * 4;
    [s.pixels()[o], s.pixels()[o + 1], s.pixels()[o + 2]]
}

pub(super) fn bgr(c: Color) -> [u8; 3] {
    [c.b, c.g, c.r]
}

/// A plain horizontal bargraph with no colour bands.
pub(super) fn plain(s: &mut MemorySurface, value: f32, segments: u32, gap: u32) {
    // Thresholds above the top of the scale, not at it: a cell sitting
    // exactly on a threshold is in that band, so 1.0 would make the last
    // cell red on every gauge that never wanted a redline.
    seg_bar(
        s,
        FULL,
        FULL,
        value,
        1.0,
        segments,
        gap,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
}

#[test]
fn a_lit_bar_ramps_across_its_cells_when_given_a_second_colour() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        8,
        2,
        Color::rgb(255, 0, 0),
        Color::rgb(0, 0, 255),
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    let (first, last) = (px(&s, 1, 32), px(&s, 62, 32));
    assert!(first[2] > first[0], "the first cell is not the near colour");
    assert!(last[0] > last[2], "the last cell is not the far colour");
}

#[test]
fn a_cell_keeps_its_ramp_colour_as_the_reading_passes_it() {
    // The ramp is across the bank, not across the lit part of it. Were it
    // the latter, every lit cell would change colour on every reading --
    // wrong to look at, and the most expensive thing this widget could do.
    let mut low = surf();
    let mut high = surf();
    for (s, value) in [(&mut low, 0.5f32), (&mut high, 1.0)] {
        seg_bar(
            s,
            FULL,
            FULL,
            value,
            1.0,
            8,
            2,
            Color::rgb(255, 0, 0),
            Color::rgb(0, 0, 255),
            OFF,
            TrackShape::Lit,
            &[],
            None,
            0,
            Lights::Bar,
            false,
            &[],
            0,
            0,
            false,
        );
    }
    assert_eq!(px(&low, 1, 32), px(&high, 1, 32), "the first cell moved");
}

#[test]
fn a_redline_still_wins_over_the_ramp() {
    // The two ways of showing where on the scale a reading sits have to
    // compose: a gauge can ramp green to amber and still have a hard
    // redline at the top.
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        8,
        2,
        Color::rgb(255, 0, 0),
        Color::rgb(0, 0, 255),
        OFF,
        TrackShape::Lit,
        &[Zone {
            at: 0.9,
            color: DANGER,
            cursor: None,
            track: None,
        }],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(px(&s, 62, 32), bgr(DANGER), "the last cell lost its band");
}

/// The distinct colours found along the middle row, left to right.
pub(super) fn runs(s: &MemorySurface, y: usize) -> alloc::vec::Vec<[u8; 3]> {
    let mut out: alloc::vec::Vec<[u8; 3]> = alloc::vec::Vec::new();
    for x in 0..64 {
        let p = px(s, x, y);
        if out.last() != Some(&p) {
            out.push(p);
        }
    }
    out
}

#[test]
fn a_gap_leaves_dark_between_the_cells() {
    // The whole point: a segmented gauge is cells with air between them,
    // not a bar with lines drawn on it.
    let mut s = surf();
    plain(&mut s, 1.0, 4, 4);
    let seen = runs(&s, 32);
    assert!(
        seen.len() >= 7,
        "expected lit and dark alternating, got {seen:?}"
    );
    assert!(seen.contains(&[0, 0, 0]), "no gaps at all: {seen:?}");
}

#[test]
fn no_gap_still_draws_every_cell() {
    let mut s = surf();
    plain(&mut s, 1.0, 8, 0);
    for x in 0..64 {
        assert_eq!(px(&s, x, 32), bgr(LIT), "column {x} was not lit");
    }
}

#[test]
fn a_full_reading_lights_every_cell() {
    let mut s = surf();
    plain(&mut s, 1.0, 4, 2);
    assert!(!runs(&s, 32).contains(&bgr(OFF)), "something stayed unlit");
}

#[test]
fn an_empty_reading_lights_none_of_them() {
    let mut s = surf();
    plain(&mut s, 0.0, 4, 2);
    assert!(!runs(&s, 32).contains(&bgr(LIT)), "something lit at zero");
    assert!(runs(&s, 32).contains(&bgr(OFF)), "the track went missing");
}

#[test]
fn a_reading_just_off_the_stop_lights_one_cell() {
    // Ceiling, not rounding: a gauge barely off zero that reads as empty
    // is worse than one that overstates by a cell.
    let mut s = surf();
    plain(&mut s, 0.01, 10, 1);
    assert_eq!(px(&s, 1, 32), bgr(LIT), "the first cell stayed dark");
    assert_eq!(px(&s, 60, 32), bgr(OFF), "a later cell lit at 0.01");
}

#[test]
fn half_a_reading_lights_half_the_cells() {
    let mut s = surf();
    plain(&mut s, 0.5, 10, 1);
    assert_eq!(px(&s, 1, 32), bgr(LIT), "the first cell");
    assert_eq!(px(&s, 30, 32), bgr(LIT), "the middle cell");
    assert_eq!(px(&s, 40, 32), bgr(OFF), "past halfway should be dark");
}

#[test]
fn the_cells_light_from_the_left() {
    let mut s = surf();
    plain(&mut s, 0.3, 10, 1);
    let first = px(&s, 1, 32);
    let last = px(&s, 62, 32);
    assert_eq!(first, bgr(LIT));
    assert_eq!(last, bgr(OFF));
}

#[test]
fn a_vertical_bargraph_stacks_from_the_bottom() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        0.3,
        1.0,
        10,
        1,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        true,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(px(&s, 32, 62), bgr(LIT), "the bottom cell should be lit");
    assert_eq!(px(&s, 32, 1), bgr(OFF), "the top cell should not be");
}

#[test]
fn a_vertical_bargraph_fills_the_width() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        4,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        true,
        &[],
        0,
        0,
        false,
    );
    for x in 0..64 {
        assert_eq!(px(&s, x, 62), bgr(LIT), "column {x} of the bottom cell");
    }
}

#[test]
fn a_cell_takes_its_band_from_where_it_sits() {
    // A red cell is red whenever it is lit, which is what makes a redline
    // a redline rather than a colour the whole gauge turns.
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        10,
        1,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 0.7,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 0.9,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(px(&s, 1, 32), bgr(LIT), "the first cell should be normal");
    // Ten cells and nine gaps in 64: cells are 5.5 wide, and the eighth
    // runs from 45.5 to 51.
    assert_eq!(px(&s, 48, 32), bgr(WARN), "the eighth cell should warn");
    assert_eq!(
        px(&s, 62, 32),
        bgr(DANGER),
        "the last cell should be danger"
    );
}

#[test]
fn the_bands_do_not_move_with_the_reading() {
    let mut low = surf();
    let mut high = surf();
    seg_bar(
        &mut low,
        FULL,
        FULL,
        0.5,
        1.0,
        10,
        1,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 0.7,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 0.9,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    seg_bar(
        &mut high,
        FULL,
        FULL,
        1.0,
        1.0,
        10,
        1,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 0.7,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 0.9,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    // The cells lit in both readings must be the same colour in both.
    for x in [1, 10, 20, 30] {
        assert_eq!(
            px(&low, x, 32),
            px(&high, x, 32),
            "column {x} changed colour with the reading"
        );
    }
}
