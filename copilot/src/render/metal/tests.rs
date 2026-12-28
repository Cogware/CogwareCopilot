// SPDX-License-Identifier: GPL-3.0-only
//! Tests for brushed metal.

use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::widget::outline::Outline;
use crate::{MemorySurface, PixelFormat, Size};

const FULL: Rect = Rect::new(0, 0, 80, 60);

fn look(grain: f32, sheen: f32) -> Metal {
    Metal {
        outline: Outline::default(),
        color: Color::rgb(150, 150, 150),
        grain,
        sheen,
        vertical: false,
    }
}

fn drawn(look: &Metal, clip: Rect) -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: 80, h: 60 }, PixelFormat::Bgrx8888);
    metal(&mut s, FULL, clip, look, false);
    s
}

fn red(s: &MemorySurface, x: i32, y: i32) -> u8 {
    s.pixels()[y as usize * s.stride() + x as usize * 4 + 2]
}

#[test]
fn with_no_grain_and_no_sheen_it_is_its_own_colour() {
    let s = drawn(&look(0.0, 0.0), FULL);
    assert!((0..60).all(|y| red(&s, 0, y) == 150 && red(&s, 79, y) == 150));
}

#[test]
fn brushing_runs_the_way_it_was_brushed_and_varies_across_it() {
    let s = drawn(&look(1.0, 0.0), FULL);
    // Every pixel along a brushed line is the same, and the lines differ.
    assert!((0..60).all(|y| (0..80).all(|x| red(&s, x, y) == red(&s, 0, y))));
    let rows: Vec<u8> = (0..60).map(|y| red(&s, 0, y)).collect();
    let (low, high) = (rows.iter().min().unwrap(), rows.iter().max().unwrap());
    assert!(*low < 150 && *high > 150, "{low} {high}");
    assert!(high - low < 110, "streaks, not stripes: {low} {high}");

    let up = Metal {
        vertical: true,
        ..look(1.0, 0.0)
    };
    let s = drawn(&up, FULL);
    assert!((0..80).all(|x| (0..60).all(|y| red(&s, x, y) == red(&s, x, 0))));
}

#[test]
fn a_sheen_is_brightest_a_third_of_the_way_down() {
    let s = drawn(&look(0.0, 1.0), FULL);
    let (top, lit, bottom) = (red(&s, 0, 0), red(&s, 0, 20), red(&s, 0, 59));
    assert!(
        lit > top && lit > bottom && lit > 190,
        "{top} {lit} {bottom}"
    );
    assert!(bottom <= 152, "{bottom}");
}

#[test]
fn an_outline_cuts_the_metal_to_its_shape() {
    let wedge = Metal {
        outline: Outline {
            points: vec![(0.0, 1.0), (1.0, 0.0), (1.0, 1.0)],
            ..Outline::default()
        },
        ..look(0.0, 0.0)
    };
    let s = drawn(&wedge, FULL);
    assert_eq!(red(&s, 70, 50), 150);
    assert_eq!(red(&s, 10, 10), 0);
}

#[test]
fn a_partial_repaint_matches_the_same_pixels_of_a_whole_one() {
    for vertical in [false, true] {
        let m = Metal {
            vertical,
            outline: Outline {
                points: vec![(0.1, 0.0), (0.9, 0.0), (1.0, 1.0), (0.0, 1.0)],
                ..Outline::default()
            },
            ..look(0.8, 0.6)
        };
        let clip = Rect::new(17, 11, 40, 29);
        let (whole, some) = (drawn(&m, FULL), drawn(&m, clip));
        for y in 0..60 {
            for x in 0..80 {
                let inside = clip.contains(crate::Point { x, y });
                let want = if inside { red(&whole, x, y) } else { 0 };
                assert_eq!(red(&some, x, y), want, "at {x},{y}");
            }
        }
    }
}

#[test]
fn a_radius_rounds_the_box_and_loses_only_its_corners() {
    let round = Metal {
        outline: Outline::boxed(12),
        ..look(0.0, 0.0)
    };
    let s = drawn(&round, FULL);
    for (x, y) in [(0, 0), (79, 0), (0, 59), (79, 59)] {
        assert_eq!(red(&s, x, y), 0, "corner {x},{y} is still there");
    }
    // The middle of every edge is metal right out to the last pixel.
    for (x, y) in [(40, 0), (40, 59), (0, 30), (79, 30), (40, 30)] {
        assert_eq!(red(&s, x, y), 150, "edge {x},{y} was lost");
    }
}

#[test]
fn a_radius_rounds_the_corners_of_an_outline() {
    let sharp = Metal {
        outline: Outline {
            points: vec![(0.0, 1.0), (1.0, 0.0), (1.0, 1.0)],
            ..Outline::default()
        },
        ..look(0.0, 0.0)
    };
    let round = Metal {
        outline: Outline {
            radius: 10,
            ..sharp.outline.clone()
        },
        ..sharp.clone()
    };
    let (sharp, round) = (drawn(&sharp, FULL), drawn(&round, FULL));
    // Just inside the right-angled corner: metal when sharp, gone when round.
    assert_eq!(red(&sharp, 77, 57), 150);
    assert_eq!(red(&round, 77, 57), 0);
    assert_eq!(red(&round, 65, 50), 150);
}
