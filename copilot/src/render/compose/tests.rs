// SPDX-License-Identifier: GPL-3.0-only
//! Tests for painting a tree into a surface.

use super::*;

use crate::asset::{AnimTable, ImageTable};
use crate::font::{Font, default_font};
use crate::widget::{Kind, Node};
use crate::{Color, MemorySurface, PixelFormat, Size};
use alloc::vec::Vec;

/// Parsed once per call; the atlas is 683 bytes and parsing is a
/// header read, so a test does not need to cache it.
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

fn surf(w: u32, h: u32) -> MemorySurface {
    MemorySurface::new(Size { w, h }, PixelFormat::Bgrx8888)
}

fn px(s: &MemorySurface, x: usize, y: usize) -> [u8; 4] {
    let o = y * s.stride() + x * 4;
    [
        s.pixels()[o],
        s.pixels()[o + 1],
        s.pixels()[o + 2],
        s.pixels()[o + 3],
    ]
}

fn is_set(s: &MemorySurface, x: usize, y: usize) -> bool {
    px(s, x, y) != [0, 0, 0, 0]
}

fn panel(x: i32, y: i32, w: u32, h: u32, c: Color) -> Node {
    Node {
        rect: Rect::new(x, y, w, h),
        kind: Kind::Panel { background: c },
        visible: true,
        antialias: None,
        lean: 0,
        name: None,
        children: Vec::new(),
        parent: None,
    }
}

#[test]
fn compose_all_paints_the_whole_tree() {
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    t.push(ROOT, panel(1, 1, 2, 2, Color::WHITE)).unwrap();
    let mut s = surf(10, 10);
    compose_all(
        &mut s,
        &t,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
    );
    assert!(is_set(&s, 1, 1) && is_set(&s, 2, 2));
    assert!(!is_set(&s, 0, 0) && !is_set(&s, 3, 3));
}

#[test]
fn children_paint_over_earlier_siblings() {
    // Document order is paint order; that is the only stacking control the
    // scene format offers, so it has to be exact.
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    t.push(ROOT, panel(0, 0, 4, 4, Color::rgb(255, 0, 0)))
        .unwrap();
    t.push(ROOT, panel(0, 0, 4, 4, Color::rgb(0, 0, 255)))
        .unwrap();
    let mut s = surf(10, 10);
    compose_all(
        &mut s,
        &t,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
    );
    assert_eq!(px(&s, 0, 0), [255, 0, 0, 255], "the later sibling wins");
}

#[test]
fn a_child_is_positioned_relative_to_its_parent() {
    let mut t = Tree::new(Rect::new(0, 0, 20, 20));
    let outer = t
        .push(ROOT, panel(5, 5, 10, 10, Color::TRANSPARENT))
        .unwrap();
    t.push(outer, panel(1, 1, 2, 2, Color::WHITE)).unwrap();
    let mut s = surf(20, 20);
    compose_all(
        &mut s,
        &t,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
    );
    assert!(is_set(&s, 6, 6), "child should land at parent + offset");
    assert!(!is_set(&s, 1, 1));
}

#[test]
fn an_invisible_node_and_its_subtree_are_skipped() {
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    let hidden = t.push(ROOT, panel(0, 0, 8, 8, Color::WHITE)).unwrap();
    t.push(hidden, panel(0, 0, 2, 2, Color::WHITE)).unwrap();
    t.set_visible(hidden, false).unwrap();
    let mut s = surf(10, 10);
    compose_all(
        &mut s,
        &t,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
    );
    assert!(!is_set(&s, 0, 0), "a hidden subtree must not paint");
}

#[test]
fn a_fading_node_is_taken_towards_the_fill_behind_it() {
    let grey = Color::rgb(100, 100, 100);
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    let back = t.push(ROOT, panel(0, 0, 10, 10, grey)).unwrap();
    let group = t.push(back, panel(0, 0, 4, 4, Color::TRANSPARENT)).unwrap();
    t.push(group, panel(0, 0, 2, 2, Color::WHITE)).unwrap();
    let shot = |t: &Tree| {
        let mut s = surf(10, 10);
        compose_all(
            &mut s,
            t,
            res(&ImageTable::new(), &AnimTable::new(), &font()),
        );
        (px(&s, 0, 0)[0], px(&s, 6, 6)[0])
    };
    assert_eq!(shot(&t), (255, 100));

    t.clear_damage();
    t.set_opacity(group, 128).unwrap();
    assert!(!t.damage().is_empty(), "a change of opacity repaints");
    let (ink, beside) = shot(&t);
    assert!((170..=185).contains(&ink), "half way to the grey: {ink}");
    assert_eq!(beside, 100, "nothing outside the node is touched");

    t.set_opacity(group, 0).unwrap();
    assert_eq!(shot(&t), (100, 100), "at nothing it is not drawn");
    t.set_opacity(group, 255).unwrap();
    assert_eq!(shot(&t), (255, 100));
    assert_eq!(t.opacity(group), 255);
}

#[test]
fn compose_repaints_only_the_damaged_region() {
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    t.push(ROOT, panel(0, 0, 10, 10, Color::WHITE)).unwrap();
    t.clear_damage();

    let mut d = Damage::new();
    d.add(Rect::new(0, 0, 3, 3));
    let mut s = surf(10, 10);
    compose(
        &mut s,
        &t,
        &d,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
    );

    assert!(is_set(&s, 2, 2));
    assert!(!is_set(&s, 3, 0), "outside the damage must stay untouched");
}

#[test]
fn a_widget_straddling_two_damage_rects_is_drawn_in_both_and_only_both() {
    // Drawing it once against the union would repaint the gap between
    // them, and the gap may hold a widget that was never dirty.
    let mut t = Tree::new(Rect::new(0, 0, 20, 4));
    t.push(ROOT, panel(0, 0, 20, 4, Color::WHITE)).unwrap();
    t.clear_damage();

    let mut d = Damage::new();
    d.add(Rect::new(0, 0, 2, 2));
    d.add(Rect::new(10, 0, 2, 2));
    let mut s = surf(20, 4);
    compose(
        &mut s,
        &t,
        &d,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
    );

    assert!(is_set(&s, 0, 0) && is_set(&s, 10, 0));
    assert!(!is_set(&s, 5, 0), "the gap between them must stay clear");
}

#[test]
fn empty_damage_paints_nothing() {
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    t.push(ROOT, panel(0, 0, 10, 10, Color::WHITE)).unwrap();
    t.clear_damage();
    let mut s = surf(10, 10);
    compose(
        &mut s,
        &t,
        &Damage::new(),
        res(&ImageTable::new(), &AnimTable::new(), &font()),
    );
    assert!(!is_set(&s, 0, 0));
}

#[test]
fn a_child_may_escape_its_parents_rectangle() {
    // Nothing clips a child to its parent; only the surface and the damage
    // rectangle clip. A widget deliberately hanging outside its container
    // is a normal thing to want.
    let mut t = Tree::new(Rect::new(0, 0, 20, 20));
    let outer = t.push(ROOT, panel(0, 0, 2, 2, Color::TRANSPARENT)).unwrap();
    t.push(outer, panel(0, 0, 10, 10, Color::WHITE)).unwrap();
    let mut s = surf(20, 20);
    compose_all(
        &mut s,
        &t,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
    );
    assert!(is_set(&s, 5, 5), "the child should not be clipped to 2x2");
}

#[test]
fn a_tree_deeper_than_the_damage_set_still_terminates() {
    let mut t = Tree::new(Rect::new(0, 0, 40, 40));
    let mut p = ROOT;
    for _ in 0..30 {
        p = t.push(p, panel(1, 1, 30, 30, Color::TRANSPARENT)).unwrap();
    }
    t.push(p, panel(0, 0, 1, 1, Color::WHITE)).unwrap();
    let mut s = surf(40, 40);
    compose_all(
        &mut s,
        &t,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
    );
    // Thirty offsets of one pixel each put the leaf at 30,30, and only
    // a walk that reached the bottom paints it.
    assert!(is_set(&s, 30, 30), "the deepest node was never reached");
    assert!(!is_set(&s, 29, 29) && !is_set(&s, 31, 31));
}
