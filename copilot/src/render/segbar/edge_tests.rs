// SPDX-License-Identifier: GPL-3.0-only
//! Tests for a bank whose long sides are cut to curves.

use super::segbar_tests::*;
use super::*;
use crate::MemorySurface;

/// A bank of `segments` cells cut to `edges`, every cell lit.
fn edged(s: &mut MemorySurface, vertical: bool, segments: u32, height: f32, edges: &Edges) {
    seg_bar_edged(
        s,
        FULL,
        FULL,
        1.0,
        height,
        segments,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Envelope,
        &[],
        None,
        0,
        Lights::Bar,
        vertical,
        &[],
        0,
        0,
        None,
        edges,
        false,
    );
}

/// A far side climbing from half way up at the left to the top at the right.
fn ramp() -> Edges {
    Edges {
        near: alloc::vec::Vec::new(),
        far: alloc::vec![(0.0, 0.5), (1.0, 0.0)],
    }
}

#[test]
fn a_far_edge_cuts_the_cells_along_its_own_line() {
    let mut s = surf();
    edged(&mut s, false, 4, 1.0, &ramp());
    // At the left the bank is half the box tall, at the right all of it.
    assert_eq!(px(&s, 1, 40), bgr(LIT));
    assert_eq!(px(&s, 1, 28), [0, 0, 0]);
    assert_eq!(px(&s, 62, 3), bgr(LIT));
}

#[test]
fn a_cell_under_a_sloping_edge_has_a_sloping_end_rather_than_a_step() {
    let mut s = surf();
    edged(&mut s, false, 1, 1.0, &ramp());
    // One cell the whole width: its top falls a pixel for every two across,
    // so each column starts a little higher than the one before.
    let top = |x: usize| (0..64).find(|&y| px(&s, x, y) == bgr(LIT));
    let (a, b, c) = (top(8), top(32), top(56));
    assert!(a > b && b > c, "tops at {a:?}, {b:?}, {c:?}");
}

#[test]
fn a_near_edge_lifts_the_foot_of_each_cell() {
    let mut s = surf();
    let edges = Edges {
        near: alloc::vec![(0.0, 0.75), (1.0, 0.75)],
        far: alloc::vec::Vec::new(),
    };
    edged(&mut s, false, 4, 1.0, &edges);
    assert_eq!(px(&s, 30, 60), [0, 0, 0], "below the near edge is clear");
    assert_eq!(px(&s, 30, 40), bgr(LIT));
}

#[test]
fn an_upward_bank_is_cut_at_its_left_and_right() {
    let mut s = surf();
    // The left side leans in towards the top, as a swoosh's does.
    let edges = Edges {
        near: alloc::vec![(0.5, 0.0), (0.0, 1.0)],
        far: alloc::vec::Vec::new(),
    };
    edged(&mut s, true, 8, 1.0, &edges);
    assert_eq!(px(&s, 2, 62), bgr(LIT), "the foot reaches the left edge");
    assert_eq!(px(&s, 2, 2), [0, 0, 0], "the head starts half way across");
    assert_eq!(px(&s, 40, 2), bgr(LIT));
}

#[test]
fn the_second_axis_stands_part_way_between_the_two_edges() {
    let mut s = surf();
    let edges = Edges {
        near: alloc::vec![(0.0, 0.75), (1.0, 0.75)],
        far: alloc::vec![(0.0, 0.25), (1.0, 0.25)],
    };
    // Near at 16 up and far at 48 up; half height lights up to 32 up.
    edged(&mut s, false, 4, 0.5, &edges);
    assert_eq!(px(&s, 30, 40), bgr(LIT));
    assert_eq!(
        px(&s, 30, 24),
        bgr(OFF),
        "the rest of the envelope is unlit"
    );
    assert_eq!(px(&s, 30, 8), [0, 0, 0]);
}

#[test]
fn dashes_between_curved_edges_are_lit_whole_or_not_at_all() {
    let mut s = surf();
    seg_bar_edged(
        &mut s,
        FULL,
        FULL,
        1.0,
        0.5,
        1,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Envelope,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        4,
        0,
        None,
        &ramp(),
        false,
    );
    // Four dashes of sixteen rows. Down the middle of the cell the bank is
    // 48 tall, so half height stands at 24: the first dash is lit, and the
    // second, whose middle is at 24, is not.
    assert_eq!(px(&s, 32, 50), bgr(LIT));
    assert_eq!(px(&s, 32, 34), bgr(OFF));
    assert_eq!(px(&s, 32, 48), bgr(LIT), "the lit dash is lit to its top");
}

#[test]
fn nothing_is_drawn_outside_the_box_or_the_clip() {
    let mut s = surf();
    let inner = Rect::new(8, 8, 40, 40);
    seg_bar_edged(
        &mut s,
        inner,
        Rect::new(8, 8, 20, 40),
        1.0,
        1.0,
        5,
        1,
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
        0,
        0,
        None,
        &ramp(),
        true,
    );
    for y in 0..64 {
        for x in 0..64 {
            let inside = (8..28).contains(&x) && (8..48).contains(&y);
            assert!(
                inside || px(&s, x, y) == [0, 0, 0],
                "ink at {x},{y}, outside what may be painted"
            );
        }
    }
}

#[test]
fn a_corner_of_the_edge_inside_a_cell_is_a_corner_of_the_cell() {
    // The far side climbs to a peak in the middle of the box and falls
    // again, and the near side has a step under it; one cell spans both.
    let edges = Edges {
        near: alloc::vec![(0.0, 1.0), (0.5, 1.0), (0.5, 0.75), (1.0, 0.75)],
        far: alloc::vec![(0.0, 0.5), (0.5, 0.0), (1.0, 0.5)],
    };
    let mut s = surf();
    edged(&mut s, false, 1, 1.0, &edges);
    let top = |x: usize| (0..64).find(|&y| px(&s, x, y) == bgr(LIT));
    let foot = |x: usize| (0..64).rfind(|&y| px(&s, x, y) == bgr(LIT));
    // Cut straight between its two sides the cell would be level at half
    // height all the way across.
    assert!(top(31) < Some(3), "the peak is at {:?}", top(31));
    assert!(top(2) > Some(28) && top(61) > Some(28));
    assert!(
        (14..=17).contains(&top(16).unwrap()),
        "half way up the climb: {:?}",
        top(16)
    );
    assert_eq!(foot(10), Some(63), "left of the step, on the box");
    for x in [34, 50, 62] {
        assert_eq!(foot(x), Some(47), "right of it, on the step");
    }
}

#[test]
fn a_dash_is_cut_to_a_corner_inside_its_cell_too() {
    let edges = Edges {
        near: alloc::vec::Vec::new(),
        far: alloc::vec![(0.0, 0.5), (0.5, 0.0), (1.0, 0.5)],
    };
    let mut s = surf();
    seg_bar_edged(
        &mut s,
        FULL,
        FULL,
        1.0,
        1.0,
        1,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Envelope,
        &[],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        8,
        0,
        None,
        &edges,
        false,
    );
    // The top dash is the box's top eight rows, which only the peak
    // reaches: lit under it and clear at the sides.
    assert_eq!(px(&s, 31, 5), bgr(LIT));
    assert_eq!(px(&s, 4, 5), [0, 0, 0]);
    assert_eq!(px(&s, 59, 5), [0, 0, 0]);
}
