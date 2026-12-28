// SPDX-License-Identifier: GPL-3.0-only
//! Tests for a chart that keeps a window of readings.

use super::*;

/// A chart keeping `history` samples, seeded with `values`.
fn tracking(history: u32, values: &[f32]) -> Kind {
    Kind::Chart {
        values: values.to_vec(),
        width: 1,
        stroke: Color::WHITE,
        fill: Color::TRANSPARENT,
        history,
        warn: 2.0,
        warn_stroke: Color::WHITE,
        warn_fill: Color::WHITE,
        danger: 2.0,
        danger_stroke: Color::WHITE,
        danger_fill: Color::WHITE,
        fade_to: None,
        newest: crate::widget::Newest::Right,
        period_ms: 0,
        elapsed_us: 0,
    }
}

fn samples(k: &Kind) -> alloc::vec::Vec<f32> {
    match k {
        Kind::Chart { values, .. } => values.clone(),
        ref other => panic!("expected a chart, got {other:?}"),
    }
}

/// A chart on its own clock, seeded with `values`.
fn clocked(history: u32, period_ms: u32, values: &[f32]) -> Kind {
    let mut k = tracking(history, values);
    if let Kind::Chart { period_ms: p, .. } = &mut k {
        *p = period_ms;
    }
    k
}

fn tree_of(kind: Kind) -> (Tree, NodeId) {
    let mut t = Tree::new(Rect::new(0, 0, 100, 100));
    let mut n = panel(0, 0, 100, 100);
    n.kind = kind;
    let id = t.push(ROOT, n).expect("a node");
    (t, id)
}

#[test]
fn a_clocked_chart_moves_its_newest_point_rather_than_pushing() {
    // Between samples the live end follows the gauge, so a trace does not
    // sit still for a second and then jump.
    let k = clocked(8, 500, &[0.1, 0.2])
        .with_reading(0.9)
        .expect("a reading");
    assert_eq!(samples(&k), alloc::vec![0.1, 0.9], "it pushed instead");
}

#[test]
fn a_clocked_chart_steps_along_when_its_period_is_up() {
    let (mut t, id) = tree_of(clocked(8, 100, &[0.4]));
    crate::anim::tick_charts(&mut t, 99_000);
    assert_eq!(samples(&t.get(id).unwrap().kind).len(), 1, "stepped early");
    crate::anim::tick_charts(&mut t, 2_000);
    // The new slot carries the last reading on: nothing has been read
    // into it yet, and dropping to zero would trace the clock.
    assert_eq!(samples(&t.get(id).unwrap().kind), alloc::vec![0.4, 0.4]);
}

#[test]
fn a_clocked_chart_keeps_the_time_it_has_not_spent() {
    // Or one slower than the frame rate would never reach its period.
    let (mut t, id) = tree_of(clocked(8, 100, &[0.4]));
    for _ in 0..4 {
        crate::anim::tick_charts(&mut t, 30_000);
    }
    assert_eq!(samples(&t.get(id).unwrap().kind).len(), 2, "time was lost");
}

#[test]
fn a_chart_with_no_period_is_left_alone_by_the_clock() {
    // It samples on its readings, and a host that never ticks still draws
    // every trace it drew before the clock existed.
    let (mut t, id) = tree_of(clocked(8, 0, &[0.4]));
    crate::anim::tick_charts(&mut t, 10_000_000);
    assert_eq!(samples(&t.get(id).unwrap().kind), alloc::vec![0.4]);
}

#[test]
fn a_long_stall_steps_the_trace_across_at_most_once() {
    // A host coming back from a stall must not walk thousands of samples
    // it would immediately drop again.
    let (mut t, id) = tree_of(clocked(8, 10, &[0.4]));
    crate::anim::tick_charts(&mut t, 60_000_000);
    assert_eq!(samples(&t.get(id).unwrap().kind).len(), 8);
}

#[test]
fn a_tracking_chart_can_be_bound_before_it_holds_anything() {
    // What a widget can be bound to is a property of the widget, not of
    // what has happened to it so far. An empty window has no newest
    // sample, and a chart that could not be bound until something had
    // already been written to it could never be bound at all.
    let empty = tracking(64, &[]);
    assert_eq!(empty.reading(), None, "an empty window holds nothing");
    assert!(empty.tracks());
    assert!(empty.accepts(BindTarget::Reading));
    assert_eq!(empty.bind_target(), Some(BindTarget::Reading));
}

#[test]
fn a_listed_chart_is_still_not_a_window_on_a_gauge() {
    // A series somebody typed is a picture, and a binding must not
    // quietly start rewriting it.
    let listed = tracking(0, &[0.1, 0.2]);
    assert!(!listed.tracks());
    assert!(!listed.accepts(BindTarget::Reading));
    assert_eq!(listed.bind_target(), None);
}

#[test]
fn a_tracking_chart_pushes_a_reading_rather_than_replacing_its_series() {
    // The whole of what makes this a trace of something: the reading goes
    // on the end and what was there stays as the history behind it.
    let k = tracking(4, &[0.1, 0.2]).with_reading(0.3).expect("a push");
    assert_eq!(samples(&k), alloc::vec![0.1, 0.2, 0.3]);
}

#[test]
fn a_full_window_drops_its_oldest_sample() {
    let k = tracking(3, &[0.1, 0.2, 0.3])
        .with_reading(0.4)
        .expect("a push");
    assert_eq!(samples(&k), alloc::vec![0.2, 0.3, 0.4]);
}

#[test]
fn a_window_seeded_over_its_size_settles_rather_than_truncating() {
    // A scene may list more samples than its window holds. Dropping the
    // oldest one at a time keeps the newest, where truncating to an index
    // would throw exactly those away.
    let k = tracking(2, &[0.1, 0.2, 0.3, 0.4])
        .with_reading(0.5)
        .expect("a push");
    assert_eq!(samples(&k), alloc::vec![0.4, 0.5]);
}

#[test]
fn a_chart_with_no_history_takes_no_reading_at_all() {
    // A listed series is a picture somebody drew, not a window on a
    // gauge, and a binding must not quietly start rewriting it.
    assert!(tracking(0, &[0.1]).with_reading(0.5).is_none());
    assert_eq!(tracking(0, &[0.1]).reading(), None);
}

#[test]
fn a_tracking_charts_reading_is_its_newest_sample() {
    assert_eq!(tracking(4, &[0.1, 0.7]).reading(), Some(0.7));
}

#[test]
fn pushing_into_a_settled_window_does_not_reallocate() {
    // A bare-metal target cannot have a reading allocate every frame, so
    // the window has to settle at a capacity and stay there.
    let mut k = tracking(4, &[]);
    if let Kind::Chart { values, .. } = &mut k {
        values.reserve(5);
    }
    for i in 0..12 {
        k = k.with_reading(i as f32 / 12.0).expect("a push");
    }
    let cap = match &k {
        Kind::Chart { values, .. } => values.capacity(),
        _ => unreachable!(),
    };
    let after = k.with_reading(1.0).expect("a push");
    match &after {
        Kind::Chart { values, .. } => assert_eq!(values.capacity(), cap),
        _ => unreachable!(),
    }
}
