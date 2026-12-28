// SPDX-License-Identifier: GPL-3.0-only
//! Tests that drawing stays inside its clip.

use super::tests_support::*;
use super::*;
use crate::Color;
use crate::asset::{AnimTable, ImageTable};
use crate::font::{Font, default_font};

fn font() -> Font<'static> {
    default_font()
}

/// Empty tables plus the built-in font, which is what most tests need.
fn res<'a>(images: &'a ImageTable, anims: &'a AnimTable, font: &'a Font<'a>) -> Resources<'a> {
    Resources {
        images,
        anims,
        font,
        menus: &[],
        fonts: &[],
    }
}

#[test]
fn a_frame_partly_outside_the_clip_stays_inside_it() {
    // stroke_rect clips to the surface, not to the damage rectangle, so a
    // frame drawn with it during a partial repaint would erase neighbours
    // that were never dirty.
    let mut s = surf(10, 10);
    let k = Kind::Frame {
        color: Color::WHITE,
        width: 1,
        radius: 0,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 10, 10),
        Rect::new(0, 0, 3, 3),
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert!(is_set(&s, 0, 0));
    assert!(!is_set(&s, 9, 0), "the far edge is outside the clip");
    assert!(!is_set(&s, 0, 9));
}
