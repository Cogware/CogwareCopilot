// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the bezel and the dial face.

use super::*;
use crate::{MemorySurface, PixelFormat, Size};

const SIDE: u32 = 100;
const FULL: Rect = Rect::new(0, 0, SIDE, SIDE);
const UNPAINTED: (u8, u8, u8) = (1, 2, 3);

fn surf() -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: SIDE, h: SIDE }, PixelFormat::Bgrx8888);
    s.clear(Color::rgb(1, 2, 3));
    s
}

fn px(s: &MemorySurface, x: usize, y: usize) -> (u8, u8, u8) {
    let o = y * s.stride() + x * 4;
    let p = &s.pixels()[o..o + 4];
    (p[2], p[1], p[0])
}

fn ring() -> Bezel {
    Bezel {
        thickness: 20,
        light: Color::WHITE,
        dark: Color::BLACK,
        from: 315,
    }
}

fn face(recess: u32) -> Dial {
    Dial {
        color: Color::rgb(200, 200, 200),
        edge: Color::rgb(100, 100, 100),
        recess,
        recess_color: Color::BLACK,
        from: 315,
    }
}

#[test]
fn a_bezel_paints_its_ring_and_nothing_else() {
    let mut s = surf();
    bezel(&mut s, FULL, FULL, &ring(), true);
    assert_eq!(px(&s, 50, 50), UNPAINTED, "the hole");
    assert_eq!(px(&s, 50, 25), UNPAINTED, "just inside the hole");
    assert_eq!(px(&s, 1, 1), UNPAINTED, "the corner outside the circle");
    assert_ne!(px(&s, 50, 10), UNPAINTED, "the ring");
}

#[test]
fn a_bezel_is_lit_from_the_top_left_and_rounded_across() {
    let mut s = surf();
    bezel(&mut s, FULL, FULL, &ring(), true);
    // Along the diagonal: the outer half catches the light at the top-left
    // and loses it at the bottom-right, and the inner half does the reverse.
    let (outer_lit, inner_lit) = (px(&s, 18, 18).0, px(&s, 28, 28).0);
    let (outer_far, inner_far) = (px(&s, 81, 81).0, px(&s, 71, 71).0);
    assert!(
        outer_lit > 200 && inner_far > 200,
        "{outer_lit} {inner_far}"
    );
    assert!(inner_lit < 60 && outer_far < 60, "{inner_lit} {outer_far}");
    // Square on to the light's direction it is neither.
    let side = px(&s, 85, 15).0;
    assert!((100..160).contains(&side), "{side}");
}

#[test]
fn a_dial_shades_from_its_centre_to_its_edge() {
    let mut s = surf();
    dial(&mut s, FULL, FULL, &face(0), true);
    assert_eq!(px(&s, 50, 50).0, 200);
    let near_edge = px(&s, 97, 50).0;
    assert!((100..=112).contains(&near_edge), "{near_edge}");
    assert!(px(&s, 75, 50).0 < 200 && px(&s, 75, 50).0 > near_edge);
    assert_eq!(px(&s, 1, 1), UNPAINTED);
}

#[test]
fn a_rim_shadow_falls_on_the_top_left_of_the_face() {
    let (mut plain, mut shadowed) = (surf(), surf());
    dial(&mut plain, FULL, FULL, &face(0), true);
    dial(&mut shadowed, FULL, FULL, &face(10), true);
    assert!(px(&shadowed, 20, 20).0 < px(&plain, 20, 20).0 / 2);
    assert_eq!(px(&shadowed, 80, 80), px(&plain, 80, 80));
    assert_eq!(px(&shadowed, 50, 50), px(&plain, 50, 50));
}

#[test]
fn moving_the_light_moves_the_highlight_and_the_shadow_with_it() {
    // From the right: what the top-left did before, the right-hand side does.
    let mut s = surf();
    let from_right = Bezel { from: 90, ..ring() };
    bezel(&mut s, FULL, FULL, &from_right, true);
    let (outer_lit, outer_far) = (px(&s, 96, 50).0, px(&s, 3, 50).0);
    assert!(outer_lit > 200 && outer_far < 60, "{outer_lit} {outer_far}");
    let top = px(&s, 50, 3).0;
    assert!((100..160).contains(&top), "{top}");

    let (mut plain, mut shadowed) = (surf(), surf());
    dial(&mut plain, FULL, FULL, &face(0), true);
    let lit = Dial {
        from: 90,
        ..face(10)
    };
    dial(&mut shadowed, FULL, FULL, &lit, true);
    assert!(px(&shadowed, 92, 50).0 < px(&plain, 92, 50).0 / 2);
    assert_eq!(px(&shadowed, 8, 50), px(&plain, 8, 50));
}

#[test]
fn a_hard_edge_writes_only_whole_pixels() {
    let mut s = surf();
    let look = Dial {
        edge: Color::rgb(200, 200, 200),
        ..face(0)
    };
    dial(&mut s, FULL, FULL, &look, false);
    for y in 0..SIDE as usize {
        for x in 0..SIDE as usize {
            let p = px(&s, x, y);
            assert!(p == UNPAINTED || p == (200, 200, 200), "{p:?} at {x},{y}");
        }
    }
}

#[test]
fn a_partial_repaint_matches_the_same_pixels_of_a_whole_one() {
    let clip = Rect::new(13, 7, 41, 58);
    for part in 0..2 {
        let (mut whole, mut some) = (surf(), surf());
        for (s, c) in [(&mut whole, FULL), (&mut some, clip)] {
            if part == 0 {
                bezel(s, FULL, c, &ring(), true);
            } else {
                dial(s, FULL, c, &face(8), true);
            }
        }
        for y in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                let inside = clip.contains(crate::Point { x, y });
                let want = if inside {
                    px(&whole, x as usize, y as usize)
                } else {
                    UNPAINTED
                };
                assert_eq!(px(&some, x as usize, y as usize), want, "at {x},{y}");
            }
        }
    }
}

#[test]
fn degenerate_boxes_and_sizes_draw_nothing_and_do_not_panic() {
    let mut s = surf();
    let thick = Bezel {
        thickness: u32::MAX,
        ..ring()
    };
    bezel(&mut s, FULL, FULL, &thick, true);
    assert_ne!(
        px(&s, 50, 50),
        UNPAINTED,
        "a ring wider than the dial is a disc"
    );
    for at in [
        Rect::new(0, 0, 0, 0),
        Rect::new(-500, -500, 16_384, 16_384),
        Rect::new(i32::MAX - 4, 3, 9, 9),
    ] {
        bezel(&mut s, at, FULL, &ring(), true);
        dial(&mut s, at, FULL, &face(u32::MAX), true);
    }
}
