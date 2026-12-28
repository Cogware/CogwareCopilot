// SPDX-License-Identifier: GPL-3.0-only
//! Tests for what a pointer can be drawn as: blade, outline, picture, hub.

use super::tests::PLAIN;
use super::*;
use crate::{MemorySurface, PixelFormat, Size};

/// A dial 200 across, pivot at (100, 100), big enough to tell shapes apart.
const DIAL: Rect = Rect::new(0, 0, 200, 200);

fn dial() -> MemorySurface {
    MemorySurface::new(Size { w: 200, h: 200 }, PixelFormat::Bgrx8888)
}

fn colour(s: &MemorySurface, x: usize, y: usize) -> (u8, u8, u8) {
    let o = y * s.stride() + x * 4;
    (s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o])
}

/// How many pixels of column `x` are lit.
fn tall(s: &MemorySurface, x: usize) -> usize {
    (0..200).filter(|y| colour(s, x, *y) != (0, 0, 0)).count()
}

/// Draw `look` pointing right, which a quarter of a full turn from the top is.
fn pointing_right(look: &Needle<'_>, antialias: bool) -> MemorySurface {
    let mut s = dial();
    super::needle(&mut s, DIAL, DIAL, 0, 360, 0.25, look, antialias);
    s
}

#[test]
fn a_blade_is_as_wide_as_it_says_at_the_pivot_and_narrows_to_its_tip() {
    for antialias in [false, true] {
        let s = pointing_right(
            &Needle {
                shape: NeedleShape::Taper,
                width: 20,
                tip: 4,
                ..PLAIN
            },
            antialias,
        );
        // Twenty wide at the pivot, four at the rim a hundred pixels out, so
        // sixteen at a quarter of the way and eight at three quarters.
        assert!((15..=17).contains(&tall(&s, 125)), "{}", tall(&s, 125));
        assert!((7..=9).contains(&tall(&s, 175)), "{}", tall(&s, 175));
        assert_eq!(tall(&s, 90), 0, "nothing behind the pivot without a tail");
    }
}

#[test]
fn a_blade_with_no_tip_width_comes_to_a_point() {
    let s = pointing_right(
        &Needle {
            shape: NeedleShape::Taper,
            width: 20,
            ..PLAIN
        },
        false,
    );
    assert!(tall(&s, 198) <= 1, "{}", tall(&s, 198));
    assert!(tall(&s, 110) >= 16);
}

#[test]
fn a_tail_runs_back_past_the_pivot_and_no_further_than_it_says() {
    for shape in [NeedleShape::Bar, NeedleShape::Taper] {
        let s = pointing_right(
            &Needle {
                shape,
                width: 6,
                tip: 6,
                tail: 30,
                ..PLAIN
            },
            false,
        );
        assert!(tall(&s, 80) > 0, "{shape:?}: the tail is missing");
        assert_eq!(tall(&s, 60), 0, "{shape:?}: the tail overran");
        assert!(
            tall(&s, 150) > 0,
            "{shape:?}: the pointer itself is missing"
        );
    }
}

#[test]
fn a_floating_needle_starts_out_from_the_pivot_and_has_no_tail() {
    let s = pointing_right(
        &Needle {
            width: 6,
            inset: 60,
            tail: 30,
            ..PLAIN
        },
        false,
    );
    assert_eq!(tall(&s, 100), 0, "the pivot is clear");
    assert_eq!(tall(&s, 140), 0, "short of where it starts");
    assert_eq!(tall(&s, 80), 0, "no tail");
    assert!(tall(&s, 180) > 0);
}

#[test]
fn a_length_stops_the_needle_short_of_the_rim() {
    let s = pointing_right(
        &Needle {
            width: 4,
            length: 50,
            ..PLAIN
        },
        false,
    );
    assert!(tall(&s, 140) > 0);
    assert_eq!(tall(&s, 160), 0);
}

#[test]
fn an_outline_is_drawn_in_fractions_of_the_length_and_turns_with_the_reading() {
    // An arrowhead: a point at the tip, and a base a fifth of the length
    // either side, half way along.
    let arrow = [(1.0, 0.0), (0.5, 0.2), (0.5, -0.2)];
    let look = Needle {
        shape: NeedleShape::Points,
        points: &arrow,
        ..PLAIN
    };
    let s = pointing_right(&look, false);
    // The base is at x = 150 and forty tall; the tip is at x = 200.
    assert!((38..=41).contains(&tall(&s, 151)), "{}", tall(&s, 151));
    assert!((18..=22).contains(&tall(&s, 175)), "{}", tall(&s, 175));
    assert_eq!(tall(&s, 145), 0, "nothing between the pivot and the base");

    // Pointing up instead, the same arrow is forty wide on row 49.
    let mut up = dial();
    super::needle(&mut up, DIAL, DIAL, 0, 360, 0.0, &look, false);
    let wide = (0..200)
        .filter(|x| colour(&up, *x, 49) != (0, 0, 0))
        .count();
    assert!((38..=41).contains(&wide), "{wide}");
}

#[test]
fn an_outline_of_fewer_than_three_points_draws_nothing() {
    let s = pointing_right(
        &Needle {
            shape: NeedleShape::Points,
            points: &[(0.0, 0.0), (1.0, 0.0)],
            ..PLAIN
        },
        true,
    );
    assert_eq!(count_dial(&s), 0);
}

fn count_dial(s: &MemorySurface) -> usize {
    (0..200).map(|x| tall(s, x)).sum()
}

/// A picture four wide and eight tall: red in its top half, which is the
/// tip end, and blue in its bottom half, with its left column transparent.
fn striped() -> Image {
    let mut pixels = alloc::vec::Vec::new();
    for y in 0..8 {
        for x in 0..4 {
            pixels.push(if x == 0 {
                Color::TRANSPARENT
            } else if y < 4 {
                Color::rgb(255, 0, 0)
            } else {
                Color::rgb(0, 0, 255)
            });
        }
    }
    Image::new(4, 8, pixels).expect("a four by eight picture")
}

#[test]
fn a_picture_is_stretched_from_tail_to_tip_and_turned_with_the_reading() {
    let picture = striped();
    let look = Needle {
        shape: NeedleShape::Image,
        image: Some(&picture),
        width: 16,
        tail: 20,
        length: 80,
        ..PLAIN
    };
    let s = pointing_right(&look, false);
    // A hundred long from twenty behind the pivot to eighty ahead: the tip
    // half is red and the tail half blue, changing at thirty ahead.
    assert_eq!(colour(&s, 170, 102), (255, 0, 0));
    assert_eq!(colour(&s, 140, 102), (255, 0, 0));
    assert_eq!(colour(&s, 120, 102), (0, 0, 255));
    assert_eq!(colour(&s, 85, 102), (0, 0, 255));
    assert_eq!(colour(&s, 185, 100), (0, 0, 0), "past the tip");
    assert_eq!(colour(&s, 75, 100), (0, 0, 0), "past the tail");
    // The picture's left column is transparent. Pointing right, its left is
    // up the glass: four of the sixteen rows, from 92.
    assert_eq!(
        colour(&s, 150, 93),
        (0, 0, 0),
        "a transparent texel painted"
    );
    assert_eq!(colour(&s, 150, 97), (255, 0, 0));
    assert_eq!(colour(&s, 150, 110), (0, 0, 0), "outside its width");
}

#[test]
fn a_smoothed_picture_keeps_its_colours_away_from_its_edges() {
    let picture = striped();
    let s = pointing_right(
        &Needle {
            shape: NeedleShape::Image,
            image: Some(&picture),
            width: 16,
            tail: 20,
            length: 80,
            ..PLAIN
        },
        true,
    );
    assert_eq!(colour(&s, 170, 103), (255, 0, 0));
    assert_eq!(colour(&s, 90, 103), (0, 0, 255));
}

#[test]
fn a_picture_needle_with_no_picture_draws_only_its_hub() {
    let s = pointing_right(
        &Needle {
            shape: NeedleShape::Image,
            width: 16,
            hub: 5,
            ..PLAIN
        },
        false,
    );
    assert!(tall(&s, 100) > 0);
    assert_eq!(tall(&s, 150), 0);
}

#[test]
fn the_hub_takes_its_own_colour_and_the_cap_sits_on_top_of_it() {
    for antialias in [false, true] {
        let s = pointing_right(
            &Needle {
                width: 4,
                color: Color::rgb(255, 255, 255),
                hub: 20,
                hub_color: Color::rgb(0, 255, 0),
                cap: 8,
                cap_color: Color::rgb(0, 0, 255),
                ..PLAIN
            },
            antialias,
        );
        assert_eq!(colour(&s, 100, 100), (0, 0, 255), "the cap is on top");
        assert_eq!(colour(&s, 100, 86), (0, 255, 0), "the hub shows round it");
        assert_eq!(colour(&s, 114, 100), (0, 255, 0), "and over the needle");
        assert_eq!(colour(&s, 150, 100), (255, 255, 255));
    }
}

#[test]
fn every_shape_keeps_inside_the_clip() {
    let picture = striped();
    let arrow = [(1.0, 0.0), (-0.2, 0.2), (-0.2, -0.2)];
    let clip = Rect::new(90, 80, 60, 30);
    for shape in [
        NeedleShape::Bar,
        NeedleShape::Taper,
        NeedleShape::Points,
        NeedleShape::Image,
    ] {
        for antialias in [false, true] {
            let mut s = dial();
            let look = Needle {
                shape,
                width: 24,
                tip: 6,
                tail: 30,
                points: &arrow,
                image: Some(&picture),
                hub: 12,
                cap: 5,
                ..PLAIN
            };
            super::needle(&mut s, DIAL, clip, 0, 360, 0.25, &look, antialias);
            let mut inside = 0;
            for y in 0..200 {
                for x in 0..200 {
                    if colour(&s, x, y) == (0, 0, 0) {
                        continue;
                    }
                    assert!(
                        clip.contains(crate::Point {
                            x: x as i32,
                            y: y as i32
                        }),
                        "{shape:?} aa={antialias} drew at {x},{y}"
                    );
                    inside += 1;
                }
            }
            assert!(inside > 0, "{shape:?} aa={antialias} drew nothing");
        }
    }
}

#[test]
fn a_pivot_part_way_up_the_picture_leaves_the_rest_behind_as_its_tail() {
    let picture = striped();
    // Three quarters of the way down a picture that reaches sixty ahead: the
    // whole of it is eighty long, so twenty is behind the pivot, and it
    // changes colour half way, forty back from the tip.
    let s = pointing_right(
        &Needle {
            shape: NeedleShape::Image,
            image: Some(&picture),
            width: 16,
            length: 60,
            pivot: Some((0.5, 0.75)),
            // Ignored: the pivot says where the tail ends.
            tail: 90,
            ..PLAIN
        },
        false,
    );
    assert_eq!(colour(&s, 150, 102), (255, 0, 0));
    assert_eq!(colour(&s, 125, 102), (255, 0, 0));
    assert_eq!(colour(&s, 115, 102), (0, 0, 255));
    assert_eq!(colour(&s, 85, 102), (0, 0, 255));
    assert_eq!(colour(&s, 165, 100), (0, 0, 0), "past the tip");
    assert_eq!(colour(&s, 75, 100), (0, 0, 0), "past the tail");
}

#[test]
fn a_pivot_off_the_picture_s_centre_line_shifts_it_sideways() {
    let picture = striped();
    // A quarter of the way across a picture sixteen wide: four of it lie to
    // the pointer's left and twelve to its right, which pointing right is
    // rows 96 to 111.
    let s = pointing_right(
        &Needle {
            shape: NeedleShape::Image,
            image: Some(&picture),
            width: 16,
            length: 60,
            pivot: Some((0.25, 0.75)),
            ..PLAIN
        },
        false,
    );
    assert_eq!(colour(&s, 150, 94), (0, 0, 0), "above the picture");
    assert_eq!(colour(&s, 150, 110), (255, 0, 0));
    assert_eq!(colour(&s, 150, 113), (0, 0, 0), "below the picture");
    // And it still turns about the pivot: pointing down, the same picture
    // has its tip sixty below the centre.
    let mut down = dial();
    super::needle(
        &mut down,
        DIAL,
        DIAL,
        0,
        360,
        0.5,
        &Needle {
            shape: NeedleShape::Image,
            image: Some(&picture),
            width: 16,
            length: 60,
            pivot: Some((0.25, 0.75)),
            ..PLAIN
        },
        false,
    );
    assert_ne!(colour(&down, 96, 155), (0, 0, 0), "the tip end is missing");
    assert_eq!(colour(&down, 96, 165), (0, 0, 0), "past the tip");
    assert_ne!(colour(&down, 96, 85), (0, 0, 0), "the tail is missing");
    assert_eq!(colour(&down, 96, 75), (0, 0, 0), "past the tail");
}
