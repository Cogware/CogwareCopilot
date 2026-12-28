// SPDX-License-Identifier: GPL-3.0-only
//! Tests for cells cut into dashes across their width.

use super::segbar_tests::*;
use super::*;
use crate::MemorySurface;

/// One horizontal bargraph, fully lit, cut into `divisions` bands.
fn banded(divisions: u32, div_gap: u32) -> MemorySurface {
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
        &[],
        divisions,
        div_gap,
        false,
    );
    s
}

/// Which rows of a column have ink.
fn rows_lit(s: &MemorySurface, x: usize) -> alloc::vec::Vec<usize> {
    (0..64).filter(|&y| px(s, x, y) != [0, 0, 0]).collect()
}

#[test]
fn no_divisions_leaves_a_cell_solid() {
    let s = banded(0, 2);
    assert_eq!(rows_lit(&s, 16).len(), 64, "the column was broken up");
}

#[test]
fn divisions_cut_a_cell_into_dashes() {
    let s = banded(8, 2);
    let lit = rows_lit(&s, 16);
    assert!(lit.len() < 64, "the column stayed solid");
    assert!(!lit.is_empty(), "the column went dark");
    // Eight bands means seven gaps, so the lit rows come in eight runs.
    let runs = lit.windows(2).filter(|w| w[1] != w[0] + 1).count() + 1;
    assert_eq!(runs, 8, "expected eight dashes, got {runs}: {lit:?}");
}

#[test]
fn the_dashes_line_up_across_the_bank() {
    // The point of measuring the bands on the widget rather than the cell:
    // a common grid is what makes it one display instead of a row of
    // unrelated gauges.
    let s = banded(8, 2);
    assert_eq!(
        rows_lit(&s, 8),
        rows_lit(&s, 48),
        "two columns disagreed about where the dashes sit"
    );
}

#[test]
fn a_wider_division_gap_leaves_less_ink() {
    assert!(rows_lit(&banded(8, 4), 16).len() < rows_lit(&banded(8, 1), 16).len());
}

#[test]
fn the_dashes_reach_both_ends_of_the_column() {
    // The gap belongs between dashes, never against the outside, or the
    // bank looks inset from its own box.
    let s = banded(8, 2);
    let lit = rows_lit(&s, 16);
    assert_eq!(lit.first(), Some(&0), "nothing at the top");
    assert_eq!(lit.last(), Some(&63), "nothing at the bottom");
}

#[test]
fn a_profiled_cell_only_shows_the_dashes_it_reaches() {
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
        &[0.25, 1.0],
        8,
        2,
        false,
    );
    let short = rows_lit(&s, 8);
    let tall = rows_lit(&s, 48);
    assert!(short.len() < tall.len(), "the profile did not shorten it");
    assert_eq!(short.last(), Some(&63), "the short column left the floor");
    // Whatever rows it does light must be rows the tall one lights too:
    // the grid is shared, so a short column is a subset of a long one.
    assert!(
        short.iter().all(|r| tall.contains(r)),
        "the short column lit rows off the grid"
    );
}

#[test]
fn a_vertical_bargraph_cuts_its_cells_across_the_width() {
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
        &[],
        8,
        2,
        false,
    );
    let cols: alloc::vec::Vec<usize> = (0..64).filter(|&x| px(&s, x, 60) != [0, 0, 0]).collect();
    assert!(cols.len() < 64, "the row stayed solid");
    let runs = cols.windows(2).filter(|w| w[1] != w[0] + 1).count() + 1;
    assert_eq!(runs, 8, "expected eight dashes across, got {runs}");
}

#[test]
fn a_divided_bargraph_still_repaints_from_its_own_damage() {
    let mut full = surf();
    seg_bar(
        &mut full,
        FULL,
        FULL,
        0.6,
        1.0,
        7,
        2,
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
        9,
        2,
        false,
    );
    let mut partial = surf();
    for band in [
        Rect::new(0, 0, 64, 21),
        Rect::new(0, 21, 64, 22),
        Rect::new(0, 43, 64, 21),
    ] {
        seg_bar(
            &mut partial,
            FULL,
            band,
            0.6,
            1.0,
            7,
            2,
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
            9,
            2,
            false,
        );
    }
    assert_eq!(partial.pixels(), full.pixels());
}

#[test]
fn an_absurd_division_count_terminates() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        4,
        1,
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
        u32::MAX,
        1,
        false,
    );
}
