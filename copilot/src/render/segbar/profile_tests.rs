// SPDX-License-Identifier: GPL-3.0-only
//! Tests for a profiled bank and its second axis.

use super::segbar_tests::*;
use super::*;
use crate::MemorySurface;

#[test]
fn a_profile_cuts_each_cell_to_its_own_height() {
    // The instrument being replicated: cells cut to a power curve printed
    // on the lens, so the lit ones trace the engine rather than forming a
    // level block.
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        4,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[0.25, 0.5, 0.75, 1.0],
        0,
        0,
        false,
    );
    // Each cell is sixteen wide; sample the middle of each.
    assert!(
        px(&s, 8, 62) == bgr(LIT),
        "the first cell should reach the floor"
    );
    assert!(
        px(&s, 8, 40) == [0, 0, 0],
        "and stop a quarter of the way up"
    );
    assert!(
        px(&s, 56, 2) == bgr(LIT),
        "the last cell should reach the top"
    );
}

#[test]
fn a_profile_cuts_from_the_bottom_up() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        2,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[0.5, 0.5],
        0,
        0,
        false,
    );
    assert_eq!(px(&s, 16, 63), bgr(LIT), "the base should be painted");
    assert_eq!(px(&s, 16, 0), [0, 0, 0], "the top should not be");
}

#[test]
fn an_empty_profile_is_a_plain_bargraph() {
    // No profile is every cell at full height, which is what a profile of
    // ones says outright.
    let mut a = surf();
    let mut b = surf();
    plain(&mut a, 0.6, 8, 2);
    seg_bar(
        &mut b,
        FULL,
        FULL,
        0.6,
        1.0,
        8,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[1.0; 8],
        0,
        0,
        false,
    );
    assert_eq!(a.pixels(), b.pixels());
    assert_eq!(
        px(&a, 1, 0),
        bgr(LIT),
        "the first cell stops short of the top"
    );
    assert_eq!(
        px(&a, 62, 0),
        bgr(OFF),
        "the last cell stops short of the top"
    );
}

#[test]
fn a_short_profile_holds_its_last_value() {
    // An unfinished profile is not a request for a gauge that stops.
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        4,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[1.0, 1.0],
        0,
        0,
        false,
    );
    assert_eq!(px(&s, 56, 2), bgr(LIT), "the last cell collapsed");
}

#[test]
fn a_profile_of_zero_draws_that_cell_as_nothing() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        2,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[0.0, 1.0],
        0,
        0,
        false,
    );
    assert_eq!(px(&s, 16, 63), [0, 0, 0], "a zero cell painted anyway");
    assert_eq!(px(&s, 48, 63), bgr(LIT), "the full cell went missing");
}

#[test]
fn a_wild_profile_value_is_clamped() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        3,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[-4.0, 9.0, f32::NAN],
        0,
        0,
        false,
    );
    // Three cells of 21 pixels: below zero is no cell, past one is all of it.
    assert_eq!(px(&s, 10, 63), [0, 0, 0], "minus four drew a cell");
    assert_eq!(px(&s, 31, 0), bgr(LIT), "nine did not reach the top");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                px(&s, x, y) == [0, 0, 0] || px(&s, x, y) == bgr(LIT),
                "({x}, {y}) is some third colour"
            );
        }
    }
}

#[test]
fn a_profiled_vertical_bargraph_cuts_its_width() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        2,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        true,
        &[0.5, 1.0],
        0,
        0,
        false,
    );
    assert_eq!(px(&s, 1, 48), bgr(LIT), "the bottom cell should start left");
    assert_eq!(px(&s, 62, 48), [0, 0, 0], "and stop halfway across");
    assert_eq!(px(&s, 62, 16), bgr(LIT), "the top cell should span it all");
}

/// How many pixels of the box are the lit colour.
fn lit_pixels(s: &MemorySurface) -> usize {
    (0..64)
        .flat_map(|y| (0..64).map(move |x| (x, y)))
        .filter(|&(x, y)| px(s, x, y) == bgr(LIT))
        .count()
}

/// Lit pixels for a full bank at `height`, with `profile` as its envelope.
fn bank(height: f32, profile: &[f32]) -> usize {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        height,
        4,
        2,
        LIT,
        LIT,
        Color::TRANSPARENT,
        TrackShape::Lit,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        profile,
        0,
        1,
        false,
    );
    lit_pixels(&s)
}

#[test]
fn the_second_axis_scales_how_tall_the_lit_cells_stand() {
    // The reading along the scale says how many columns light; this says
    // how far up they reach. Both full is the whole envelope.
    let full = bank(1.0, &[]);
    let half = bank(0.5, &[]);
    let none = bank(0.0, &[]);
    assert!(full > 0, "a full bank drew nothing");
    assert!(
        (half as f32 / full as f32 - 0.5).abs() < 0.06,
        "half height should be about half the ink: {half} of {full}"
    );
    assert_eq!(none, 0, "no height is no bank");
}

#[test]
fn the_envelope_and_the_second_axis_multiply() {
    // A profile is the shape printed on the lens; the axis is how far up
    // it the reading stands. Half of a half-height envelope is a quarter.
    let flat = bank(1.0, &[]);
    let enveloped = bank(1.0, &[0.5]);
    let both = bank(0.5, &[0.5]);
    assert!(
        (enveloped as f32 / flat as f32 - 0.5).abs() < 0.06,
        "{enveloped} of {flat}"
    );
    assert!(
        (both as f32 / flat as f32 - 0.25).abs() < 0.06,
        "{both} of {flat}"
    );
}

#[test]
fn a_bank_at_full_height_draws_what_it_always_did() {
    // The default, and the reason every scene written before the axis
    // existed renders unchanged: a lit cell is lit from floor to ceiling.
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        0.75,
        1.0,
        8,
        2,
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
        1,
        false,
    );
    for x in 0..64 {
        let lit = (0..64).filter(|&y| px(&s, x, y) == bgr(LIT)).count();
        assert!(lit == 0 || lit == 64, "column {x} is lit for {lit} rows");
    }
    // Six of the eight cells, each a little over six pixels wide.
    assert_eq!(px(&s, 43, 32), bgr(LIT), "the sixth cell is dark");
    assert_eq!(px(&s, 52, 32), bgr(OFF), "the seventh cell is lit");
}

#[test]
fn a_second_axis_of_nan_reads_empty_rather_than_drawing_off_the_box() {
    assert_eq!(bank(f32::NAN, &[]), 0);
    // And out of range is clamped, not extrapolated past the envelope.
    assert_eq!(bank(4.0, &[]), bank(1.0, &[]));
}
