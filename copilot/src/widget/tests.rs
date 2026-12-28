// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the tree: damage, paths, and what `push` and `touch` promise.

use super::*;

mod chart;

fn tree() -> Tree {
    let mut t = Tree::new(Rect::new(0, 0, 200, 100));
    t.clear_damage(); // ignore the initial full-screen mark
    t
}

fn panel(x: i32, y: i32, w: u32, h: u32) -> Node {
    Node {
        rect: Rect::new(x, y, w, h),
        kind: Kind::Panel {
            background: Color::WHITE,
        },
        visible: true,
        antialias: None,
        lean: 0,
        name: None,
        children: alloc::vec::Vec::new(),
        parent: None,
    }
}

#[test]
fn a_new_tree_marks_everything_dirty() {
    // There is no previous frame for anything to be unchanged against.
    let t = Tree::new(Rect::new(0, 0, 40, 30));
    assert_eq!(t.damage().bounds(), Some(Rect::new(0, 0, 40, 30)));
}

#[test]
fn a_pushed_node_is_dirty_because_it_has_never_been_painted() {
    let mut t = tree();
    t.push(ROOT, panel(10, 10, 5, 5)).unwrap();
    assert_eq!(t.damage().bounds(), Some(Rect::new(10, 10, 5, 5)));
}

#[test]
fn pushing_to_a_missing_parent_fails_rather_than_panicking() {
    let mut t = tree();
    assert!(t.push(NodeId(99), panel(0, 0, 1, 1)).is_none());
}

#[test]
fn child_coordinates_are_relative_to_the_parent() {
    let mut t = tree();
    let outer = t.push(ROOT, panel(10, 20, 100, 50)).unwrap();
    let inner = t.push(outer, panel(5, 5, 10, 10)).unwrap();
    assert_eq!(t.absolute_rect(inner), Some(Rect::new(15, 25, 10, 10)));
}

#[test]
fn moving_a_node_dirties_where_it_was_and_where_it_went() {
    // Marking only the destination leaves a trail of the widget behind as
    // it moves; it is the most common dirty-rectangle bug there is.
    let mut t = tree();
    let n = t.push(ROOT, panel(0, 0, 10, 10)).unwrap();
    t.clear_damage();
    t.set_rect(n, Rect::new(100, 0, 10, 10)).unwrap();
    let b = t.damage().bounds().unwrap();
    assert!(
        b.contains_rect(Rect::new(0, 0, 10, 10)),
        "old position lost"
    );
    assert!(
        b.contains_rect(Rect::new(100, 0, 10, 10)),
        "new position lost"
    );
}

#[test]
fn a_move_that_changes_nothing_dirties_nothing() {
    let mut t = tree();
    let n = t.push(ROOT, panel(3, 3, 4, 4)).unwrap();
    t.clear_damage();
    t.set_rect(n, Rect::new(3, 3, 4, 4)).unwrap();
    assert!(t.damage().is_empty());
}

#[test]
fn hiding_dirties_so_what_was_underneath_repaints() {
    let mut t = tree();
    let n = t.push(ROOT, panel(1, 2, 3, 4)).unwrap();
    t.clear_damage();
    t.set_visible(n, false).unwrap();
    assert_eq!(t.damage().bounds(), Some(Rect::new(1, 2, 3, 4)));
}

#[test]
fn a_redundant_visibility_change_dirties_nothing() {
    let mut t = tree();
    let n = t.push(ROOT, panel(1, 2, 3, 4)).unwrap();
    t.clear_damage();
    t.set_visible(n, true).unwrap();
    assert!(t.damage().is_empty());
}

#[test]
fn a_moved_child_dirties_in_screen_space_not_parent_space() {
    // The damage set is consumed by the compositor, which works in screen
    // coordinates; handing it parent-relative rectangles would repaint the
    // wrong part of the display.
    let mut t = tree();
    let outer = t.push(ROOT, panel(50, 50, 100, 40)).unwrap();
    let inner = t.push(outer, panel(0, 0, 10, 10)).unwrap();
    t.clear_damage();
    t.set_rect(inner, Rect::new(20, 0, 10, 10)).unwrap();
    let b = t.damage().bounds().unwrap();
    assert!(b.contains_rect(Rect::new(50, 50, 10, 10)));
    assert!(b.contains_rect(Rect::new(70, 50, 10, 10)));
}

#[test]
fn nodes_can_be_found_by_name() {
    let mut t = tree();
    let mut n = panel(0, 0, 1, 1);
    n.name = Some("speedo".into());
    let id = t.push(ROOT, n).unwrap();
    assert_eq!(t.find("speedo"), Some(id));
    assert_eq!(t.find("absent"), None);
}

#[test]
fn setting_a_kind_dirties_the_node() {
    let mut t = tree();
    let n = t.push(ROOT, panel(2, 2, 6, 6)).unwrap();
    t.clear_damage();
    t.set_kind(
        n,
        Kind::Frame {
            color: Color::BLACK,
            width: 1,
            radius: 0,
        },
    )
    .unwrap();
    assert_eq!(t.damage().bounds(), Some(Rect::new(2, 2, 6, 6)));
}

#[test]
fn a_changed_reading_dirties_and_an_unchanged_one_does_not() {
    // Live data arrives every frame whether or not it moved; repainting a
    // gauge that reads the same is the cost this check saves.
    let mut t = tree();
    let mut bar = panel(2, 2, 6, 6);
    bar.kind = Kind::Bar {
        value: 0.25,
        fill: Color::WHITE,
        track: Color::BLACK,
        zones: alloc::vec::Vec::new(),
        vertical: false,
    };
    let n = t.push(ROOT, bar).unwrap();
    t.clear_damage();
    t.set_reading(n, 0.25).unwrap();
    assert!(t.damage().is_empty(), "same reading, no repaint");
    t.set_reading(n, 0.75).unwrap();
    assert_eq!(t.damage().bounds(), Some(Rect::new(2, 2, 6, 6)));
    assert_eq!(t.get(n).unwrap().kind.reading(), Some(0.75));
    // A panel has nothing to read, and says so rather than pretending.
    let p = t.push(ROOT, panel(0, 0, 1, 1)).unwrap();
    assert!(t.set_reading(p, 0.5).is_none());
    assert!(t.set_text(p, "x").is_none());
}

#[test]
fn deep_nesting_accumulates_offsets_without_hanging() {
    let mut t = tree();
    let mut parent = ROOT;
    for _ in 0..50 {
        parent = t.push(parent, panel(1, 1, 100, 100)).unwrap();
    }
    assert_eq!(t.absolute_rect(parent).unwrap().left(), 50);
}

#[test]
fn stepping_a_pager_whose_page_is_out_of_range_does_not_overflow() {
    // `set_kind` can put any page on a pager, so stepping forwards from
    // the largest one must refuse rather than add one to it.
    let mut t = tree();
    let mut pager = panel(0, 0, 10, 10);
    pager.kind = Kind::Pager {
        page: u32::MAX,
        axis: Axis::Horizontal,
        wrap: false,
        swipe: true,
        slide: 0,
    };
    let id = t.push(ROOT, pager).unwrap();
    t.push(id, panel(0, 0, 10, 10)).unwrap();
    assert_eq!(t.step_page(id, true), None);
}

#[test]
fn the_root_has_no_document_path() {
    // ROOT is the canvas, not a node in the file.
    let t = Tree::new(Rect::new(0, 0, 10, 10));
    assert_eq!(t.document_path(ROOT), None);
}

#[test]
fn the_documents_root_node_is_the_empty_path() {
    // It is reached by the key "root", not by a child index.
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    let doc_root = t.push(ROOT, panel(0, 0, 1, 1)).unwrap();
    assert_eq!(t.document_path(doc_root), Some(alloc::vec![]));
}

#[test]
fn a_child_is_its_index() {
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    let doc_root = t.push(ROOT, panel(0, 0, 1, 1)).unwrap();
    let a = t.push(doc_root, panel(0, 0, 1, 1)).unwrap();
    let b = t.push(doc_root, panel(0, 0, 1, 1)).unwrap();
    assert_eq!(t.document_path(a), Some(alloc::vec![0]));
    assert_eq!(t.document_path(b), Some(alloc::vec![1]));
}

#[test]
fn nesting_accumulates_indices_outermost_first() {
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    let doc_root = t.push(ROOT, panel(0, 0, 1, 1)).unwrap();
    t.push(doc_root, panel(0, 0, 1, 1)).unwrap();
    let second = t.push(doc_root, panel(0, 0, 1, 1)).unwrap();
    let deep = t.push(second, panel(0, 0, 1, 1)).unwrap();
    let deeper = t.push(deep, panel(0, 0, 1, 1)).unwrap();
    assert_eq!(t.document_path(deeper), Some(alloc::vec![1, 0, 0]));
}

#[test]
fn index_in_parent_matches_document_order() {
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    let doc_root = t.push(ROOT, panel(0, 0, 1, 1)).unwrap();
    let a = t.push(doc_root, panel(0, 0, 1, 1)).unwrap();
    let b = t.push(doc_root, panel(0, 0, 1, 1)).unwrap();
    assert_eq!(t.index_in_parent(a), Some(0));
    assert_eq!(t.index_in_parent(b), Some(1));
    assert_eq!(t.index_in_parent(ROOT), None);
}

#[test]
fn push_discards_children_the_caller_invented() {
    // Node::children is public, so a caller can hand over ids the tree
    // never issued. Keeping them would leave dangling references that
    // paint and hit-test would both follow.
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    let mut n = Node {
        rect: Rect::new(0, 0, 1, 1),
        kind: Kind::Panel {
            background: Color::WHITE,
        },
        visible: true,
        antialias: None,
        lean: 0,
        name: None,
        children: alloc::vec![NodeId(99), NodeId(1234)],
        parent: None,
    };
    n.children.push(NodeId(7));
    let id = t.push(ROOT, n).unwrap();
    assert!(t.get(id).unwrap().children.is_empty());
}

#[test]
fn touching_a_node_marks_its_rectangle_without_changing_it() {
    let mut t = Tree::new(Rect::new(0, 0, 40, 30));
    let id = t
        .push(
            ROOT,
            Node {
                rect: Rect::new(4, 5, 10, 6),
                kind: Kind::Panel {
                    background: Color::WHITE,
                },
                visible: true,
                antialias: None,
                lean: 0,
                name: None,
                children: Vec::new(),
                parent: None,
            },
        )
        .unwrap();
    let before = t.get(id).unwrap().kind.clone();
    t.clear_damage();

    assert!(t.touch(id).is_some());
    assert_eq!(t.damage().bounds(), Some(Rect::new(4, 5, 10, 6)));
    assert_eq!(t.get(id).unwrap().kind, before, "touch must not edit");
}

#[test]
fn marking_a_menu_dirties_every_widget_showing_it_and_no_other() {
    let doc = crate::scene::parse(
        r#"{ "width": 200, "height": 100, "root": { "type": "panel",
            "rect": [0, 0, 200, 100], "children": [
            { "type": "menu", "rect": [0, 0, 50, 40], "menu": "display" },
            { "type": "menu", "rect": [60, 0, 50, 40], "menu": "trip" },
            { "type": "menu", "rect": [120, 50, 50, 40], "menu": "display" }
        ] } }"#,
    )
    .unwrap();
    let mut t = crate::scene::build_scene(&doc).unwrap().tree;
    t.clear_damage();
    assert_eq!(t.mark_menu("display"), 2);
    let dirty = t.damage().rects();
    assert!(dirty.iter().any(|r| r.contains(Point { x: 10, y: 10 })));
    assert!(dirty.iter().any(|r| r.contains(Point { x: 130, y: 60 })));
    assert!(!dirty.iter().any(|r| r.contains(Point { x: 70, y: 10 })));
    assert_eq!(t.mark_menu("nothing"), 0);
}

#[test]
fn touching_a_node_that_is_not_there_marks_nothing() {
    let mut t = Tree::new(Rect::new(0, 0, 10, 10));
    t.clear_damage();
    assert!(t.touch(NodeId(99)).is_none());
    assert!(t.damage().is_empty());
}

#[test]
fn depth_and_shadow_are_found_whatever_order_they_were_given_in() {
    use shadow::{Depth, Shadow};
    let mut t = tree();
    let ids: alloc::vec::Vec<NodeId> = (0..9)
        .map(|i| t.push(ROOT, panel(i * 10, 0, 8, 8)).expect("a node"))
        .collect();
    let depth = |i: usize| Depth {
        glow: 1 + i as u32,
        glow_strength: 200,
        ..Depth::NONE
    };
    let cast = |i: usize| Shadow {
        distance: 1 + i as u32,
        color: Color::BLACK,
    };
    // Last first, then the middle, so neither list is built in order.
    for i in [8, 0, 4, 6, 2, 7, 1, 5, 3] {
        t.set_depth(ids[i], depth(i)).expect("a node");
        t.set_shadow(ids[i], Some(cast(i))).expect("a node");
    }
    for (i, id) in ids.iter().enumerate() {
        assert_eq!((t.depth(*id), t.shadow(*id)), (depth(i), Some(cast(i))));
    }
    t.set_depth(ids[4], Depth::NONE).expect("a node");
    t.set_shadow(ids[0], None).expect("a node");
    t.set_depth(ids[5], depth(0)).expect("a node");
    assert_eq!((t.depth(ids[4]), t.shadow(ids[0])), (Depth::NONE, None));
    assert_eq!((t.depth(ids[5]), t.depth(ids[3])), (depth(0), depth(3)));
    assert_eq!(
        (t.depth(ROOT), t.shadow(ids[8])),
        (Depth::NONE, Some(cast(8)))
    );
}
