// SPDX-License-Identifier: GPL-3.0-only
//! A pin, the bus and the lamp: the whole round trip.

use super::*;

#[test]
fn a_pin_on_one_display_lights_the_lamp_on_all_of_them() {
    // The flow the GPIO map exists for, end to end and with nothing faked:
    //
    //   stalk -> pin -> node message -> master -> INDICATORS1 frame
    //         -> every display's feed_frame -> the widget's binding
    //
    // The display that read the pin does *not* light its own lamp. It says
    // so, and the lamp arrives the same way it would if the master had known
    // all along -- which is what keeps two screens from disagreeing.
    use cogware_can::bus::{Bus, BusView};
    use cogware_can::indicators::Indicator;
    use copilot::gpio::Pin;

    let _banks = banks();
    let rig = copilot::rig::parse(MENU_RIG).expect("the rig must parse");
    let cluster = rig.display(0x01).expect("the rig has a cluster");
    let mut pins = cluster.pins.clone();
    assert!(!pins.is_empty(), "the example cluster has a loom");

    // Two displays on one bus: the one with the stalk on a pin, and another
    // that only ever watches.
    let mut master = Bus::new();
    let node = BusView::new(cluster.node);

    // The scene the *other* screen is showing, bound to the same lamp.
    let doc = copilot::scene::parse(TOUCH_SCENE).expect("parse");
    let mut watcher = copilot::scene::build_scene(&doc).expect("build");
    let lamp_widget = watcher
        .bindings
        .iter()
        .find(|b| b.indicator == Some(Indicator::HighBeam))
        .map(|b| b.node)
        .expect("the touch scene shows a high beam lamp");

    // Pin 3 is the high beam feed, switched to ground, so it reads low when
    // the beam is on. The port starts with everything high: nothing is on.
    let all_high = u32::MAX;
    pins.feed(all_high, 0);
    assert!(!pins.asserted(3), "the beam should be off to start with");

    // The driver pulls the stalk. The pin goes low and settles.
    let beam_on = all_high & !(1 << 2);
    pins.feed(beam_on, 1_000);
    let changed = pins.feed(beam_on, 1_000 + copilot::gpio::DEBOUNCE_US);
    assert!(changed.contains(3), "the beam coming on was not noticed");

    // The display says so. It does not light anything.
    assert!(
        !cogware_can::indicators::get(Indicator::HighBeam),
        "the display lit its own lamp instead of reporting it"
    );
    // Copied out rather than borrowed through `what()`: the port is read
    // again below, and `Indicator` is a `Copy` two bytes wide.
    let ind = pins
        .get(3)
        .and_then(Pin::indicator)
        .expect("pin 3 is wired to a tell-tale");
    let report = node
        .report_lamp(ind, pins.asserted(3))
        .expect("a node must be able to report");

    // The master takes it and folds it into the bank it owns.
    master.feed(&report).expect("the master must understand it");
    assert!(cogware_can::indicators::get(Indicator::HighBeam));

    // Which goes out as an ordinary gauge frame, and comes back in as one.
    let broadcast =
        cogware_can::frame_for(cogware_can::INDICATORS1.id).expect("the bank must frame");
    cogware_can::INDICATORS1.clear();
    cogware_can::feed_frame(&broadcast).expect("an ordinary gauge frame");

    // And the watching screen lights the lamp, through the binding it
    // already had. Nothing in the scene changed for any of this.
    watcher.apply_gauges();
    assert_eq!(
        watcher.tree.get(lamp_widget).and_then(|n| n.kind.reading()),
        Some(1.0),
        "the lamp never came back round"
    );

    // Let go, and it goes out the same way.
    pins.feed(all_high, 9_000_000);
    let changed = pins.feed(all_high, 9_000_000 + copilot::gpio::DEBOUNCE_US);
    assert!(changed.contains(3));
    master.feed(&node.report_lamp(ind, pins.asserted(3)).unwrap());
    watcher.apply_gauges();
    assert_eq!(
        watcher.tree.get(lamp_widget).and_then(|n| n.kind.reading()),
        Some(0.0)
    );
}

#[test]
fn a_display_hands_its_whole_loom_over_in_one_frame() {
    // After a boot or a bus drop the master knows nothing about this
    // screen's pins, and there is no "changed" to report -- so the lot goes
    // at once. A dash that arrives in two halves is a dash that is wrong.
    use cogware_can::bus::{Bus, BusView, LAMPS_PER_MSG};
    use cogware_can::indicators::Indicator;

    let _banks = banks();
    let rig = copilot::rig::parse(MENU_RIG).expect("parse");
    let cluster = rig.display(0x01).expect("cluster");
    let mut pins = cluster.pins.clone();

    // Left stalk on, everything else as found.
    pins.feed(0b0000_0001, 0);
    let loom: Vec<_> = pins.lamp_states().collect();
    assert!(!loom.is_empty() && loom.len() <= LAMPS_PER_MSG);

    let node = BusView::new(cluster.node);
    let mut master = Bus::new();
    master
        .feed(&node.report_lamps(&loom).expect("one frame"))
        .expect("the master must take the lot");

    for (ind, on) in loom {
        assert_eq!(
            cogware_can::indicators::get(ind),
            on,
            "{} did not survive",
            ind.name()
        );
    }
    assert!(cogware_can::indicators::get(Indicator::TurnLeft));
}
