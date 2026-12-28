// SPDX-License-Identifier: GPL-3.0-only
//! A touch's samples in, the gesture a person meant out.

use super::*;

fn at(x: i32, y: i32) -> Point {
    Point { x, y }
}

/// Drive a whole touch through a fresh recogniser and collect what it said.
fn gestures(samples: &[Touch]) -> alloc::vec::Vec<Gesture> {
    let mut r = Recognizer::new();
    samples.iter().filter_map(|t| r.feed(*t)).collect()
}

fn down(x: i32, y: i32, us: u64) -> Touch {
    Touch::new(at(x, y), Phase::Down, us)
}
fn moved(x: i32, y: i32, us: u64) -> Touch {
    Touch::new(at(x, y), Phase::Move, us)
}
fn up(x: i32, y: i32, us: u64) -> Touch {
    Touch::new(at(x, y), Phase::Up, us)
}

#[test]
fn a_finger_landing_presses_before_anything_is_known() {
    let mut r = Recognizer::new();
    assert_eq!(r.feed(down(10, 10, 0)), Some(Gesture::Press(at(10, 10))));
    assert!(r.is_down());
}

#[test]
fn down_and_up_in_one_place_is_a_tap() {
    assert_eq!(
        gestures(&[down(10, 10, 0), up(10, 10, 1000)]),
        [Gesture::Press(at(10, 10)), Gesture::Tap(at(10, 10))]
    );
}

#[test]
fn a_tap_reports_where_the_finger_landed_not_where_it_lifted() {
    // The landing point is the one the finger was certainly over; by the
    // time it lifts it may have slid a few pixels onto the next widget.
    let g = gestures(&[down(10, 10, 0), up(14, 13, 1000)]);
    assert_eq!(g[1], Gesture::Tap(at(10, 10)));
}

#[test]
fn a_small_wobble_is_still_a_tap() {
    // Nobody lands and lifts on the same pixel. A zero-slop recogniser
    // would make a dashboard button feel broken.
    let g = gestures(&[
        down(100, 100, 0),
        moved(103, 98, 100),
        moved(100, 102, 200),
        up(101, 101, 300),
    ]);
    assert_eq!(g.last(), Some(&Gesture::Tap(at(100, 100))));
}

#[test]
fn a_finger_that_strayed_and_came_back_is_not_a_tap() {
    // Sticky straying: the finger left the widget, so lifting back over
    // it must not fire it.
    let g = gestures(&[down(100, 100, 0), moved(100, 130, 100), up(101, 101, 200)]);
    assert_eq!(g.last(), Some(&Gesture::Release(at(101, 101))));
}

#[test]
fn a_finger_resting_too_long_releases_rather_than_taps() {
    let g = gestures(&[down(10, 10, 0), up(10, 10, 5_000_000)]);
    assert_eq!(g.last(), Some(&Gesture::Release(at(10, 10))));
}

#[test]
fn a_long_travel_is_a_swipe_in_the_direction_it_went() {
    for (dx, dy, want) in [
        (200, 0, Dir::Right),
        (-200, 0, Dir::Left),
        (0, 200, Dir::Down),
        (0, -200, Dir::Up),
    ] {
        let g = gestures(&[down(240, 240, 0), up(240 + dx, 240 + dy, 200_000)]);
        assert_eq!(
            g.last(),
            Some(&Gesture::Swipe {
                from: at(240, 240),
                to: at(240 + dx, 240 + dy),
                dir: want,
            }),
            "{dx},{dy}"
        );
    }
}

#[test]
fn a_slow_swipe_is_still_a_swipe() {
    // The hold limit ends taps, not swipes: a deliberate, unhurried drag
    // across the panel is exactly how someone drives with one hand.
    let g = gestures(&[down(400, 100, 0), up(100, 100, 9_000_000)]);
    assert!(matches!(g.last(), Some(Gesture::Swipe { .. })));
}

#[test]
fn a_diagonal_drag_is_not_a_swipe_at_all() {
    // Neither axis wins, so the recogniser refuses rather than tossing a
    // coin between two pages.
    let g = gestures(&[down(0, 0, 0), up(200, 200, 100_000)]);
    assert_eq!(g.last(), Some(&Gesture::Release(at(200, 200))));
}

#[test]
fn a_drag_shorter_than_the_swipe_limit_is_neither() {
    // Past the slop so it is not a tap, short of the swipe limit so it is
    // not a swipe. Both refusals are the point.
    let g = gestures(&[down(100, 100, 0), up(125, 100, 100_000)]);
    assert_eq!(g.last(), Some(&Gesture::Release(at(125, 100))));
}

#[test]
fn a_cancelled_touch_releases_and_fires_nothing() {
    let mut r = Recognizer::new();
    r.feed(down(10, 10, 0));
    assert_eq!(
        r.feed(Touch::new(at(10, 10), Phase::Cancel, 1000)),
        Some(Gesture::Release(at(10, 10)))
    );
    assert!(!r.is_down());
}

#[test]
fn samples_with_no_finger_down_are_ignored() {
    // A panel that reports a move or an up out of nowhere must not make
    // the recogniser invent a gesture.
    let mut r = Recognizer::new();
    assert_eq!(r.feed(moved(10, 10, 0)), None);
    assert_eq!(r.feed(up(10, 10, 0)), None);
    assert_eq!(r.feed(Touch::new(at(1, 1), Phase::Cancel, 0)), None);
}

#[test]
fn a_second_down_takes_over_from_the_first() {
    // A panel glitch, or a second finger. Staying on a finger that is no
    // longer there is worse than following the one that is.
    let mut r = Recognizer::new();
    r.feed(down(10, 10, 0));
    r.feed(down(300, 300, 1000));
    assert_eq!(r.feed(up(300, 300, 2000)), Some(Gesture::Tap(at(300, 300))));
}

#[test]
fn forgetting_a_touch_emits_nothing_and_ends_it() {
    let mut r = Recognizer::new();
    r.feed(down(10, 10, 0));
    r.forget();
    assert!(!r.is_down());
    assert_eq!(r.feed(up(10, 10, 1000)), None);
}

#[test]
fn a_clock_that_jumps_backwards_still_taps() {
    // `saturating_sub` on the hold: a host whose timer wrapped must not
    // be left unable to tap anything ever again.
    let mut r = Recognizer::new();
    r.feed(down(10, 10, 9_000_000));
    assert_eq!(r.feed(up(10, 10, 5)), Some(Gesture::Tap(at(10, 10))));
}

#[test]
fn extreme_coordinates_do_not_overflow() {
    let mut r = Recognizer::new();
    r.feed(down(i32::MIN, i32::MIN, 0));
    let _ = r.feed(up(i32::MAX, i32::MAX, 1000));
}

#[test]
fn tighter_limits_can_be_asked_for() {
    let mut r = Recognizer::with_limits(Limits {
        slop: 0,
        swipe: 4,
        hold_us: u64::MAX,
        repeat_us: u64::MAX,
    });
    assert_eq!(r.limits().swipe, 4);
    r.feed(down(0, 0, 0));
    assert!(matches!(r.feed(up(5, 0, 10)), Some(Gesture::Swipe { .. })));
}

#[test]
fn the_default_limits_cannot_confuse_a_sloppy_tap_for_a_swipe() {
    // The one invariant between the two thresholds. If slop ever reaches
    // the swipe limit, a shaky finger starts changing pages.
    let l = Limits::default();
    assert!(l.slop < l.swipe, "a tap's slop must stay under a swipe");
}

#[test]
fn a_direction_knows_its_axis_and_which_way_it_pages() {
    assert_eq!(Dir::Left.axis(), Axis::Horizontal);
    assert_eq!(Dir::Down.axis(), Axis::Vertical);
    // The drag convention: the finger pulls the current page away and
    // the next one follows it in.
    assert!(Dir::Left.advances() && Dir::Up.advances());
    assert!(!Dir::Right.advances() && !Dir::Down.advances());
}

#[test]
fn an_axis_round_trips_through_its_name() {
    for a in [Axis::Horizontal, Axis::Vertical] {
        assert_eq!(Axis::parse(a.name()), Some(a));
    }
    assert_eq!(Axis::parse("sideways"), None);
}

#[test]
fn a_finger_resting_where_it_landed_holds_and_then_repeats() {
    let limits = Limits::default();
    let mut r = Recognizer::new();
    r.feed(down(10, 10, 0));
    assert_eq!(r.feed(moved(11, 10, limits.hold_us - 1)), None);
    let held = Some(Gesture::Hold(at(10, 10)));
    assert_eq!(r.feed(moved(11, 10, limits.hold_us)), held);
    assert_eq!(r.feed(moved(11, 10, limits.hold_us + 1)), None, "too soon");
    assert_eq!(
        r.feed(moved(11, 10, limits.hold_us + limits.repeat_us)),
        held
    );
    // It ends as a release: the holding was the pressing.
    let lifted = r.feed(up(11, 10, limits.hold_us + limits.repeat_us + 5));
    assert_eq!(lifted, Some(Gesture::Release(at(11, 10))));
}

#[test]
fn a_finger_that_has_wandered_never_holds() {
    let limits = Limits::default();
    let mut r = Recognizer::new();
    r.feed(down(10, 10, 0));
    r.feed(moved(10 + limits.slop as i32 + 1, 10, 1000));
    assert_eq!(r.feed(moved(10, 10, limits.hold_us * 2)), None);
}
