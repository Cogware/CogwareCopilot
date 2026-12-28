// SPDX-License-Identifier: GPL-3.0-only
//! Which rectangles a drag is offered to snap to.

use super::*;

#[test]
fn a_drag_snaps_to_widgets_outside_its_own_panel() {
    // `inner` lives in `box` at (0, 0); `loose` is a sibling of `box` at
    // (50, 0). Converted into box's space, loose is still at (50, 0), and it
    // has to be there for inner to line up with it.
    let a = app(DOC, "inner");
    let targets = a.snap_targets(a.selected.expect("selected"));
    assert!(
        targets.contains(&copilot::Rect::new(50, 0, 10, 10)),
        "loose is missing from {targets:?}"
    );
    assert_eq!(
        targets[0],
        copilot::Rect::new(0, 0, 40, 40),
        "the parent comes first"
    );
}

#[test]
fn snap_targets_are_in_the_parents_space() {
    // `loose` is a child of root; `inner` is at absolute (1, 1), which is
    // (1, 1) in root's space too, but only because root is at the origin.
    let src = r#"{"width":100,"height":100,
          "root":{"type":"panel","rect":[0,0,100,100],"name":"root","children":[
            {"type":"panel","rect":[20,30,50,50],"name":"box","children":[
              {"type":"bar","rect":[5,5,10,10],"name":"a"},
              {"type":"panel","rect":[20,20,20,20],"name":"sub","children":[
                {"type":"bar","rect":[1,1,5,5],"name":"deep"}]}]}]}}"#;
    let a = app(src, "a");
    let targets = a.snap_targets(a.selected.expect("selected"));
    // deep is at absolute (20+20+1, 30+20+1) = (41, 51); in box's space
    // that is (21, 21).
    assert!(
        targets.contains(&copilot::Rect::new(21, 21, 5, 5)),
        "deep is misplaced in {targets:?}"
    );
    assert!(
        !targets.contains(&copilot::Rect::new(5, 5, 10, 10)),
        "a is a target for itself"
    );
}

#[test]
fn a_dragged_widget_does_not_snap_to_its_own_children() {
    // They move with it, so they would snap it to itself and hold it still.
    let a = app(DOC, "box");
    let targets = a.snap_targets(a.selected.expect("selected"));
    assert!(
        !targets.contains(&copilot::Rect::new(1, 1, 5, 5)),
        "inner is a target: {targets:?}"
    );
    assert!(
        targets.contains(&copilot::Rect::new(50, 0, 10, 10)),
        "the sibling is missing: {targets:?}"
    );
}
