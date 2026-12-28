// SPDX-License-Identifier: GPL-3.0-only
//! Tests for cutting what is drawn to an outline.

use super::*;
use crate::render::fill_rect;
use crate::widget::outline::Outline;
use crate::{MemorySurface, PixelFormat, Size};

const AT: Rect = Rect::new(6, 5, 50, 40);
const INK: Color = Color::rgb(255, 255, 255);

fn surf() -> MemorySurface {
    MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888)
}

/// Fill the whole surface through a cut to `kind`'s outline in [`AT`].
fn flooded(kind: &Kind, smooth: bool) -> MemorySurface {
    let mut s = surf();
    let mut cut = Cut::new(&mut s, kind, AT, smooth);
    fill_rect(&mut cut, Rect::new(0, 0, 64, 64), INK);
    s
}

/// `kind` drawn by its own fill, with hard edges.
fn drawn(kind: &Kind) -> MemorySurface {
    let mut s = surf();
    let (images, anims, font) = (
        crate::asset::ImageTable::new(),
        crate::asset::AnimTable::new(),
        crate::font::default_font(),
    );
    let res = crate::render::Resources {
        images: &images,
        anims: &anims,
        font: &font,
        fonts: &[],
        menus: &[],
    };
    crate::render::draw_kind(&mut s, kind, AT, Rect::new(0, 0, 64, 64), res, false);
    s
}

fn lit(s: &MemorySurface, x: i32, y: i32) -> bool {
    let o = y as usize * s.stride() + x as usize * 4;
    s.pixels()[o..o + 3] != [0, 0, 0]
}

#[test]
fn a_plain_widget_cuts_to_its_box() {
    let s = flooded(&Kind::Panel { background: INK }, false);
    for y in 0..64 {
        for x in 0..64 {
            assert_eq!(lit(&s, x, y), AT.contains(crate::Point { x, y }), "{x},{y}");
        }
    }
}

#[test]
fn a_rounded_box_and_an_outline_cut_exactly_where_their_own_fill_reaches() {
    let rounded = Kind::RoundRect {
        background: INK,
        outline: Outline::boxed(12),
    };
    let arrow = Kind::Polygon {
        color: INK,
        rim: Default::default(),
        outline: Outline {
            points: alloc::vec![(0.5, 0.0), (1.0, 0.6), (0.7, 0.6), (0.7, 1.0), (0.0, 1.0)],
            radius: 0,
            corners: alloc::vec::Vec::new(),
            smooth: false,
        },
    };
    let cut_corner = Kind::Polygon {
        color: INK,
        rim: Default::default(),
        outline: Outline {
            points: alloc::vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
            radius: 9,
            corners: alloc::vec::Vec::new(),
            smooth: false,
        },
    };
    for kind in [rounded, arrow, cut_corner] {
        let (cut, own) = (flooded(&kind, false), drawn(&kind));
        assert!(cut.pixels() == own.pixels(), "{kind:?}");
    }
}

#[test]
fn a_frame_cuts_to_its_rounded_corners() {
    let frame = Kind::Frame {
        color: INK,
        width: 1,
        radius: 15,
    };
    let s = flooded(&frame, false);
    assert!(!lit(&s, AT.left(), AT.top()), "the corner is outside");
    assert!(lit(&s, AT.left() + 25, AT.top()) && lit(&s, AT.left(), AT.top() + 20));
}

#[test]
fn every_way_of_drawing_a_row_is_cut_alike() {
    let kind = Kind::RoundRect {
        background: INK,
        outline: Outline::boxed(14),
    };
    let row = [INK; 64];
    let mut ways = [surf(), surf(), surf(), surf()];
    for (i, s) in ways.iter_mut().enumerate() {
        let mut cut = Cut::new(s, &kind, AT, false);
        for y in 0..64 {
            match i {
                0 => cut.fill_span(0, y, 64, INK),
                1 => cut.blit_span(0, y, &row),
                2 => cut.blend_span(0, y, &row),
                _ => cut.blend_run(0, y, 64, INK),
            }
        }
    }
    for s in &ways[1..] {
        assert!(s.pixels() == ways[0].pixels());
    }
}

#[test]
fn a_run_that_starts_inside_keeps_its_own_pixels() {
    // The cut must hand on the part of the run that is inside, not the
    // start of it.
    let mut s = surf();
    let mut cut = Cut::new(&mut s, &Kind::Panel { background: INK }, AT, false);
    let mut row = [Color::rgb(0, 0, 0); 20];
    row[8] = Color::rgb(255, 0, 0);
    cut.blit_span(0, 10, &row);
    let o = 10 * s.stride() + 8 * 4;
    assert_eq!(s.pixels()[o + 2], 255, "pixel 8 of the run lands at x = 8");
    assert!(!lit(&s, 5, 10), "and what is left of the box is dropped");
}
