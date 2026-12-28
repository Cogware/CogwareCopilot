// SPDX-License-Identifier: GPL-3.0-only
//! Tests for a counter of wheels bound to a distance: it rolls rather than
//! steps, in either unit, and repaints the wheels that moved.

use super::*;
use crate::Rect;
use crate::widget::mech::{MAX_WHEELS, TURN, wheels};
use cogware_can::odo::Odometer;
use cogware_can::{ODOMETER, TRIP_B, TRIP_DIST};

static DISTANCES_HELD: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// The distance rows, held as [`Readings`] holds its own.
struct Distances;

impl Distances {
    fn take() -> Self {
        use core::sync::atomic::Ordering::{Acquire, Relaxed};
        while DISTANCES_HELD
            .compare_exchange_weak(false, true, Acquire, Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        Self::clear();
        Distances
    }

    fn clear() {
        for gauge in [&ODOMETER, &TRIP_DIST, &TRIP_B] {
            gauge.clear();
        }
    }
}

impl Drop for Distances {
    fn drop(&mut self) {
        Self::clear();
        DISTANCES_HELD.store(false, core::sync::atomic::Ordering::Release);
    }
}

/// Six wheels and a tenths wheel, 20 wide with 2 between and 40 tall, bound
/// with the single decimal an author who knew nothing of rolling would give.
fn counter(gauge: &str, unit: &str) -> Scene {
    scene(&alloc::format!(
        r#"{{"type":"odometer","rect":[10,5,152,40],"digits":6,"decimals":1,
             "bind":{{"gauge":"{gauge}","unit":"{unit}","decimals":1}}}}"#
    ))
    .unwrap()
}

/// Where the counter's wheels stand, as one number of [`TURN`]s of the last.
fn standing(s: &Scene) -> (u32, [u16; MAX_WHEELS]) {
    let mut places = [0; MAX_WHEELS];
    let text = s.tree.get(top(s)).unwrap().kind.text().unwrap();
    let n = wheels(text, 6, 1, &mut places);
    assert_eq!(n, 7);
    let turned = places[..n]
        .iter()
        .fold(0u32, |sum, p| sum * 10 + u32::from(*p / TURN));
    (
        turned * u32::from(TURN) + u32::from(places[n - 1] % TURN),
        places,
    )
}

/// Drive a kept odometer at 100 km/h from `start_m` for `frames` sixtieths
/// of a second, checking every frame that the wheels only ever creep on.
fn rolls_smoothly(unit: &str, start_m: u32, frames: u32) {
    let _held = Distances::take();
    let mut s = counter("ODOMETER", unit);
    let mut kept = Odometer::default();
    kept.set_odometer(start_m);
    kept.publish();
    assert_eq!(s.apply_gauges(), 1);
    s.tree.clear_damage();
    let last_wheel = Rect::new(10 + 6 * 22, 5, 20, 40);

    let (mut last, mut was) = standing(&s);
    let (mut moved, mut carried) = (0, false);
    for frame in 0..frames {
        kept.advance(Some(1000), 16_667);
        kept.publish();
        assert_eq!(s.apply_gauges(), 1);
        let (at, now) = standing(&s);
        // 0.46 m a frame is under a hundredth of a figure in either unit, and
        // a hundredth is the least a wheel's travel is told apart by.
        let step = (at + 10_000_000 * u32::from(TURN) - last) % (10_000_000 * u32::from(TURN));
        assert!(step <= 3, "{unit} frame {frame}: {last} -> {at}");
        moved += step;

        let bounds = s.tree.damage().bounds();
        if now[5] != was[5] {
            carried = true;
            // Passing nine, or just arrived at nought.
            let passing = now[6] >= 9 * TURN || now[6] < TURN / 10;
            assert!(passing, "a wheel moves only with the one below");
        } else if let Some(bounds) = bounds {
            assert_eq!(bounds, last_wheel, "{unit} frame {frame}");
        }
        s.tree.clear_damage();
        (last, was) = (at, now);
    }
    assert!(carried, "{unit}: the run crosses a carry");
    assert!(
        moved > u32::from(TURN),
        "{unit}: more than a figure went by"
    );
}

#[test]
fn a_kept_odometer_rolls_in_kilometres_across_a_carry() {
    // 199 999.850 km: the tenths wheel passes nine and takes five more round.
    rolls_smoothly("km", 199_999_850, 900);
}

#[test]
fn a_kept_odometer_rolls_in_miles_across_a_carry() {
    // 26 855.95 miles, where an `f32` of kilometres has two decimal places.
    rolls_smoothly("mi", 43_220_366, 900);
}

#[test]
fn the_wheels_get_two_digits_more_than_they_show_whatever_the_binding_says() {
    let _held = Distances::take();
    let mut s = counter("TRIP_DIST", "km");
    let mut kept = Odometer::default();
    kept.advance(Some(1000), 900_000);
    kept.publish();
    assert_eq!(s.apply_gauges(), 1);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.text(), Some("0.025"));

    // And a value put on it by hand, as a simulator does.
    let b = s.bindings[0].clone();
    b.apply_value(&mut s.tree, 12.3456);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.text(), Some("12.346"));
    assert_eq!(b.text(12.3456), "12.3", "a label still takes the binding's");
}

#[test]
fn a_gauge_nothing_has_written_leaves_the_wheels_alone() {
    let _held = Distances::take();
    let mut s = counter("TRIP_B", "mi");
    assert_eq!(s.apply_gauges(), 0);
    assert_eq!(s.tree.get(top(&s)).unwrap().kind.text(), Some("0"));
}
