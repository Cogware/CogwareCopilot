// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the bargraph along a path.

use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::{Color, MemorySurface, PixelFormat, Size};

const FULL: Rect = Rect::new(0, 0, 120, 60);
const LIT: Color = Color::rgb(0, 250, 0);
const HOT: Color = Color::rgb(250, 0, 0);
const DARK: Color = Color::rgb(40, 30, 20);

/// Ten cells climbing to the middle of the box and running level to its end.
fn look(value: f32) -> Sweep {
    Sweep {
        points: vec![(0.0, 1.0), (0.5, 0.0), (1.0, 0.0)],
        value,
        segments: 10,
        gap: 2,
        thickness: 8,
        upright: true,
        fill: LIT,
        track: DARK,
        zones: vec![
            Zone {
                at: 0.0,
                color: LIT,
                cursor: None,
                track: None,
            },
            Zone {
                at: 0.75,
                color: HOT,
                cursor: None,
                track: None,
            },
        ],
        accent: None,
    }
}

fn drawn(look: &Sweep, clip: Rect) -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: 120, h: 60 }, PixelFormat::Bgrx8888);
    sweep(&mut s, FULL, clip, look, false);
    s
}

fn px(s: &MemorySurface, x: i32, y: i32) -> (u8, u8, u8) {
    let o = y as usize * s.stride() + x as usize * 4;
    let p = &s.pixels()[o..o + 4];
    (p[2], p[1], p[0])
}

/// The middle of cell `i`, where its colour is not in doubt.
fn middle(look: &Sweep, i: u32) -> (i32, i32) {
    let c = look.cell(FULL, i).unwrap();
    let (x, y) = c.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
    ((x / 4.0) as i32, (y / 4.0) as i32)
}

#[test]
fn cells_light_in_order_along_the_path_and_the_rest_show_the_track() {
    let half = look(0.5);
    let s = drawn(&half, FULL);
    let colours: Vec<_> = (0..10)
        .map(|i| middle(&half, i))
        .map(|(x, y)| px(&s, x, y))
        .collect();
    assert!(
        colours[..5].iter().all(|c| *c == (0, 250, 0)),
        "{colours:?}"
    );
    assert!(
        colours[5..].iter().all(|c| *c == (40, 30, 20)),
        "{colours:?}"
    );
    assert_eq!(px(&s, 100, 50), (0, 0, 0), "nothing off the path");
}

#[test]
fn a_band_colours_the_cells_past_where_it_starts_once_they_light() {
    let full = look(1.0);
    let s = drawn(&full, FULL);
    let (x, y) = middle(&full, 6);
    assert_eq!(px(&s, x, y), (0, 250, 0));
    for i in 7..10 {
        let (x, y) = middle(&full, i);
        assert_eq!(px(&s, x, y), (250, 0, 0), "cell {i}");
    }
}

#[test]
fn a_clear_track_leaves_unlit_cells_unpainted() {
    let mut none = look(0.0);
    none.track = Color::TRANSPARENT;
    assert!(drawn(&none, FULL).pixels().iter().all(|b| *b == 0));
}

#[test]
fn a_partial_repaint_matches_the_same_pixels_of_a_whole_one() {
    let clip = Rect::new(31, 9, 52, 37);
    let (whole, some) = (drawn(&look(0.6), FULL), drawn(&look(0.6), clip));
    for y in 0..60 {
        for x in 0..120 {
            let inside = clip.contains(crate::Point { x, y });
            let want = if inside { px(&whole, x, y) } else { (0, 0, 0) };
            assert_eq!(px(&some, x, y), want, "at {x},{y}");
        }
    }
}

#[test]
fn an_accent_cell_keeps_its_colour_through_a_band_and_its_own_track_when_unlit() {
    let mark = Color::rgb(0, 0, 250);
    let dim = Color::rgb(0, 0, 70);
    let accent = Some(Accent {
        color: mark,
        track: Some(dim),
        every: 4,
        from: 0,
    });
    let look = Sweep {
        accent,
        ..look(0.6)
    };
    let s = drawn(&look, FULL);
    let at = |i| {
        let (x, y) = middle(&look, i);
        px(&s, x, y)
    };
    assert_eq!(at(0), (0, 0, 250));
    assert_eq!(at(1), (0, 250, 0));
    assert_eq!(at(4), (0, 0, 250));
    assert_eq!(at(8), (0, 0, 70), "unlit, and in the red band");
    assert_eq!(at(9), (40, 30, 20));
}

#[test]
fn an_unlit_cell_past_where_a_band_starts_takes_the_bands_unlit_colour() {
    let mut half = look(0.5);
    half.zones[1].track = Some(Color::rgb(70, 0, 0));
    let s = drawn(&half, FULL);
    let colour = |i: u32| {
        let (x, y) = middle(&half, i);
        px(&s, x, y)
    };
    assert_eq!(
        (colour(4), colour(5), colour(6)),
        ((0, 250, 0), (40, 30, 20), (40, 30, 20))
    );
    for i in 7..10 {
        assert_eq!(colour(i), (70, 0, 0), "cell {i}");
    }
}
