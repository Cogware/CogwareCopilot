// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the commands, driven through `App` with no window in sight.
//!
//! The editor's riskiest code is the part that rearranges a document by
//! splicing its text, and none of it needs a context, a surface or a frame to
//! run. Keeping these here rather than in a `mod tests` at the end of one very
//! long file is what stops the file being long.

mod moving;
mod multi_select;
mod selection;
mod snapping;
mod trace;
mod undo;

use super::*;
use copilot::widget::Tree;

/// An editor holding `src`, with the widget called `name` selected.
pub(crate) fn app(src: &str, name: &str) -> App {
    let mut a = App::new(None, &[]);
    a.text = src.to_string();
    a.reload();
    a.selected = a.preview.tree.as_ref().and_then(|t| t.find(name));
    assert!(a.selected.is_some(), "`{name}` is not in the test document");
    a
}

/// The names of every node, depth first, each with its depth.
pub(crate) fn shape(a: &App) -> Vec<(usize, String)> {
    fn walk(t: &Tree, id: NodeId, depth: usize, out: &mut Vec<(usize, String)>) {
        if let Some(n) = t.get(id) {
            if depth > 0 {
                out.push((depth, n.name.clone().unwrap_or_default()));
            }
            for c in &n.children {
                walk(t, *c, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(t) = &a.preview.tree {
        walk(t, copilot::widget::ROOT, 0, &mut out);
    }
    out
}

const DOC: &str = r#"{
  "width": 100, "height": 100,
  "root": {
    "type": "panel", "rect": [0, 0, 100, 100], "name": "root",
    "children": [
      { "type": "panel", "rect": [0, 0, 40, 40], "name": "box",
        "children": [
          { "type": "bar", "rect": [1, 1, 5, 5], "name": "inner" },
        ] },
      { "type": "bar", "rect": [50, 0, 10, 10], "name": "loose" },
    ],
  },
}"#;

#[test]
fn moving_inwards_makes_it_a_child_of_the_widget_above() {
    let mut a = app(DOC, "loose");
    a.reparent(true);
    assert_eq!(
        shape(&a),
        vec![
            (1, "root".into()),
            (2, "box".into()),
            (3, "inner".into()),
            (3, "loose".into()),
        ],
        "{}",
        a.status
    );
}

#[test]
fn moving_outwards_makes_it_a_sibling_of_its_parent() {
    let mut a = app(DOC, "inner");
    a.reparent(false);
    assert_eq!(
        shape(&a),
        vec![
            (1, "root".into()),
            (2, "box".into()),
            (2, "inner".into()),
            (2, "loose".into()),
        ],
        "{}",
        a.status
    );
}

#[test]
fn moving_inwards_and_back_out_returns_the_shape_it_started_with() {
    let before = shape(&app(DOC, "loose"));
    let mut a = app(DOC, "loose");
    a.reparent(true);
    a.selected = a.preview.tree.as_ref().and_then(|t| t.find("loose"));
    a.reparent(false);
    assert_eq!(shape(&a), before, "{}", a.status);
}

#[test]
fn moving_inwards_creates_a_child_list_that_was_never_written() {
    // Most widgets in a scene are leaves with no `children` key at all.
    // Refusing to accept a drop until somebody types an empty array by
    // hand would make this useless for exactly the case it is for.
    let src = r#"{"width":100,"height":100,
          "root":{"type":"panel","rect":[0,0,100,100],"name":"root","children":[
            {"type":"bar","rect":[0,0,9,9],"name":"leaf"},
            {"type":"bar","rect":[9,0,9,9],"name":"mover"}]}}"#;
    let mut a = app(src, "mover");
    a.reparent(true);
    assert_eq!(
        shape(&a),
        vec![(1, "root".into()), (2, "leaf".into()), (3, "mover".into())],
        "{}",
        a.status
    );
    assert_eq!(
        a.text.matches("\"children\"").count(),
        2,
        "the leaf was given no list of its own: {}",
        a.text
    );
}

#[test]
fn the_first_child_has_nothing_above_it_to_move_into() {
    let mut a = app(DOC, "box");
    let before = shape(&a);
    a.reparent(true);
    assert_eq!(shape(&a), before, "it moved anyway");
    assert!(a.status.contains("Nothing above"), "{}", a.status);
}

#[test]
fn a_top_level_widget_cannot_move_further_out() {
    let mut a = app(DOC, "box");
    let before = shape(&a);
    a.reparent(false);
    assert_eq!(shape(&a), before, "it moved anyway");
    assert!(a.status.contains("Already at the top"), "{}", a.status);
}

#[test]
fn a_move_keeps_the_comments_around_it() {
    let src = r#"{
  // a comment that must survive
  "width": 100, "height": 100,
  "root": { "type": "panel", "rect": [0,0,100,100], "name": "root", "children": [
    { "type": "bar", "rect": [0,0,9,9], "name": "leaf" },
    // and this one
    { "type": "bar", "rect": [9,0,9,9], "name": "mover" },
  ] },
}"#;
    let mut a = app(src, "mover");
    a.reparent(true);
    assert!(
        a.text.contains("// a comment that must survive"),
        "{}",
        a.text
    );
    assert!(a.text.contains("// and this one"), "{}", a.text);
}

#[test]
fn a_move_is_one_undo_away() {
    let mut a = app(DOC, "loose");
    let before = shape(&a);
    a.reparent(true);
    assert_ne!(shape(&a), before);
    a.undo();
    assert_eq!(shape(&a), before, "undo did not put it back");
}

#[test]
fn a_failed_move_leaves_the_text_untouched() {
    let mut a = app(DOC, "box");
    let text = a.text.clone();
    a.reparent(false);
    assert_eq!(a.text, text, "a refused move still edited the file");
}

#[test]
fn adding_a_child_to_a_leaf_creates_its_list() {
    let src = r#"{"width":100,"height":100,
          "root":{"type":"panel","rect":[0,0,100,100],"name":"root","children":[
            {"type":"panel","rect":[0,0,50,50],"name":"leaf"}]}}"#;
    let mut a = app(src, "leaf");
    a.add_child("bar");
    let got = shape(&a);
    assert_eq!(got.len(), 3, "root, leaf and the new bar: {}", a.status);
    assert_eq!(
        (got[1].0, got[2].0),
        (2, 3),
        "the bar is not inside the leaf"
    );
    assert_eq!(a.text.matches("\"children\"").count(), 2, "{}", a.text);
}
