// SPDX-License-Identifier: GPL-3.0-only
//! Tests for cuts, slides and wipes.

use super::*;
use crate::asset::{AnimTable, ImageTable};
use crate::font::{Font, default_font};
use crate::widget::{Kind, Node, ROOT};
use crate::{Color, MemorySurface, PixelFormat, Size};
use alloc::vec::Vec;

const W: u32 = 20;
const H: u32 = 10;

/// A tree that is one solid colour over the whole display.
fn solid(c: Color) -> Tree {
    let mut t = Tree::new(Rect::new(0, 0, W, H));
    t.push(
        ROOT,
        Node {
            rect: Rect::new(0, 0, W, H),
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

const RED: Color = Color::rgb(255, 0, 0);
const BLUE: Color = Color::rgb(0, 0, 255);

fn run(kind: Transition, t: f32) -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888);
    let font: Font<'static> = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    transition(&mut s, &solid(RED), res, &solid(BLUE), res, kind, t);
    s
}

/// The colour at (x, y) as (r, g, b).
fn at(s: &MemorySurface, x: usize, y: usize) -> (u8, u8, u8) {
    let o = y * s.stride() + x * 4;
    (s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o])
}

fn is_red(s: &MemorySurface, x: usize, y: usize) -> bool {
    at(s, x, y) == (255, 0, 0)
}

fn is_blue(s: &MemorySurface, x: usize, y: usize) -> bool {
    at(s, x, y) == (0, 0, 255)
}

/// Whether every pixel belongs to one scene or the other.
fn covered(s: &MemorySurface) -> bool {
    (0..H as usize).all(|y| (0..W as usize).all(|x| is_red(s, x, y) || is_blue(s, x, y)))
}

#[test]
fn every_transition_starts_on_the_old_scene_and_ends_on_the_new() {
    for kind in [
        Transition::Cut,
        Transition::Slide(Edge::Left),
        Transition::Slide(Edge::Right),
        Transition::Slide(Edge::Up),
        Transition::Slide(Edge::Down),
        Transition::Wipe(Edge::Left),
        Transition::Wipe(Edge::Right),
        Transition::Wipe(Edge::Up),
        Transition::Wipe(Edge::Down),
    ] {
        let start = run(kind, 0.0);
        assert!(
            is_red(&start, 0, 0) && is_red(&start, 19, 9),
            "{kind:?} at 0"
        );
        let end = run(kind, 1.0);
        assert!(is_blue(&end, 0, 0) && is_blue(&end, 19, 9), "{kind:?} at 1");
    }
}

#[test]
fn a_transition_in_progress_leaves_no_gap_between_the_two_scenes() {
    // The bug a seam looks like: one column of whatever was on the screen
    // before, showing between the outgoing and incoming scenes.
    for kind in [
        Transition::Slide(Edge::Left),
        Transition::Slide(Edge::Right),
        Transition::Slide(Edge::Up),
        Transition::Slide(Edge::Down),
        Transition::Wipe(Edge::Left),
        Transition::Wipe(Edge::Right),
        Transition::Wipe(Edge::Up),
        Transition::Wipe(Edge::Down),
    ] {
        for step in 1..10 {
            let s = run(kind, step as f32 / 10.0);
            assert!(covered(&s), "{kind:?} left a gap at t={step}/10");
        }
    }
}

#[test]
fn a_wipe_uncovers_the_new_scene_from_the_edge_it_names() {
    let s = run(Transition::Wipe(Edge::Left), 0.5);
    assert!(is_blue(&s, 0, 5), "the left edge should be the new scene");
    assert!(is_red(&s, 19, 5), "the right edge should still be the old");

    let s = run(Transition::Wipe(Edge::Up), 0.5);
    assert!(is_blue(&s, 10, 0), "the top should be the new scene");
    assert!(is_red(&s, 10, 9), "the bottom should still be the old");
}

#[test]
fn a_slide_brings_the_new_scene_in_from_the_edge_it_names() {
    let s = run(Transition::Slide(Edge::Left), 0.5);
    assert!(is_blue(&s, 0, 5), "the new scene enters from the left");
    assert!(is_red(&s, 19, 5), "the old scene is still leaving right");

    let s = run(Transition::Slide(Edge::Down), 0.5);
    assert!(is_blue(&s, 10, 9), "the new scene enters from the bottom");
    assert!(is_red(&s, 10, 0));
}

#[test]
fn a_cut_shows_the_old_scene_until_it_is_finished() {
    assert!(is_red(&run(Transition::Cut, 0.99), 10, 5));
    assert!(is_blue(&run(Transition::Cut, 1.0), 10, 5));
}

#[test]
fn a_progress_outside_the_range_is_clamped_rather_than_extrapolated() {
    // A caller with a stalled clock must not slide a scene off-screen.
    assert!(is_red(&run(Transition::Slide(Edge::Left), -5.0), 10, 5));
    assert!(is_blue(&run(Transition::Slide(Edge::Left), 5.0), 10, 5));
    assert!(is_red(&run(Transition::Wipe(Edge::Left), f32::NAN), 10, 5));
}

#[test]
fn the_names_a_rig_file_uses_round_trip() {
    assert_eq!(Transition::parse("cut"), Some(Transition::Cut));
    assert_eq!(
        Transition::parse("slide-left"),
        Some(Transition::Slide(Edge::Left))
    );
    assert_eq!(
        Transition::parse("wipe-down"),
        Some(Transition::Wipe(Edge::Down))
    );
    assert_eq!(Transition::parse("slide"), None, "a slide needs an edge");
    assert_eq!(Transition::parse("cut-left"), None, "a cut has no edge");
    assert_eq!(Transition::parse("fade"), None);
    assert_eq!(Transition::parse("wipe-sideways"), None);
}
