// SPDX-License-Identifier: GPL-3.0-only
//! Tests for what a ruler's marks are drawn as and what they stand on.

use super::rule::printed;
use crate::font::default_font;
use crate::widget::bank::Edges;
use crate::widget::ruler::{Mark, MarkShape, Ruler, Track};
use crate::{MemorySurface, PixelFormat, Rect, Size};

const FULL: Rect = Rect::new(0, 0, 64, 64);

fn draw(ruler: &Ruler) -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888);
    printed(&mut s, FULL, FULL, ruler, &default_font(), false);
    s
}

fn lit(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    s.pixels()[o..o + 3] != [0, 0, 0]
}

/// The lit rows of column `x`.
fn rows(s: &MemorySurface, x: usize) -> alloc::vec::Vec<usize> {
    (0..64).filter(|&y| lit(s, x, y)).collect()
}

/// A ruler with one mark ten thick and `length` long half way along a
/// level bar at 10,30, 40 wide and 20 tall, standing on its far side:
/// that side climbs from the bar's foot to its top when `sloped`.
fn beside(sloped: bool, length: u32) -> Ruler {
    let far = if sloped {
        alloc::vec![(0.0, 1.0), (1.0, 0.0)]
    } else {
        alloc::vec::Vec::new()
    };
    Ruler {
        ticks: 0,
        width: 10,
        flip: true,
        track: Some(Track {
            rect: Rect::new(10, 30, 40, 20),
            vertical: false,
            edges: Edges {
                near: alloc::vec::Vec::new(),
                far,
            },
            path: None,
            cells: (4, 0),
            groups: (0, 0),
        }),
        marks: alloc::vec![Mark {
            value: 0.5,
            length: Some(length),
            ..Mark::default()
        }],
        ..Ruler::default()
    }
}

#[test]
fn a_cut_marks_length_is_its_short_side_unless_measured_down_its_middle() {
    // The edge climbs half a pixel a column, so across a mark ten thick
    // it rises five: 7.5 above the bar's foot at one side, 12.5 at the other.
    let side = draw(&beside(true, 6));
    let (short, long) = (rows(&side, 34).len(), rows(&side, 25).len());
    assert!(
        (6..=7).contains(&short) && (10..=11).contains(&long),
        "{short} {long}"
    );
    let middle = draw(&Ruler {
        length_at_middle: true,
        ..beside(true, 6)
    });
    let (short, long) = (rows(&middle, 34).len(), rows(&middle, 25).len());
    assert!(
        (3..=4).contains(&short) && (8..=9).contains(&long),
        "{short} {long}"
    );
    assert_eq!(rows(&middle, 29).len() + rows(&middle, 30).len(), 12);
}

#[test]
fn a_square_mark_is_not_cut_to_the_slope_it_stands_on() {
    let s = draw(&Ruler {
        shape: MarkShape::Square,
        ..beside(true, 6)
    });
    // Its foot is on the edge where its middle is, ten above the bar's.
    let expected: alloc::vec::Vec<usize> = (34..40).collect();
    for x in 25..35 {
        assert_eq!(rows(&s, x), expected, "column {x}");
    }
    assert!(rows(&s, 24).is_empty() && rows(&s, 35).is_empty());
}

#[test]
fn a_round_mark_as_long_as_it_is_thick_is_a_dot() {
    let s = draw(&Ruler {
        shape: MarkShape::Round,
        ..beside(false, 10)
    });
    // Ten across, sitting on the bar's top at row 30: centred on 30,25.
    assert!(lit(&s, 30, 25) && lit(&s, 30, 21) && lit(&s, 30, 29));
    assert!(lit(&s, 26, 25) && lit(&s, 34, 25));
    for (x, y) in [(25, 20), (34, 20), (25, 29), (34, 29)] {
        assert!(!lit(&s, x, y), "corner {x},{y}");
    }
    assert!(rows(&s, 24).is_empty() && rows(&s, 35).is_empty());
    // Longer than it is thick, its ends are round and its sides straight.
    let s = draw(&Ruler {
        shape: MarkShape::Round,
        ..beside(false, 20)
    });
    assert!(lit(&s, 25, 20) && lit(&s, 34, 20) && !lit(&s, 25, 10) && lit(&s, 30, 10));
}

#[test]
fn a_mark_of_no_length_paints_nothing() {
    for shape in [MarkShape::Cut, MarkShape::Square, MarkShape::Round] {
        for sloped in [false, true] {
            let s = draw(&Ruler {
                shape,
                ..beside(sloped, 0)
            });
            assert!((0..64).all(|x| rows(&s, x).is_empty()), "{shape:?}");
        }
    }
}

#[test]
fn a_mark_on_cells_stands_on_the_middle_of_the_cell_its_value_lights() {
    let cols = |ruler: &Ruler| -> alloc::vec::Vec<usize> {
        let s = draw(ruler);
        (0..64).filter(|&x| !rows(&s, x).is_empty()).collect()
    };
    let on_the_line: alloc::vec::Vec<usize> = (25..35).collect();
    assert_eq!(cols(&beside(false, 6)), on_the_line);
    // Four cells of ten from column 10: half way lights the second, whose
    // middle is column 25.
    let on_the_cell: alloc::vec::Vec<usize> = (20..30).collect();
    assert_eq!(
        cols(&Ruler {
            on_cells: true,
            ..beside(false, 6)
        }),
        on_the_cell
    );
}
