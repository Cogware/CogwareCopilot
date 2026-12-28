// SPDX-License-Identifier: GPL-3.0-only
//! A counter of wheels bound to a distance another node counts.
//!
//! On its own in this file because the carrying is done on the one clock a
//! process has, which any other test ticking an animator would be moving.

use copilot::cogware_can::{ECU_TRIP, VSS};
use copilot::widget::ROOT;
use copilot::widget::mech::{MAX_WHEELS, TURN, wheels};

/// Where the counter's seven wheels stand, in [`TURN`]s of the last.
fn standing(scene: &copilot::asset::Scene) -> u32 {
    let counter = scene.tree.get(ROOT).unwrap().children[0];
    let text = scene.tree.get(counter).unwrap().kind.text().unwrap();
    let mut places = [0; MAX_WHEELS];
    let n = wheels(text, 6, 1, &mut places);
    let figures = places[..n]
        .iter()
        .fold(0u32, |sum, p| sum * 10 + u32::from(*p / TURN));
    figures * u32::from(TURN) + u32::from(places[n - 1] % TURN)
}

#[test]
fn a_distance_from_the_bus_glides_to_its_next_count_and_no_further() {
    let doc = copilot::scene::parse(
        r#"{"width":152,"height":40,"root":
            {"type":"odometer","rect":[0,0,152,40],"digits":6,"decimals":1,
             "bind":{"gauge":"ECU_TRIP","unit":"km"}}}"#,
    )
    .expect("scene must parse");
    let mut scene = copilot::scene::build_scene(&doc).expect("scene must build");
    let count = u32::from(TURN);
    ECU_TRIP.set(1234);
    VSS.set(1000);
    let mut now_us = 1_000_000;
    let mut frame = |scene: &mut copilot::asset::Scene| {
        now_us += 16_667;
        scene.anims.tick(&mut scene.tree, now_us);
        assert_eq!(scene.apply_gauges(), 1);
        standing(scene)
    };
    let mut last = frame(&mut scene);
    assert_eq!(last, 1234 * count);
    for _ in 0..400 {
        // 100 km/h is 0.46 m a frame, under a hundredth of this wheel's
        // figure, and a hundredth is three of these units at most.
        let at = frame(&mut scene);
        assert!(at >= last && at - last <= 3, "{last} -> {at}");
        assert!(at <= 1235 * count, "past a count the bus has not sent");
        last = at;
    }
    // 111 m of travel and still no count for it.
    assert!(last > 1234 * count + 250, "held just short: {last}");

    ECU_TRIP.set(1235);
    let at = frame(&mut scene);
    assert!(at >= last && at - last <= 6, "{last} -> {at}");

    // With no speed on the bus there is nothing to carry it by.
    VSS.clear();
    let stopped = frame(&mut scene);
    for _ in 0..60 {
        assert_eq!(frame(&mut scene), stopped);
    }
}
