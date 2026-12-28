// SPDX-License-Identifier: GPL-3.0-only
//! How edits are grouped into undo steps.

use super::*;

/// A drag's worth of rect edits, all under one gesture.
fn drag(a: &mut App, id: NodeId, rects: &[&str]) {
    let g = Some(canvas::Gesture {
        id: egui::Id::new("test drag"),
        ends: false,
    });
    for r in rects {
        a.set_field_of(id, g, "rect", r);
    }
    a.gesture = None;
}

#[test]
fn a_drag_is_one_undo_step_however_many_frames_it_took() {
    let mut a = app(DOC, "loose");
    let id = a.selected.expect("selected");
    let before = a.text.clone();
    drag(
        &mut a,
        id,
        &["[51, 0, 10, 10]", "[52, 0, 10, 10]", "[53, 0, 10, 10]"],
    );
    assert_eq!(a.undo.len(), 1, "every frame became its own undo step");
    a.undo();
    assert_eq!(a.text, before);
}

#[test]
fn two_drags_are_two_undo_steps() {
    let mut a = app(DOC, "loose");
    let id = a.selected.expect("selected");
    drag(&mut a, id, &["[51, 0, 10, 10]", "[52, 0, 10, 10]"]);
    drag(&mut a, id, &["[60, 0, 10, 10]", "[61, 0, 10, 10]"]);
    assert_eq!(a.undo.len(), 2);
    a.undo();
    assert!(a.text.contains("[52, 0, 10, 10]"), "{}", a.text);
}

#[test]
fn a_one_off_edit_after_a_drag_is_its_own_step() {
    let mut a = app(DOC, "loose");
    let id = a.selected.expect("selected");
    drag(&mut a, id, &["[51, 0, 10, 10]"]);
    a.set_field_of(id, None, "value", "0.9");
    assert_eq!(a.undo.len(), 2);
}

#[test]
fn undo_keeps_a_selection_that_still_means_the_same_widget() {
    let mut a = app(DOC, "loose");
    let id = a.selected.expect("selected");
    drag(&mut a, id, &["[51, 0, 10, 10]"]);
    a.undo();
    assert_eq!(
        a.selected,
        Some(id),
        "a rect edit undone lost the selection"
    );
    a.redo();
    assert_eq!(a.selected, Some(id));
}

#[test]
fn undo_drops_a_selection_the_step_renumbered() {
    // Moving `loose` into `box` renumbers it; undoing that move must not
    // leave an id pointing at whatever now sits where it was.
    let mut a = app(DOC, "loose");
    a.reparent(true);
    a.selected = a.preview.tree.as_ref().and_then(|t| t.find("loose"));
    a.undo();
    assert_eq!(a.selected, None);
}

#[test]
fn the_source_pane_edit_is_undoable() {
    let mut a = app(DOC, "loose");
    let before = a.text.clone();
    let after = before.replace("\"loose\"", "\"loosed\"");
    a.text = after.clone();
    a.begin_edit_from(
        Some(canvas::Gesture {
            id: egui::Id::new("source"),
            ends: false,
        }),
        before.clone(),
    );
    a.reload();
    assert_eq!(a.undo.len(), 1);
    a.undo();
    assert_eq!(a.text, before);
    a.redo();
    assert_eq!(a.text, after);
}
