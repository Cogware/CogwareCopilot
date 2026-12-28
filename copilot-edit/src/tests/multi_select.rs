// SPDX-License-Identifier: GPL-3.0-only
//! Commands acting on more than one selected widget.

use super::*;

fn find(a: &App, name: &str) -> NodeId {
    a.preview
        .tree
        .as_ref()
        .and_then(|t| t.find(name))
        .unwrap_or_else(|| panic!("no widget called {name}"))
}

#[test]
fn shift_click_adds_and_removes_and_promotes() {
    let mut a = app(DOC, "loose");
    let (loose, inner, boxed) = (find(&a, "loose"), find(&a, "inner"), find(&a, "box"));
    a.toggle(inner);
    assert_eq!(a.members(), vec![loose, inner]);
    a.toggle(boxed);
    assert_eq!(a.members(), vec![loose, inner, boxed]);
    a.toggle(inner);
    assert_eq!(a.members(), vec![loose, boxed]);
    // Removing the primary promotes the next, so a selection never has
    // extras but no primary.
    a.toggle(loose);
    assert_eq!((a.selected, a.extra.clone()), (Some(boxed), vec![]));
    a.toggle(boxed);
    assert_eq!(a.members(), vec![]);
}

#[test]
fn a_plain_select_clears_the_extras() {
    let mut a = app(DOC, "loose");
    a.toggle(find(&a, "inner"));
    let boxed = find(&a, "box");
    a.select(Some(boxed));
    assert_eq!(a.members(), vec![boxed]);
}

#[test]
fn select_all_takes_the_siblings() {
    let mut a = app(DOC, "loose");
    a.select_all();
    assert_eq!(a.members(), vec![find(&a, "box"), find(&a, "loose")]);
    let mut a = app(DOC, "inner");
    a.select_all();
    assert_eq!(a.members(), vec![find(&a, "inner")]);
}

#[test]
fn a_band_picks_what_it_wholly_encloses_outermost_only() {
    let a = app(DOC, "loose");
    let t = a.preview.tree.as_ref().expect("tree");
    // Around box (0,0,40,40) and inner (1,1,5,5): just box.
    assert_eq!(
        select::enclosed(t, copilot::Rect::new(0, 0, 45, 45)),
        vec![find(&a, "box")]
    );
    // Around inner only.
    assert_eq!(
        select::enclosed(t, copilot::Rect::new(0, 0, 10, 10)),
        vec![find(&a, "inner")]
    );
    // Touching a leaf is enough; touching its panel is not.
    assert_eq!(
        select::enclosed(t, copilot::Rect::new(3, 3, 60, 4)),
        vec![find(&a, "inner"), find(&a, "loose")]
    );
    // Touching box but not enclosing it, and missing inner: nothing.
    assert_eq!(
        select::enclosed(t, copilot::Rect::new(20, 20, 30, 30)),
        vec![]
    );
    // Everything.
    assert_eq!(
        select::enclosed(t, copilot::Rect::new(0, 0, 100, 100)),
        vec![find(&a, "box"), find(&a, "loose")]
    );
}

#[test]
fn a_band_is_the_same_whichever_corner_it_starts_from() {
    let p = |x, y| copilot::Point { x, y };
    assert_eq!(
        select::span(p(5, 7), p(1, 2)),
        copilot::Rect::new(1, 2, 4, 5)
    );
    assert_eq!(
        select::span(p(1, 2), p(5, 7)),
        copilot::Rect::new(1, 2, 4, 5)
    );
}

#[test]
fn a_band_with_shift_adds_to_the_selection() {
    let mut a = app(DOC, "loose");
    a.marquee_select(
        copilot::Point { x: 0, y: 0 },
        copilot::Point { x: 10, y: 10 },
        true,
    );
    assert_eq!(a.members(), vec![find(&a, "loose"), find(&a, "inner")]);
    a.marquee_select(
        copilot::Point { x: 0, y: 0 },
        copilot::Point { x: 10, y: 10 },
        false,
    );
    assert_eq!(a.members(), vec![find(&a, "inner")]);
}

#[test]
fn a_nudge_moves_every_selected_widget_in_one_undo_step() {
    let mut a = app(DOC, "loose");
    a.toggle(find(&a, "inner"));
    a.nudge(3, 0);
    assert!(a.text.contains("[53, 0, 10, 10]"), "{}", a.text);
    assert!(a.text.contains("[4, 1, 5, 5]"), "{}", a.text);
    assert_eq!(a.undo.len(), 1);
}

#[test]
fn deleting_a_selection_removes_all_of_it_at_once() {
    let mut a = app(DOC, "loose");
    a.toggle(find(&a, "box"));
    a.delete_selected();
    assert_eq!(shape(&a), vec![(1, "root".into())], "{}", a.status);
    assert_eq!(a.undo.len(), 1);
    a.undo();
    assert_eq!(shape(&a).len(), 4);
}

#[test]
fn deleting_a_parent_and_its_child_together_does_not_delete_twice() {
    let mut a = app(DOC, "inner");
    a.toggle(find(&a, "box"));
    a.delete_selected();
    assert_eq!(
        shape(&a),
        vec![(1, "root".into()), (2, "loose".into())],
        "{}",
        a.status
    );
}

#[test]
fn duplicating_a_selection_copies_each_beside_itself() {
    let mut a = app(DOC, "inner");
    a.toggle(find(&a, "loose"));
    a.duplicate_selected(false);
    assert_eq!(
        shape(&a),
        vec![
            (1, "root".into()),
            (2, "box".into()),
            (3, "inner".into()),
            (3, "inner".into()),
            (2, "loose".into()),
            (2, "loose".into()),
        ],
        "{}",
        a.status
    );
    // The copies are what is selected, a step away from where they came from.
    let tree = a.preview.tree.as_ref().unwrap();
    let rects: Vec<_> = a
        .members()
        .iter()
        .map(|id| tree.get(*id).unwrap().rect)
        .collect();
    assert_eq!(
        rects,
        [
            copilot::Rect::new(11, 11, 5, 5),
            copilot::Rect::new(60, 10, 10, 10)
        ]
    );
}

#[test]
fn duplicating_in_place_leaves_the_copy_over_its_original_and_selected() {
    let mut a = app(DOC, "loose");
    let original = a.selected;
    a.duplicate_selected(true);
    let tree = a.preview.tree.as_ref().unwrap();
    assert_ne!(a.selected, original);
    assert_eq!(
        tree.get(a.selected.unwrap()).unwrap().rect,
        copilot::Rect::new(50, 0, 10, 10)
    );
}

#[test]
fn two_duplicated_in_one_parent_select_the_two_copies() {
    let mut a = app(DOC, "box");
    a.toggle(find(&a, "loose"));
    a.duplicate_selected(true);
    let tree = a.preview.tree.as_ref().unwrap();
    let root = tree.get(a.doc_root().unwrap()).unwrap();
    let mut picked = a.members();
    picked.sort_by_key(|id| id.0);
    assert_eq!(picked, [root.children[1], root.children[3]]);
}

#[test]
fn a_property_edit_reaches_every_selected_widget_of_the_kind() {
    let mut a = app(DOC, "loose");
    let (loose, inner) = (find(&a, "loose"), find(&a, "inner"));
    a.edit_each(&[loose, inner], None, "value", "0.25");
    assert_eq!(a.text.matches("\"value\": 0.25").count(), 2, "{}", a.text);
    assert_eq!(a.undo.len(), 1);
}
