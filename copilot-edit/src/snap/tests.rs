// SPDX-License-Identifier: GPL-3.0-only
//! Neighbour and grid snapping, edge by edge and at the numeric extremes.

use super::*;

/// The rect being dragged: 100 wide, 40 tall, at (200, 100).
const R: Rect = Rect::new(200, 100, 100, 40);

/// A target whose left edge sits 3 to the right of R's.
const NEAR_LEFT: Rect = Rect::new(203, 500, 50, 10);

#[test]
fn nothing_within_reach_leaves_the_drag_alone() {
    let far = [Rect::new(9000, 9000, 10, 10)];
    let (dx, dy, g) = snap_delta(R, Handle::Body, 7, -3, &far, 8);
    assert_eq!((dx, dy), (7, -3));
    assert_eq!(g, Guides::default());
}

#[test]
fn no_targets_leaves_the_drag_alone() {
    let (dx, dy, g) = snap_delta(R, Handle::Body, 7, -3, &[], 8);
    assert_eq!((dx, dy), (7, -3));
    assert_eq!(g, Guides::default());
}

#[test]
fn a_zero_tolerance_disables_snapping() {
    let (dx, dy, g) = snap_delta(R, Handle::Body, 1, 1, &[NEAR_LEFT], 0);
    assert_eq!((dx, dy), (1, 1));
    assert_eq!(g, Guides::default());
    let (dx, dy, g) = snap_delta(R, Handle::Body, 1, 1, &[NEAR_LEFT], -5);
    assert_eq!((dx, dy), (1, 1));
    assert_eq!(g, Guides::default());
}

#[test]
fn a_body_drag_pulls_its_left_edge_onto_a_nearby_line() {
    // R.left() is 200; dragging by 1 puts it at 201, and the target's
    // left edge at 203 is 2 away, inside a tolerance of 8.
    let (dx, _, g) = snap_delta(R, Handle::Body, 1, 0, &[NEAR_LEFT], 8);
    assert_eq!(dx, 3, "the left edge should land on 203");
    assert_eq!(g.x, Some(203));
}

#[test]
fn a_snap_reports_the_line_it_used() {
    let (_, dy, g) = snap_delta(R, Handle::Body, 0, 2, &[Rect::new(0, 104, 10, 10)], 8);
    assert_eq!(g.y, Some(104), "the top edge lands on the target's top");
    assert_eq!(dy, 4);
}

#[test]
fn a_body_drag_can_centre_against_a_target() {
    // R is 100 wide, so its centre line starts at 250. The target's own
    // centre is 254, four away, while both its edges are far outside the
    // tolerance -- otherwise the edges tie with the centre and win on
    // first-found, and the test would not be about centring at all.
    let target = Rect::new(234, 0, 40, 10); // left 234, centre 254, right 274
    let (dx, _, g) = snap_delta(R, Handle::Body, 0, 0, &[target], 8);
    assert_eq!(dx, 4, "the centres should meet");
    assert_eq!(g.x, Some(254));
}

#[test]
fn the_nearest_line_wins() {
    // Two candidates in range: 203 (2 away after a drag of 1) and 209
    // (8 away). The closer one must win.
    let targets = [Rect::new(209, 0, 10, 10), NEAR_LEFT];
    let (dx, _, g) = snap_delta(R, Handle::Body, 1, 0, &targets, 16);
    assert_eq!(g.x, Some(203));
    assert_eq!(dx, 3);
}

#[test]
fn a_left_handle_snaps_its_left_edge_only() {
    let (dx, _, g) = snap_delta(R, Handle::Left, 1, 0, &[NEAR_LEFT], 8);
    assert_eq!((dx, g.x), (3, Some(203)));
    // Its right edge is at 300; a target there must not attract it.
    let (dx, _, g) = snap_delta(R, Handle::Left, 0, 0, &[Rect::new(302, 0, 10, 10)], 8);
    assert_eq!((dx, g.x), (0, None), "the right edge is not moving");
}

#[test]
fn a_right_handle_snaps_its_right_edge_only() {
    // R.right() is 300; a target left edge at 302 is 2 away.
    let (dx, _, g) = snap_delta(R, Handle::Right, 0, 0, &[Rect::new(302, 0, 10, 10)], 8);
    assert_eq!((dx, g.x), (2, Some(302)));
    let (dx, _, g) = snap_delta(R, Handle::Right, 0, 0, &[NEAR_LEFT], 8);
    assert_eq!((dx, g.x), (0, None), "the left edge is not moving");
}

#[test]
fn a_top_handle_snaps_its_top_edge_and_ignores_x() {
    let targets = [Rect::new(203, 103, 10, 10)];
    let (dx, dy, g) = snap_delta(R, Handle::Top, 5, 0, &targets, 8);
    assert_eq!((dy, g.y), (3, Some(103)), "the top edge should snap");
    assert_eq!((dx, g.x), (5, None), "a top drag must not move sideways");
}

#[test]
fn a_bottom_handle_snaps_its_bottom_edge() {
    // R.bottom() is 140; a target top at 143 is 3 away.
    let (_, dy, g) = snap_delta(R, Handle::Bottom, 0, 0, &[Rect::new(0, 143, 10, 10)], 8);
    assert_eq!((dy, g.y), (3, Some(143)));
}

#[test]
fn a_corner_snaps_on_both_axes() {
    let targets = [Rect::new(203, 103, 10, 10)];
    let (dx, dy, g) = snap_delta(R, Handle::TopLeft, 0, 0, &targets, 8);
    assert_eq!((dx, g.x), (3, Some(203)), "left edge");
    assert_eq!((dy, g.y), (3, Some(103)), "top edge");
}

#[test]
fn the_far_corner_snaps_its_own_two_edges() {
    // BottomRight moves the right (300) and bottom (140) edges.
    let targets = [Rect::new(303, 0, 10, 10), Rect::new(0, 142, 10, 10)];
    let (dx, dy, g) = snap_delta(R, Handle::BottomRight, 0, 0, &targets, 8);
    assert_eq!((dx, g.x), (3, Some(303)));
    assert_eq!((dy, g.y), (2, Some(142)));
}

#[test]
fn an_edge_handle_snaps_nothing_on_its_idle_axis() {
    for h in [Handle::Left, Handle::Right] {
        let (_, dy, g) = snap_delta(R, h, 0, 4, &[Rect::new(0, 103, 10, 10)], 8);
        assert_eq!((dy, g.y), (4, None), "{h:?} moved on y");
    }
    for h in [Handle::Top, Handle::Bottom] {
        let (dx, _, g) = snap_delta(R, h, 4, 0, &[Rect::new(203, 0, 10, 10)], 8);
        assert_eq!((dx, g.x), (4, None), "{h:?} moved on x");
    }
}

#[test]
fn a_target_right_edge_is_a_candidate_too() {
    // The target's right edge is at 202, two from R's left.
    let (dx, _, g) = snap_delta(R, Handle::Body, 0, 0, &[Rect::new(190, 0, 12, 10)], 8);
    assert_eq!((dx, g.x), (2, Some(202)));
}

#[test]
fn a_line_exactly_at_the_tolerance_still_snaps() {
    let (dx, _, g) = snap_delta(R, Handle::Body, 0, 0, &[Rect::new(208, 0, 10, 10)], 8);
    assert_eq!((dx, g.x), (8, Some(208)));
}

#[test]
fn a_line_one_past_the_tolerance_does_not() {
    let (dx, _, g) = snap_delta(R, Handle::Body, 0, 0, &[Rect::new(209, 0, 10, 10)], 8);
    assert_eq!((dx, g.x), (0, None));
}

#[test]
fn an_already_aligned_edge_stays_put() {
    let (dx, dy, g) = snap_delta(R, Handle::Body, 0, 0, &[Rect::new(200, 100, 10, 10)], 8);
    assert_eq!((dx, dy), (0, 0), "an exact match must not nudge anything");
    assert_eq!((g.x, g.y), (Some(200), Some(100)));
}

#[test]
fn the_two_axes_are_decided_independently() {
    // Nothing in range on x, something in range on y.
    let (dx, dy, g) = snap_delta(R, Handle::Body, 40, 1, &[Rect::new(9000, 103, 10, 10)], 8);
    assert_eq!((dx, g.x), (40, None));
    assert_eq!((dy, g.y), (3, Some(103)));
}

#[test]
fn an_extreme_drag_does_not_overflow() {
    let targets = [
        Rect::new(i32::MAX - 4, i32::MAX - 4, 8, 8),
        Rect::new(i32::MIN + 1, i32::MIN + 1, 8, 8),
    ];
    for h in [
        Handle::Body,
        Handle::TopLeft,
        Handle::BottomRight,
        Handle::Left,
        Handle::Bottom,
    ] {
        let _ = snap_delta(R, h, i32::MAX, i32::MAX, &targets, 8);
        let _ = snap_delta(R, h, i32::MIN, i32::MIN, &targets, 8);
        let _ = snap_delta(R, h, 0, 0, &targets, i32::MAX);
    }
}

#[test]
fn an_extreme_rect_does_not_overflow() {
    let huge = Rect::new(i32::MAX - 10, i32::MAX - 10, u32::MAX, u32::MAX);
    let _ = snap_delta(huge, Handle::Body, 5, 5, &[R], 8);
    let _ = snap_delta(huge, Handle::BottomRight, -5, -5, &[R], 8);
}

#[test]
fn a_grid_step_of_one_or_less_changes_nothing() {
    for step in [-4, 0, 1] {
        let (dx, dy) = snap_to_grid(R, Handle::Body, 7, 5, step, Guides::default());
        assert_eq!((dx, dy), (7, 5), "a step of {step} moved the drag");
    }
}

#[test]
fn a_body_drag_lands_its_top_left_on_a_line() {
    // R is at (200, 100), which is already on a grid of 10. A drag of 3
    // has to come back to the line rather than sit between two.
    let (dx, dy) = snap_to_grid(R, Handle::Body, 3, 3, 10, Guides::default());
    assert_eq!((200 + dx) % 10, 0, "x landed off the grid");
    assert_eq!((100 + dy) % 10, 0, "y landed off the grid");
}

#[test]
fn a_grid_rounds_to_the_nearest_line_not_the_one_below() {
    // Flooring would drag every widget towards the origin by up to a step.
    let (dx, _) = snap_to_grid(R, Handle::Body, 7, 0, 10, Guides::default());
    assert_eq!(200 + dx, 210, "rounded down instead of up");
    let (dx, _) = snap_to_grid(R, Handle::Body, 3, 0, 10, Guides::default());
    assert_eq!(200 + dx, 200, "rounded up instead of down");
}

#[test]
fn a_negative_coordinate_rounds_the_same_way() {
    let far = Rect::new(-37, -37, 10, 10);
    let (dx, dy) = snap_to_grid(far, Handle::Body, 0, 0, 10, Guides::default());
    assert_eq!(-37 + dx, -40);
    assert_eq!(-37 + dy, -40);
}

#[test]
fn a_right_handle_snaps_the_right_edge_to_the_grid() {
    // R.right() is 300. Dragging it by 4 should land on 300, not 304.
    let (dx, _) = snap_to_grid(R, Handle::Right, 4, 0, 10, Guides::default());
    assert_eq!(300 + dx, 300);
    let (dx, _) = snap_to_grid(R, Handle::Right, 7, 0, 10, Guides::default());
    assert_eq!(300 + dx, 310);
}

#[test]
fn a_bottom_handle_snaps_the_bottom_edge() {
    // R.bottom() is 140.
    let (_, dy) = snap_to_grid(R, Handle::Bottom, 3, 0, 10, Guides::default());
    assert_eq!(140 + dy, 140);
}

#[test]
fn an_edge_handle_leaves_its_idle_axis_alone() {
    let (dx, _) = snap_to_grid(R, Handle::Top, 7, 0, 10, Guides::default());
    assert_eq!(dx, 7, "a top drag moved sideways");
    let (_, dy) = snap_to_grid(R, Handle::Left, 0, 7, 10, Guides::default());
    assert_eq!(dy, 7, "a left drag moved vertically");
}

#[test]
fn a_neighbour_snap_wins_over_the_grid() {
    // The two disagree on purpose: when a widget is being lined up with
    // another widget, the grid's opinion is the one to drop.
    let settled = Guides {
        x: Some(203),
        y: None,
    };
    let (dx, dy) = snap_to_grid(R, Handle::Body, 3, 3, 10, settled);
    assert_eq!(dx, 3, "the grid overrode a neighbour on x");
    assert_eq!((100 + dy) % 10, 0, "y should still have snapped");
}

#[test]
fn an_extreme_drag_on_a_grid_does_not_overflow() {
    for h in [Handle::Body, Handle::BottomRight, Handle::Top, Handle::Left] {
        let _ = snap_to_grid(R, h, i32::MAX, i32::MAX, 16, Guides::default());
        let _ = snap_to_grid(R, h, i32::MIN, i32::MIN, 16, Guides::default());
        let _ = snap_to_grid(R, h, 0, 0, i32::MAX, Guides::default());
    }
    let huge = Rect::new(i32::MAX - 4, i32::MIN + 4, 8, 8);
    let _ = snap_to_grid(huge, Handle::BottomRight, 5, -5, 16, Guides::default());
}
