// SPDX-License-Identifier: GPL-3.0-only
//! Tests for a ruler that prints numbers and marks, or graduates a bar.

use super::rule::printed;
use crate::font::default_font;
use crate::widget::bank::Edges;
use crate::widget::ruler::{Mark, Ruler, TextSide, Track};
use crate::{Color, MemorySurface, PixelFormat, Rect, Size};

const FULL: Rect = Rect::new(0, 0, 64, 64);
const INK: Color = Color::rgb(255, 255, 255);
const RED: Color = Color::rgb(255, 0, 0);

fn draw(ruler: &Ruler) -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888);
    printed(&mut s, FULL, FULL, ruler, &default_font(), false);
    s
}

fn px(s: &MemorySurface, x: usize, y: usize) -> [u8; 3] {
    let o = y * s.stride() + x * 4;
    [s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o]]
}

fn lit(s: &MemorySurface, x: usize, y: usize) -> bool {
    px(s, x, y) != [0, 0, 0]
}

/// No evenly spaced ticks: only what the test adds.
fn bare() -> Ruler {
    Ruler {
        ticks: 0,
        length: 4,
        width: 1,
        ..Ruler::default()
    }
}

fn mark(value: f32) -> Mark {
    Mark {
        value,
        ..Mark::default()
    }
}

#[test]
fn a_mark_stands_where_its_value_falls_on_the_scale() {
    let ruler = Ruler {
        stops: alloc::vec![(0.0, 0.0), (1000.0, 0.5), (7000.0, 1.0)],
        marks: alloc::vec![mark(1000.0)],
        ..bare()
    };
    let s = draw(&ruler);
    // Half way along the 63 pixels a one-pixel mark can start in, and as
    // thick as the ruler's `width` says.
    let cols: alloc::vec::Vec<usize> = (0..64).filter(|&x| lit(&s, x, 0)).collect();
    assert_eq!(cols, [32]);
}

#[test]
fn a_mark_takes_its_own_colour_and_length() {
    let ruler = Ruler {
        marks: alloc::vec![Mark {
            color: Some(RED),
            length: Some(20),
            ..mark(0.0)
        }],
        ..bare()
    };
    let s = draw(&ruler);
    assert_eq!(px(&s, 0, 19), [255, 0, 0]);
    assert_eq!(px(&s, 0, 20), [0, 0, 0]);
}

#[test]
fn flipped_marks_stand_on_the_far_edge_and_reach_back() {
    let ruler = Ruler {
        flip: true,
        marks: alloc::vec![mark(0.0)],
        ..bare()
    };
    let s = draw(&ruler);
    assert!(lit(&s, 0, 63) && lit(&s, 0, 58));
    assert!(!lit(&s, 0, 0));
}

#[test]
fn an_upright_ruler_counts_from_the_bottom() {
    let ruler = Ruler {
        vertical: true,
        marks: alloc::vec![mark(0.0)],
        ..bare()
    };
    let s = draw(&ruler);
    assert!(
        lit(&s, 0, 63) && lit(&s, 5, 63),
        "the first mark is at the foot"
    );
    assert!(!lit(&s, 0, 0));
}

#[test]
fn a_spine_runs_the_length_of_the_scale() {
    let ruler = Ruler {
        spine: true,
        color: INK,
        ..bare()
    };
    let s = draw(&ruler);
    assert!((0..64).all(|x| lit(&s, x, 0)));
    assert!((0..64).all(|x| !lit(&s, x, 1)));
}

#[test]
fn a_major_tick_is_numbered_past_its_end() {
    let ruler = Ruler {
        ticks: 2,
        major_every: 1,
        label_scale: 1,
        label_gap: 2,
        stops: alloc::vec![(0.0, 0.0), (8.0, 1.0)],
        ..bare()
    };
    let s = draw(&ruler);
    // Major ticks are six long, so the numbers start at row eight.
    let rows: alloc::vec::Vec<usize> = (0..64)
        .filter(|&y| (0..64).any(|x| lit(&s, x, y)))
        .collect();
    assert!(rows.contains(&5) && !rows.contains(&7), "{rows:?}");
    assert!(rows.iter().any(|&y| y >= 8), "no number under the ticks");
}

#[test]
fn text_is_printed_only_for_the_marks_that_have_some() {
    let with = Ruler {
        marks: alloc::vec![Mark {
            text: "5".into(),
            ..mark(0.5)
        }],
        ..bare()
    };
    let without = Ruler {
        marks: alloc::vec![mark(0.5)],
        ..bare()
    };
    let count = |s: &MemorySurface| {
        (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .filter(|&(x, y)| lit(s, x, y))
            .count()
    };
    assert!(count(&draw(&with)) > count(&draw(&without)));
}

/// A ruler following a level bar 40 wide and 20 tall, 10 in from the left
/// and 30 down, whose far side climbs from nothing to its full height.
fn following(flip: bool) -> Ruler {
    Ruler {
        flip,
        track: Some(Track {
            rect: Rect::new(10, 30, 40, 20),
            vertical: false,
            edges: Edges {
                near: alloc::vec::Vec::new(),
                far: alloc::vec![(0.0, 1.0), (1.0, 0.0)],
            },
            path: None,
            cells: (0, 0),
            groups: (0, 0),
        }),
        marks: alloc::vec![mark(0.0), mark(1.0)],
        ..bare()
    }
}

#[test]
fn a_following_ruler_takes_its_places_from_the_bar_and_not_from_its_own_box() {
    let s = draw(&following(false));
    // Under the bar, on its two ends: columns 10 and 50, from row 50 down.
    assert!(lit(&s, 10, 50) && lit(&s, 50, 50));
    assert!(!lit(&s, 0, 50) && !lit(&s, 63, 50));
    assert!(!lit(&s, 10, 49), "nothing inside the bar");
}

#[test]
fn a_following_ruler_stands_its_marks_on_the_bars_curved_edge() {
    let s = draw(&following(true));
    // Flipped, the marks stand on the far side: at the foot of the bar
    // where it has no height, and above its top where it has all of it.
    assert!(lit(&s, 10, 48), "the first mark starts at the bar's foot");
    assert!(lit(&s, 50, 29) && !lit(&s, 50, 31));
}

/// A ruler following a path bar ten thick in a box at 10,10 and 40 square:
/// its middle line climbs from 15,45 to 15,15 and then runs level to 45,15.
fn along_a_path(flip: bool, marks: alloc::vec::Vec<Mark>) -> Ruler {
    let path = crate::widget::sweep::Sweep {
        points: alloc::vec![(0.0, 1.0), (0.0, 0.0), (1.0, 0.0)],
        value: 0.0,
        segments: 6,
        gap: 0,
        thickness: 10,
        upright: false,
        fill: INK,
        track: INK,
        zones: alloc::vec::Vec::new(),
        accent: None,
    };
    Ruler {
        flip,
        track: Some(Track {
            rect: Rect::new(10, 10, 40, 40),
            vertical: false,
            edges: Edges::default(),
            path: Some(path),
            cells: (0, 0),
            groups: (0, 0),
        }),
        marks,
        ..bare()
    }
}

#[test]
fn a_ruler_following_a_path_stands_its_marks_square_to_the_path() {
    let marks = || alloc::vec![mark(0.25), mark(0.75)];
    let s = draw(&along_a_path(false, marks()));
    // A quarter of the way is half way up the climb, where out is to the
    // right of the band; three quarters is half way along the level run,
    // where it is below it.
    assert!(lit(&s, 22, 29), "right of the climbing band");
    assert!(lit(&s, 30, 22), "below the level band");
    for (x, y) in [(15, 29), (7, 29), (30, 15), (30, 7)] {
        assert!(!lit(&s, x, y), "{x},{y} is inside the band or past it");
    }
    let s = draw(&along_a_path(true, marks()));
    assert!(lit(&s, 7, 29), "flipped: left of the climbing band");
    assert!(lit(&s, 30, 7), "flipped: above the level band");
    assert!(!lit(&s, 22, 29) && !lit(&s, 30, 22));
}

#[test]
fn a_ruler_following_a_path_prints_its_text_clear_of_the_marks_end() {
    let named = Mark {
        text: "8".into(),
        ..mark(0.25)
    };
    let s = draw(&along_a_path(false, alloc::vec![named]));
    // The mark ends six pixels right of the band's edge at 20, and the
    // text starts the label gap of four past that.
    let text: alloc::vec::Vec<(usize, usize)> = (0..64)
        .flat_map(|y| (27..64).map(move |x| (x, y)))
        .filter(|&(x, y)| lit(&s, x, y))
        .collect();
    assert!(!text.is_empty(), "no text was printed");
    assert!(text.iter().all(|&(x, _)| (30..36).contains(&x)), "{text:?}");
    // Centred on the mark, which is at row 29 or 30.
    let (top, bottom) = (
        text.iter().map(|p| p.1).min(),
        text.iter().map(|p| p.1).max(),
    );
    assert_eq!((top, bottom), (Some(26), Some(32)), "{text:?}");
}

#[test]
fn a_spine_along_a_path_runs_the_length_of_the_bands_edge() {
    let ruler = Ruler {
        spine: true,
        ..along_a_path(false, alloc::vec::Vec::new())
    };
    let s = draw(&ruler);
    assert!(lit(&s, 20, 35) && lit(&s, 35, 20), "both legs");
    assert!(!lit(&s, 15, 35) && !lit(&s, 35, 15), "not inside the band");
}

#[test]
fn a_thick_mark_beside_a_bar_is_centred_on_its_values_place() {
    let ruler = Ruler {
        width: 10,
        marks: alloc::vec![mark(0.0), mark(0.5), mark(1.0)],
        ..following(false)
    };
    let s = draw(&ruler);
    // The bar runs from column 10 to 50, so its start, middle and end are
    // at 10, 30 and 50, and each mark reaches five pixels either side.
    let cols: alloc::vec::Vec<usize> = (0..64).filter(|&x| lit(&s, x, 51)).collect();
    let expected: alloc::vec::Vec<usize> = (5..15).chain(25..35).chain(45..55).collect();
    assert_eq!(cols, expected);
}

#[test]
fn a_mark_and_the_spine_are_the_same_thickness() {
    let ruler = Ruler {
        width: 3,
        spine: true,
        color: INK,
        marks: alloc::vec![mark(0.5)],
        ..bare()
    };
    let s = draw(&ruler);
    let wide = (0..64).filter(|&x| lit(&s, x, 4)).count();
    let deep = (0..64).filter(|&y| lit(&s, 0, y)).count();
    assert_eq!((wide, deep), (3, 3));
}

#[test]
fn a_spine_beside_a_bar_reaches_the_far_sides_of_its_end_marks() {
    let ruler = Ruler {
        width: 4,
        spine: true,
        color: INK,
        track: Some(Track {
            rect: Rect::new(10, 30, 40, 20),
            vertical: false,
            edges: Edges::default(),
            path: None,
            cells: (0, 0),
            groups: (0, 0),
        }),
        marks: alloc::vec![mark(0.0), mark(1.0)],
        ..bare()
    };
    let s = draw(&ruler);
    let spine: alloc::vec::Vec<usize> = (0..64).filter(|&x| lit(&s, x, 50)).collect();
    let marks: alloc::vec::Vec<usize> = (0..64).filter(|&x| lit(&s, x, 55)).collect();
    assert_eq!(spine, (8..52).collect::<alloc::vec::Vec<_>>());
    assert_eq!(marks, [8, 9, 10, 11, 48, 49, 50, 51]);
}

/// The box of everything lit in `colour`.
fn ink(s: &MemorySurface, colour: [u8; 3]) -> Option<(usize, usize, usize, usize)> {
    let mut found: Option<(usize, usize, usize, usize)> = None;
    for y in 0..64 {
        for x in 0..64 {
            if px(s, x, y) == colour {
                let (l, t, r, b) = found.unwrap_or((x, y, x, y));
                found = Some((l.min(x), t.min(y), r.max(x), b.max(y)));
            }
        }
    }
    found
}

/// A ruler with one red mark half way along, ten long, and green text.
fn lettered(side: Option<TextSide>, shift: Option<(i32, i32)>) -> Ruler {
    Ruler {
        marks: alloc::vec![Mark {
            text: "8".into(),
            color: Some(RED),
            length: Some(10),
            text_color: Some(Color::rgb(0, 255, 0)),
            text_side: side,
            text_shift: shift,
            ..mark(0.5)
        }],
        ..bare()
    }
}

const GREEN: [u8; 3] = [0, 255, 0];

#[test]
fn a_marks_text_takes_a_colour_of_its_own_and_else_the_marks() {
    let s = draw(&lettered(None, None));
    assert!(ink(&s, [255, 0, 0]).is_some(), "the mark keeps its colour");
    let text = ink(&s, GREEN).expect("text in its own colour");
    assert!(text.1 >= 14, "past the mark's end and the gap: {text:?}");
    let mut plain = lettered(None, None);
    plain.marks[0].text_color = None;
    assert!(ink(&draw(&plain), GREEN).is_none());
}

#[test]
fn text_beside_a_mark_is_level_with_it_and_clear_of_its_side() {
    let end = ink(&draw(&lettered(None, None)), GREEN).unwrap();
    let before = ink(&draw(&lettered(Some(TextSide::Before), None)), GREEN).unwrap();
    let after = ink(&draw(&lettered(Some(TextSide::After), None)), GREEN).unwrap();
    // The mark is column 32, rows 0 to 9.
    assert!(
        before.2 < 32 - 4 && after.0 > 32 + 4,
        "{before:?} {after:?}"
    );
    assert!(before.3 < end.1 && after.3 < end.1, "not past the end");
    assert_eq!((before.1, before.3), (after.1, after.3));
}

#[test]
fn a_shift_moves_text_along_the_scale_and_out_from_it() {
    let (l, t, r, b) = ink(&draw(&lettered(None, None)), GREEN).unwrap();
    let moved = ink(&draw(&lettered(None, Some((7, 3)))), GREEN).unwrap();
    assert_eq!(moved, (l + 7, t + 3, r + 7, b + 3));
    // Flipped, out is up the screen, and along is still rightwards.
    let flipped = |shift| Ruler {
        flip: true,
        ..lettered(None, shift)
    };
    let (l, t, r, b) = ink(&draw(&flipped(None)), GREEN).unwrap();
    let moved = ink(&draw(&flipped(Some((-5, 4)))), GREEN).unwrap();
    assert_eq!(moved, (l - 5, t - 4, r - 5, b - 4));
}

#[test]
fn the_rulers_side_and_shift_are_what_a_mark_without_its_own_gets() {
    let ruler = Ruler {
        text_side: TextSide::After,
        text_shift: (2, 0),
        ..lettered(None, None)
    };
    let own = lettered(Some(TextSide::After), Some((2, 0)));
    assert_eq!(ink(&draw(&ruler), GREEN), ink(&draw(&own), GREEN));
}

#[test]
fn a_mark_beside_a_bar_may_stand_past_the_bars_end() {
    let ruler = Ruler {
        marks: alloc::vec![mark(-0.125), mark(1.125)],
        ..following(false)
    };
    let s = draw(&ruler);
    // The bar is columns 10 to 49; an eighth of its length is five pixels.
    let cols: alloc::vec::Vec<usize> = (0..64).filter(|&x| lit(&s, x, 51)).collect();
    assert_eq!(cols, [5, 55]);
    // A ruler of its own keeps such a mark at its end, inside the box.
    let alone = Ruler {
        marks: alloc::vec![mark(1.125)],
        ..bare()
    };
    assert!(lit(&draw(&alone), 63, 0));
}

#[test]
fn marks_beside_a_slope_stand_the_gap_off_it_measured_square() {
    // The bar's far side climbs 20 over 40, so six pixels square to it is
    // about 6.7 straight up.
    let ruler = Ruler {
        offset: 6,
        flip: true,
        marks: alloc::vec![mark(0.5)],
        ..following(true)
    };
    let s = draw(&ruler);
    let rows: alloc::vec::Vec<usize> = (0..64).filter(|&y| lit(&s, 30, y)).collect();
    // The edge is at row 40 under column 30; six straight up would end
    // the mark on row 33.
    assert_eq!(rows.last(), Some(&32), "{rows:?}");
}
