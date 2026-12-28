// SPDX-License-Identifier: GPL-3.0-only
//! Tests for cells cut to dash patterns of their own, and for the least a
//! lit cell stands.

use super::segbar_tests::*;
use super::*;
use crate::MemorySurface;
use alloc::vec;

/// A level bank of two cells with no gap, fully lit and `height` tall.
fn drawn(columns: &Columns, divisions: u32, height: f32, profile: &[f32]) -> MemorySurface {
    let mut s = surf();
    seg_bar_columns(
        &mut s,
        FULL,
        FULL,
        1.0,
        height,
        2,
        0,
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
        divisions,
        2,
        None,
        &Edges::default(),
        columns,
        false,
    );
    s
}

/// The runs of lit rows in a column, each as its first row and its length,
/// from the bottom of the box up.
fn dashes(s: &MemorySurface, x: usize) -> alloc::vec::Vec<(usize, usize)> {
    let mut runs: alloc::vec::Vec<(usize, usize)> = alloc::vec::Vec::new();
    for up in 0..64 {
        if px(s, x, 63 - up) == [0, 0, 0] {
            continue;
        }
        match runs.last_mut() {
            Some((start, len)) if *start + *len == up => *len += 1,
            _ => runs.push((up, 1)),
        }
    }
    runs
}

#[test]
fn each_cell_is_cut_to_its_own_pattern() {
    // 64 across less one gap of two is 62 to share 1:1, and less two gaps
    // is 60 to share 1:2:3.
    let columns = Columns::new(&[vec![5.0, 5.0], vec![1.0, 2.0, 3.0]], 0);
    let s = drawn(&columns, 0, 1.0, &[]);
    assert_eq!(dashes(&s, 16), [(0, 31), (33, 31)]);
    assert_eq!(dashes(&s, 48), [(0, 10), (12, 20), (34, 30)]);
}

#[test]
fn a_pattern_takes_the_place_of_the_grid() {
    let columns = Columns::new(&[vec![1.0, 3.0]], 0);
    let s = drawn(&columns, 8, 1.0, &[]);
    assert_eq!(dashes(&s, 16).len(), 2);
    assert_eq!(
        dashes(&s, 16),
        dashes(&s, 48),
        "one pattern serves every cell"
    );
}

#[test]
fn a_dash_of_a_pattern_is_lit_whole_or_not_at_all() {
    let columns = Columns::new(&[vec![1.0, 1.0], vec![1.0, 2.0, 3.0]], 0);
    // 26 of 64: the first cell's second dash has its middle at 48, and the
    // second cell's second at 22.
    let s = drawn(&columns, 0, 26.0 / 64.0, &[]);
    assert_eq!(dashes(&s, 16), [(0, 31)]);
    assert_eq!(dashes(&s, 48), [(0, 10), (12, 20)]);
}

#[test]
fn a_pattern_with_dashes_too_thin_to_see_leaves_the_cell_solid() {
    let columns = Columns::new(&[vec![1.0; 40]], 0);
    assert_eq!(dashes(&drawn(&columns, 0, 1.0, &[]), 16), [(0, 64)]);
}

#[test]
fn a_floor_holds_every_lit_cell_up() {
    let columns = Columns::new(&[], 20);
    let s = drawn(&columns, 0, 0.0, &[]);
    assert_eq!(dashes(&s, 16), [(0, 20)]);
    // Higher than the floor, the height is what it was.
    assert_eq!(dashes(&drawn(&columns, 0, 0.5, &[]), 16), [(0, 32)]);
    // A cell whose envelope is shorter than the floor stands all of it.
    let s = drawn(&columns, 0, 0.1, &[0.25, 1.0]);
    assert_eq!(dashes(&s, 16), [(0, 16)]);
    assert_eq!(dashes(&s, 48), [(0, 20)]);
}

#[test]
fn no_columns_of_its_own_leaves_a_bank_as_it_was() {
    for divisions in [0, 6] {
        let (a, b) = (
            drawn(&Columns::default(), divisions, 0.6, &[0.5, 1.0]),
            drawn(&Columns::new(&[], 0), divisions, 0.6, &[0.5, 1.0]),
        );
        assert!(a.pixels() == b.pixels());
    }
}
