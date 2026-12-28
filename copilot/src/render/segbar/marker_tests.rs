// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the marker a segmented bar puts on its reading.

use super::segbar_tests::*;
use super::*;
use crate::MemorySurface;

const MARK: Color = Color::rgb(255, 255, 255);

/// A plain bank of eight, half lit, marked or not.
fn marked(s: &mut MemorySurface, cursor: Option<Color>, danger: f32) {
    // A redline at `danger`, or none at all when it is off the top of the
    // scale, which is how the thresholds always read.
    let band = [Zone {
        at: danger,
        color: DANGER,
        cursor: None,
        track: None,
    }];
    let zones: &[Zone] = if danger <= 1.0 { &band } else { &[] };
    seg_bar(
        s,
        FULL,
        FULL,
        0.5,
        1.0,
        8,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        zones,
        cursor,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
}

/// The colour of cell `i` of eight across a 64-pixel box.
fn cell(s: &MemorySurface, i: usize) -> [u8; 3] {
    px(s, i * 8 + 3, 32)
}

/// A bank of eight, reading at the middle, lighting `lights`.
fn block(s: &mut MemorySurface, lights: Lights) {
    seg_bar(
        s,
        FULL,
        FULL,
        0.5,
        1.0,
        8,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        Some(MARK),
        0,
        lights,
        false,
        &[],
        0,
        0,
        false,
    );
}

#[test]
fn lighting_all_of_them_leaves_no_cell_dark_behind_the_marker() {
    // The block the instrument really is: one reading is the height of
    // every column and the other says which column you are at, so the
    // cells past the marker are lit exactly like the ones before it.
    let mut s = surf();
    block(&mut s, Lights::All);
    assert_eq!(cell(&s, 3), bgr(MARK), "the marker is missing");
    assert_eq!(cell(&s, 1), bgr(LIT), "a cell before the marker went dark");
    assert_eq!(cell(&s, 6), bgr(LIT), "a cell past the marker stayed dark");
}

#[test]
fn lighting_one_of_them_leaves_only_the_marker() {
    // The bare moving line, with nothing lit behind it.
    let mut s = surf();
    block(&mut s, Lights::One);
    assert_eq!(cell(&s, 3), bgr(MARK));
    assert_eq!(cell(&s, 1), bgr(OFF), "a cell before the marker was lit");
    assert_eq!(cell(&s, 6), bgr(OFF), "a cell past the marker was lit");
}

#[test]
fn a_bar_still_fills_up_to_its_reading() {
    // The default, unchanged: this is the fuel gauge every scene has.
    let mut s = surf();
    block(&mut s, Lights::Bar);
    assert_eq!(cell(&s, 1), bgr(LIT));
    assert_eq!(cell(&s, 6), bgr(OFF));
}

#[test]
fn a_reading_of_nothing_marks_nothing_however_the_bank_lights() {
    // `lit - 1` is -1 here, and no cell may match it.
    for lights in [Lights::Bar, Lights::All, Lights::One] {
        let mut s = surf();
        seg_bar(
            &mut s,
            FULL,
            FULL,
            0.0,
            1.0,
            8,
            2,
            LIT,
            LIT,
            OFF,
            TrackShape::Lit,
            &[],
            Some(MARK),
            0,
            lights,
            false,
            &[],
            0,
            0,
            false,
        );
        for i in 0..8 {
            assert_ne!(cell(&s, i), bgr(MARK), "{lights:?} marked cell {i}");
        }
    }
}

#[test]
fn a_marked_bank_lights_the_cell_the_reading_stands_on_differently() {
    // The third state: unlit, lit, and *here*. On the instrument this
    // replicates, the body stands at one reading and a bright line runs
    // across it at the other.
    let mut s = surf();
    marked(&mut s, Some(MARK), 2.0);
    assert_eq!(cell(&s, 3), bgr(MARK), "the leading cell is not marked");
    assert_eq!(cell(&s, 2), bgr(LIT), "a cell behind it was marked too");
    assert_eq!(cell(&s, 4), bgr(OFF), "a cell past it was lit");
}

#[test]
fn an_unmarked_bank_is_lit_evenly() {
    // What every scene written before the marker existed draws.
    let mut s = surf();
    marked(&mut s, None, 2.0);
    assert_eq!(cell(&s, 3), bgr(LIT));
    assert_eq!(cell(&s, 2), bgr(LIT));
}

#[test]
fn a_marker_inside_a_band_takes_the_bands_own_marker_colour() {
    // The thing a band without one loses: a marker the same colour as the
    // band it is standing in is a marker nobody can see, and the redline
    // is exactly where knowing the reading matters most.
    let bright = Color::rgb(255, 170, 165);
    let mut s = surf();
    let band = [Zone {
        at: 0.25,
        color: DANGER,
        cursor: Some(bright),
        track: None,
    }];
    seg_bar(
        &mut s,
        FULL,
        FULL,
        0.5,
        1.0,
        8,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &band,
        Some(MARK),
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(cell(&s, 3), bgr(bright), "the marker lost its colour");
    assert_eq!(cell(&s, 2), bgr(DANGER), "a cell behind it changed");
}

#[test]
fn a_band_with_no_marker_colour_still_swallows_the_marker() {
    // What a band drew before this existed, and still the right answer
    // for a gauge that never asked for the distinction.
    let mut s = surf();
    let band = [Zone {
        at: 0.25,
        color: DANGER,
        cursor: None,
        track: None,
    }];
    seg_bar(
        &mut s,
        FULL,
        FULL,
        0.5,
        1.0,
        8,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &band,
        Some(MARK),
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(cell(&s, 3), bgr(DANGER));
}

#[test]
fn a_marker_outside_every_band_is_still_its_own_colour() {
    let mut s = surf();
    let band = [Zone {
        at: 0.9,
        color: DANGER,
        cursor: Some(Color::rgb(1, 2, 3)),
        track: None,
    }];
    seg_bar(
        &mut s,
        FULL,
        FULL,
        0.5,
        1.0,
        8,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &band,
        Some(MARK),
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(cell(&s, 3), bgr(MARK));
}

#[test]
fn a_marker_can_be_more_than_one_cell_wide() {
    // Counting back from the reading, so the mark's leading edge stays
    // where the reading is however wide it is made.
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        0.5,
        1.0,
        8,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        Some(MARK),
        3,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(cell(&s, 3), bgr(MARK), "the leading cell is not marked");
    assert_eq!(cell(&s, 1), bgr(MARK), "the mark is not three wide");
    assert_eq!(cell(&s, 0), bgr(LIT), "the mark is too wide");
}

#[test]
fn a_marker_wider_than_the_reading_stops_at_the_first_cell() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        0.25,
        1.0,
        8,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        Some(MARK),
        99,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(cell(&s, 0), bgr(MARK));
    assert_eq!(cell(&s, 1), bgr(MARK));
    assert_eq!(cell(&s, 2), bgr(OFF), "it marked past the reading");
}

#[test]
fn a_marker_does_not_cover_a_redline() {
    // A redline a marker could hide would be a redline that disappears at
    // exactly the revs it is there for.
    let mut s = surf();
    marked(&mut s, Some(MARK), 0.1);
    assert_eq!(cell(&s, 3), bgr(DANGER), "the marker covered the band");
}

#[test]
fn a_marker_does_not_break_a_ramp_on_the_cells_behind_it() {
    // The reason the marker is an option rather than a colour defaulting
    // to `fill`: on a ramped bank the leading cell's own colour is
    // neither end of the ramp, so "the same as fill" would repaint it.
    let ramped = |cursor: Option<Color>| {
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
            cursor,
            0,
            Lights::Bar,
            false,
            &[],
            0,
            0,
            false,
        );
        s
    };
    let (bare, marked) = (ramped(None), ramped(Some(MARK)));
    let last = cell(&bare, 7);
    assert!(last[0] > last[2], "the ramp did not reach its far colour");
    assert_eq!(
        cell(&marked, 7),
        bgr(MARK),
        "the leading cell is not marked"
    );
    for i in 0..7 {
        assert_eq!(cell(&marked, i), cell(&bare, i), "cell {i} lost its ramp");
    }
}

#[test]
fn an_empty_bank_has_nothing_to_mark() {
    // `lit - 1` underflows at zero if the marker is reached first.
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        0.0,
        1.0,
        8,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        Some(MARK),
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    for i in 0..8 {
        assert_eq!(cell(&s, i), bgr(OFF), "cell {i} lit on an empty bank");
    }
}
