// SPDX-License-Identifier: GPL-3.0-only
//! Tests for where a turned widget's pixels land and what it keeps.

use super::*;
use crate::Color;
use crate::widget::{Kind, Node, ROOT};

fn panel(rect: Rect) -> Node {
    Node {
        rect,
        kind: Kind::Panel {
            background: Color::WHITE,
        },
        visible: true,
        antialias: None,
        lean: 0,
        name: None,
        children: Vec::new(),
        parent: None,
    }
}

fn turn(degrees: i16, contents: bool) -> Turn {
    Turn { degrees, contents }
}

#[test]
fn a_quarter_turn_swaps_the_sides_of_the_box_about_its_centre() {
    let at = Rect::new(100, 50, 60, 20);
    let turned = Spin::of(at, 90).bounds(at);
    // One pixel more all round than the box turned: 20 wide and 60 tall.
    assert_eq!(turned, Rect::new(119, 29, 22, 62));
    assert_eq!(Spin::of(at, 0).bounds(at), at.inset(-1));
    assert_eq!(Spin::of(at, 360).bounds(at), at.inset(-1));
    assert_eq!(Spin::of(at, 180).bounds(at), at.inset(-1));
    assert_eq!(Spin::of(at, -90).bounds(at), turned);
}

#[test]
fn a_part_of_the_box_is_followed_to_where_the_turn_puts_it() {
    let at = Rect::new(0, 0, 100, 100);
    // The top left corner, a quarter turn clockwise, is the top right.
    let corner = Spin::of(at, 90).bounds(Rect::new(0, 0, 10, 10));
    assert_eq!(corner, Rect::new(89, -1, 12, 12));
    let slanted = Spin::of(at, 45).bounds(Rect::new(0, 0, 10, 10));
    assert!(slanted.left() >= 40 && slanted.right() <= 60, "{slanted:?}");
    assert!(slanted.top() < -15 && slanted.bottom() <= 0, "{slanted:?}");
}

#[test]
fn a_turned_widget_keeps_a_picture_and_gives_it_up_when_it_stands_again() {
    let mut t = Tree::new(Rect::new(0, 0, 200, 200));
    let id = t.push(ROOT, panel(Rect::new(50, 80, 60, 20))).unwrap();
    assert!(t.turn(id).is_none());
    assert_eq!(t.turn_memory(), 0);
    t.set_turn(id, turn(20, false)).unwrap();
    assert_eq!(t.turn(id), turn(20, false));
    assert_eq!(t.turn_memory(), 60 * 20 * 4);
    t.set_turn(id, Turn::default()).unwrap();
    assert_eq!(t.turn_memory(), 0);
    assert!(t.set_turn(NodeId(99), turn(5, false)).is_none());
}

#[test]
fn turning_a_widget_marks_where_it_stood_and_where_it_lands() {
    let mut t = Tree::new(Rect::new(0, 0, 200, 200));
    let at = Rect::new(50, 80, 60, 20);
    let id = t.push(ROOT, panel(at)).unwrap();
    t.clear_damage();
    t.set_turn(id, turn(90, false)).unwrap();
    let dirty = t.damage().bounds().unwrap();
    assert!(dirty.contains_rect(at), "{dirty:?}");
    assert!(dirty.contains_rect(Rect::new(70, 60, 20, 60)), "{dirty:?}");

    // Moved, it marks the turned box it left and the one it arrives in.
    t.clear_damage();
    t.set_rect(id, at.translate(40, 0)).unwrap();
    let dirty = t.damage().bounds().unwrap();
    assert!(dirty.contains_rect(Rect::new(70, 60, 60, 60)), "{dirty:?}");
    assert!(!dirty.contains_rect(at.translate(40, 0)), "{dirty:?}");
}

#[test]
fn a_change_inside_a_group_that_turns_its_contents_is_marked_where_it_shows() {
    let mut t = Tree::new(Rect::new(0, 0, 300, 300));
    let group = t.push(ROOT, panel(Rect::new(100, 100, 100, 100))).unwrap();
    let inside = t.push(group, panel(Rect::new(0, 0, 10, 10))).unwrap();
    t.set_turn(group, turn(90, true)).unwrap();
    t.clear_damage();
    t.touch(inside).unwrap();
    assert_eq!(t.damage().bounds(), Some(Rect::new(189, 99, 12, 12)));

    // Without its contents the group turns alone, and the child is where
    // it always was.
    t.set_turn(group, turn(90, false)).unwrap();
    t.clear_damage();
    t.touch(inside).unwrap();
    assert_eq!(t.damage().bounds(), Some(Rect::new(100, 100, 10, 10)));
}

#[test]
fn a_widget_too_large_for_a_picture_is_left_standing() {
    let mut t = Tree::new(Rect::new(0, 0, 4000, 4000));
    let at = Rect::new(0, 0, 2000, 2000);
    let id = t.push(ROOT, panel(at)).unwrap();
    t.set_turn(id, turn(30, false)).unwrap();
    assert_eq!(t.turn_memory(), 0);
    assert!(t.take_picture(id).is_none());
    t.clear_damage();
    t.touch(id).unwrap();
    assert_eq!(t.damage().bounds(), Some(at));
}
