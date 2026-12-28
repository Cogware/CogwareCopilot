// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the unlit part of a cell and the dashes it snaps to.

use super::segbar_tests::*;

/// A reach snapped on a bank whose box is exactly `divs` dashes of `dpitch`
/// with `dg` between them, or undivided when `divided` is false.
fn snapped(reach: f32, divided: bool, divs: i32, dpitch: f32, dg: f32) -> f32 {
    let across = dpitch * divs as f32 + dg * (divs - 1) as f32;
    let divisions = if divided { divs as u32 } else { 0 };
    Bank::new(
        Rect::new(0, 0, 8, across as u32),
        1,
        0,
        divisions,
        dg as u32,
        false,
    )
    .expect("a one-cell bank lays out")
    .snapped(&[], reach)
}
use super::*;
use crate::MemorySurface;

/// A profiled bank, half lit, whose unlit cells paint `shape`.
fn profiled(s: &mut MemorySurface, shape: TrackShape) {
    // A curve rising from a tenth of the box: at the low end an unlit cell
    // that follows it is a few pixels tall, which is the complaint this
    // field answers.
    seg_bar(
        s,
        FULL,
        FULL,
        0.5,
        0.5,
        4,
        2,
        LIT,
        LIT,
        OFF,
        shape,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[0.1, 0.4, 0.7, 1.0],
        0,
        0,
        false,
    );
}

/// How many rows of column `x` are the track colour.
fn track_rows(s: &MemorySurface, x: usize) -> usize {
    (0..64).filter(|&y| px(s, x, y) == bgr(OFF)).count()
}

/// A bar of four dashes across a 64-pixel box, with no gaps: dash edges
/// land on 16, 32, 48 and 64, and each lights once half covered.
fn dashed(s: &mut MemorySurface, height: f32) {
    seg_bar(
        s,
        FULL,
        FULL,
        1.0,
        height,
        4,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Box,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        4,
        0,
        false,
    );
}

/// Rows of column `x` painted in the fill colour.
fn lit_rows(s: &MemorySurface, x: usize) -> usize {
    (0..64).filter(|&y| px(s, x, y) == bgr(LIT)).count()
}

#[test]
fn a_reading_inside_a_dash_does_not_light_part_of_it() {
    // The artefact this guards: a dash cut across its middle is a segment
    // no instrument can show, and a row of them reads as a mask laid over
    // a smooth bar rather than as a bank of segments lighting up. Both
    // readings fall inside the second dash, so both draw one dash.
    let (mut a, mut b) = (surf(), surf());
    dashed(&mut a, 0.30);
    dashed(&mut b, 0.35);
    assert_eq!(lit_rows(&a, 1), 16, "the fill did not land on a dash edge");
    assert_eq!(lit_rows(&a, 1), lit_rows(&b, 1), "the fill crept up a dash");
}

#[test]
fn a_dash_lights_once_the_reading_is_half_way_up_it() {
    // Half rather than all of it, so the bank reads where the needle is
    // rather than always a dash short of it.
    let (mut under, mut over) = (surf(), surf());
    dashed(&mut under, 0.36);
    dashed(&mut over, 0.40);
    assert_eq!(lit_rows(&under, 1), 16);
    assert_eq!(lit_rows(&over, 1), 32, "the second dash did not light");
}

#[test]
fn an_undivided_cell_has_nothing_to_snap_to() {
    // Snapping is a property of dashes; a solid cell follows the reading
    // exactly.
    assert_eq!(snapped(19.2, false, 4, 16.0, 0.0), 19.2);
}

#[test]
fn a_reading_short_of_half_the_first_dash_lights_none_of_it() {
    assert_eq!(snapped(7.0, true, 4, 16.0, 0.0), 0.0);
    assert_eq!(snapped(9.0, true, 4, 16.0, 0.0), 16.0);
}

#[test]
fn a_reading_past_the_last_dash_stops_at_it() {
    // Nothing beyond the last dash to light, and a reach that overshot
    // would paint into the gap the divisions cut.
    assert_eq!(snapped(999.0, true, 4, 16.0, 0.0), 64.0);
}

#[test]
fn a_lit_cell_that_does_not_fill_its_envelope_shows_the_rest_unlit() {
    // With a second axis a lit column stops part way up. Left unpainted
    // above that, it reads as a short column rather than as a full one
    // part lit, and the bank looks like it is drawing cells as the reading
    // reaches them.
    let mut s = surf();
    profiled(&mut s, TrackShape::Envelope);
    // Cell 0's envelope is a tenth of the box and it stands half way up
    // it, so there is track above the fill and inside the envelope.
    let lit_rows = (0..64).filter(|&y| px(&s, 1, y) == bgr(LIT)).count();
    let track_rows = (0..64).filter(|&y| px(&s, 1, y) == bgr(OFF)).count();
    assert!(lit_rows > 0, "the cell is not lit at all");
    assert!(
        track_rows > 0,
        "a part-full lit cell drew nothing above its reading"
    );
}

#[test]
fn the_unlit_remainder_sits_above_the_lit_part_not_below_it() {
    // A bargraph is read from its base: the fill grows from the bottom
    // and the remainder is what is left at the top.
    let mut s = surf();
    profiled(&mut s, TrackShape::Envelope);
    let lowest_lit = (0..64).filter(|&y| px(&s, 1, y) == bgr(LIT)).max();
    let highest_track = (0..64).filter(|&y| px(&s, 1, y) == bgr(OFF)).min();
    let (Some(lit), Some(track)) = (lowest_lit, highest_track) else {
        panic!("expected both a lit part and a remainder");
    };
    assert!(track < lit, "the remainder is below the fill");
}

#[test]
fn a_full_height_reading_leaves_no_remainder() {
    // At full the fill reaches the envelope, so there is nothing above it
    // and the cell is solid -- which is what a bank with no second axis
    // draws, and what every scene written before this did.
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
        TrackShape::Envelope,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[0.1, 0.4, 0.7, 1.0],
        0,
        0,
        false,
    );
    let track_rows = (0..64).filter(|&y| px(&s, 1, y) == bgr(OFF)).count();
    assert_eq!(track_rows, 0, "a full cell drew a remainder anyway");
}

#[test]
fn an_unlit_cell_follows_the_lit_shape_by_default() {
    // The compatibility promise: every scene written before the field
    // existed keeps the pixels it had. The third cell's envelope is 0.7
    // of the box and it stands half way up that, so 22 of 64 rows.
    let mut s = surf();
    profiled(&mut s, TrackShape::Lit);
    assert_eq!(track_rows(&s, 36), 22);
}

#[test]
fn an_envelope_track_shows_the_shape_the_bank_fills_into() {
    // The same cell, no longer cut down by `height`: the whole 0.7 of the
    // box the profile gives it, so the curve it is climbing is visible.
    let mut s = surf();
    profiled(&mut s, TrackShape::Envelope);
    assert_eq!(track_rows(&s, 36), 45);
}

#[test]
fn a_box_track_fills_the_whole_cell_whatever_the_curve_says() {
    // The row of empty boxes: neither the profile nor the height cuts it,
    // so a steep curve's low cells still read as boxes.
    let mut s = surf();
    profiled(&mut s, TrackShape::Box);
    assert_eq!(track_rows(&s, 36), 64);
}

#[test]
fn the_track_shape_leaves_the_lit_cells_alone() {
    // It says what an *unlit* cell paints. A lit one is still the
    // envelope cut by the height, whichever shape the track takes.
    let mut boxed = surf();
    let mut plain = surf();
    profiled(&mut boxed, TrackShape::Box);
    profiled(&mut plain, TrackShape::Lit);
    let lit_rows = |s: &MemorySurface| (0..64).filter(|&y| px(s, 1, y) == bgr(LIT)).count();
    assert_eq!(lit_rows(&boxed), lit_rows(&plain), "a lit cell changed");
}
