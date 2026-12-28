// SPDX-License-Identifier: GPL-3.0-only
//! Fixtures shared by the transition tests.

use super::*;
use crate::asset::{AnimTable, ImageTable};
use crate::font::default_font;
use crate::widget::{Kind, Node, ROOT};
use crate::{Color, MemorySurface};
use alloc::vec::Vec;

pub const RED: Color = Color::rgb(255, 0, 0);
pub const BLUE: Color = Color::rgb(0, 0, 255);

/// A tree that is one solid colour over `size`.
pub fn solid(c: Color, w: u32, h: u32) -> Tree {
    let mut t = Tree::new(Rect::new(0, 0, w, h));
    t.push(
        ROOT,
        Node {
            rect: Rect::new(0, 0, w, h),
            kind: Kind::Panel { background: c },
            visible: true,
            antialias: None,
            lean: 0,
            name: None,
            children: Vec::new(),
            parent: None,
        },
    )
    .unwrap();
    t
}

/// Run a transition from red to blue into an existing surface.
pub fn run_into(s: &mut MemorySurface, kind: Transition, t: f32) {
    let size = s.size();
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    transition(
        s,
        &solid(RED, size.w, size.h),
        res,
        &solid(BLUE, size.w, size.h),
        res,
        kind,
        t,
    );
}

pub fn is_red_at(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    (s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o]) == (255, 0, 0)
}

pub fn is_blue_at(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    (s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o]) == (0, 0, 255)
}
