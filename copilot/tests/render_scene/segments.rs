// SPDX-License-Identifier: GPL-3.0-only
//! A segmented gauge repaints only when a different count is lit.

/// A segmented ring only looks different when a different count is lit, and a
/// mixture or a pressure never quite holds still.
#[test]
fn a_segmented_arc_does_not_repaint_within_one_segment() {
    use copilot::Rect;
    use copilot::widget::{Kind, MAX_READING_RECTS};

    let arc = Kind::Arc {
        start: 225,
        end: 495,
        value: 0.0,
        thickness: 16,
        fill: copilot::Color::rgba(0, 200, 57, 255),
        track: copilot::Color::rgba(0, 62, 11, 255),
        segments: 30,
        gap: 2,
        cursor: None,
        lights: Default::default(),
        zones: Default::default(),
        cursor_size: 0,
    };
    let at = Rect::new(0, 0, 480, 480);
    let mut rects = [Rect::ZERO; MAX_READING_RECTS];

    // Both ends inside the same thirtieth: nothing to paint.
    assert_eq!(arc.reading_damage(at, 0.501, 0.515, &mut rects), 0);
    // Across the boundary into the next one: something to paint.
    assert!(arc.reading_damage(at, 0.51, 0.55, &mut rects) > 0);
}

/// A bank of cells only looks different when a different number is lit.
#[test]
fn a_segbar_does_not_repaint_within_one_cell() {
    use copilot::Rect;
    use copilot::widget::{Kind, MAX_READING_RECTS};

    let green = copilot::Color::rgba(0, 200, 57, 255);
    let bar = Kind::SegBar {
        value: 0.0,
        segments: 40,
        gap: 2,
        fill: green,
        fill_to: green,
        track: copilot::Color::rgba(0, 62, 11, 255),
        track_shape: Default::default(),
        zones: Vec::new(),
        cursor: None,
        cursor_size: 0,
        lights: Default::default(),
        vertical: false,
        profile: Vec::new(),
        height: 1.0,
        divisions: 0,
        div_gap: 0,
        accent: None,
        edges: Default::default(),
        columns: Default::default(),
    };
    let at = Rect::new(0, 0, 900, 60);
    let mut rects = [Rect::ZERO; MAX_READING_RECTS];

    // Both inside the same fortieth: nothing to paint.
    assert_eq!(bar.reading_damage(at, 0.501, 0.512, &mut rects), 0);
    // Over the edge into the next cell: something to paint.
    assert!(bar.reading_damage(at, 0.51, 0.56, &mut rects) > 0);
}
