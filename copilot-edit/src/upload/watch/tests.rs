// SPDX-License-Identifier: GPL-3.0-only
//! Status, readings in parts and silence, against a scripted car.

use super::*;
use crate::upload::tests_support::Fake;

fn framed(status: Status) -> Vec<u8> {
    let mut frame = [0u8; wire::MAX_FRAME];
    let n = wire::encode(KIND_STATUS, &status.encode(), &mut frame).expect("a status frames");
    frame[..n].to_vec()
}

#[test]
fn a_status_off_the_link_becomes_a_reading() {
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);
    let status = Status {
        uptime_ms: 61_000,
        can_tx: 1234,
        subscribers: 9,
        flags: wire::FLAG_CAN_UP,
        ..Status::default()
    };
    link.replies = framed(status);
    watch.step(&mut link).expect("a step");
    let (seen, age) = watch.latest().expect("a reading");
    assert_eq!(seen, status);
    assert!(age < Duration::from_secs(1));
    assert!(seen.can_up());
}

#[test]
fn a_push_report_on_the_same_link_is_not_read_as_a_status() {
    // Both travel the same wire while a push is running, and a report
    // read as a status would be nonsense numbers on the panel.
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);
    let mut frame = [0u8; wire::MAX_FRAME];
    let n = wire::encode(wire::KIND_XFER_REPORT, &[0u8; wire::REPORT_LEN], &mut frame)
        .expect("a report frames");
    link.replies = frame[..n].to_vec();
    watch.step(&mut link).expect("a step");
    assert!(watch.latest().is_none());
}

/// One part of a set, framed as the car sends it.
fn part_of(link: &mut Fake, header: Readings, want: &[Sample]) {
    let mut payload = vec![header.encode()];
    for s in want {
        payload.extend_from_slice(&s.encode());
    }
    let mut frame = [0u8; wire::MAX_FRAME];
    let n = wire::encode(KIND_READINGS, &payload, &mut frame).expect("readings frame");
    link.replies = frame[..n].to_vec();
}

/// A whole set of readings in one part, framed as the car sends it.
fn set_of(link: &mut Fake, want: &[Sample]) {
    let whole = Readings {
        part: 0,
        last: true,
    };
    part_of(link, whole, want);
}

#[test]
fn readings_arrive_as_raw_counts_against_their_gauges() {
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);
    set_of(
        &mut link,
        &[
            Sample {
                id: 0x024,
                raw: 1013,
            },
            Sample {
                id: 0x025,
                raw: -400,
            },
        ],
    );
    watch.step(&mut link).expect("a step");
    assert_eq!(watch.reading(0x024), Reading::Value(1013));
    // Negative survives: a gauge below its zero is a real reading, and
    // the sign is the difference between cold and broken.
    assert_eq!(watch.reading(0x025), Reading::Value(-400));
    assert_eq!(
        watch.reading(0x030),
        Reading::NoData,
        "a gauge not sent reads as no data"
    );
}

#[test]
fn a_reported_sentinel_reads_as_absent_too() {
    // A server can say "I have this channel and nothing is filling it".
    // On the panel that is the same row as one it never mentioned, and a
    // reader that showed the raw number would print -889275714.
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);
    set_of(
        &mut link,
        &[
            Sample {
                id: 0x024,
                raw: 1013,
            },
            Sample {
                id: 0x026,
                raw: cogware_can::NO_DATA,
            },
        ],
    );
    watch.step(&mut link).expect("a step");
    assert_eq!(watch.reading(0x024), Reading::Value(1013));
    assert_eq!(watch.reading(0x026), Reading::NoData);
    assert_eq!(watch.live_gauges(), 1, "the sentinel is not a live gauge");
    // The three answers stay apart, because they send somebody to look
    // at three different things.
    assert_eq!(watch.reading(0x024), Reading::Value(1013));
    assert_eq!(
        watch.reading(0x026),
        Reading::NoData,
        "the sentinel, sent outright"
    );
    assert_eq!(
        watch.reading(0x030),
        Reading::NoData,
        "never mentioned, same answer"
    );
}

#[test]
fn a_gauge_that_stops_being_sent_stops_being_shown() {
    // The fault this view exists for. Keeping the last value would hide
    // a sender that has died behind a number that looks fine.
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);

    set_of(
        &mut link,
        &[Sample {
            id: 0x024,
            raw: 1013,
        }],
    );
    watch.step(&mut link).expect("a step");
    assert_eq!(watch.reading(0x024), Reading::Value(1013));

    // The next set does not mention it.
    set_of(&mut link, &[Sample { id: 0x025, raw: 7 }]);
    watch.step(&mut link).expect("a step");
    assert_eq!(
        watch.reading(0x024),
        Reading::NoData,
        "a dead sender kept its last value"
    );
    assert_eq!(watch.reading(0x025), Reading::Value(7));
}

#[test]
fn an_empty_set_of_readings_is_an_answer_not_a_silence() {
    // A car holding nothing still sends a set: one part, marked last,
    // carrying no gauges. That says the car is quiet, which is a
    // different thing from the link being quiet.
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);
    set_of(&mut link, &[]);
    assert!(!watch.has_readings());
    watch.step(&mut link).expect("a step");
    assert!(
        watch.has_readings(),
        "an empty set still says the car answered"
    );
    assert_eq!(watch.live_gauges(), 0);
}

#[test]
fn a_set_is_shown_only_once_its_last_part_has_arrived() {
    // Half a set on the screen reads as gauges that have stopped, which
    // is the one fault this view exists to show. It must never show one.
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);

    part_of(
        &mut link,
        Readings {
            part: 0,
            last: false,
        },
        &[Sample {
            id: 0x024,
            raw: 1013,
        }],
    );
    watch.step(&mut link).expect("a step");
    assert!(
        !watch.has_readings(),
        "a set that is still arriving is not a set"
    );

    part_of(
        &mut link,
        Readings {
            part: 1,
            last: true,
        },
        &[Sample {
            id: 0x025,
            raw: -400,
        }],
    );
    watch.step(&mut link).expect("a step");
    assert_eq!(watch.reading(0x024), Reading::Value(1013));
    assert_eq!(watch.reading(0x025), Reading::Value(-400));
    assert_eq!(watch.live_gauges(), 2, "both parts, one set");
}

#[test]
fn a_set_missing_a_part_is_thrown_away_rather_than_half_shown() {
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);
    // A whole set first, so there is something to protect.
    set_of(&mut link, &[Sample { id: 0x030, raw: 77 }]);
    watch.step(&mut link).expect("a step");
    assert_eq!(watch.reading(0x030), Reading::Value(77));

    // Now a set whose middle part never came. The previous whole set
    // stands: one second of stale readings is a smaller lie than a screen
    // of gauges missing because a frame was.
    part_of(
        &mut link,
        Readings {
            part: 0,
            last: false,
        },
        &[Sample { id: 0x024, raw: 1 }],
    );
    watch.step(&mut link).expect("a step");
    part_of(
        &mut link,
        Readings {
            part: 2,
            last: true,
        },
        &[Sample { id: 0x025, raw: 2 }],
    );
    watch.step(&mut link).expect("a step");
    assert_eq!(
        watch.reading(0x030),
        Reading::Value(77),
        "the last whole set stands"
    );
    assert_eq!(
        watch.reading(0x024),
        Reading::NoData,
        "no half set was shown"
    );
}

#[test]
fn a_payload_with_no_header_at_all_is_ignored() {
    // Not a part of anything. Reading it as gauges would take the first
    // two bytes of a reading as an identifier.
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);
    let mut frame = [0u8; wire::MAX_FRAME];
    let n = wire::encode(KIND_READINGS, &[], &mut frame).expect("frame");
    link.replies = frame[..n].to_vec();
    watch.step(&mut link).expect("a step");
    assert!(!watch.has_readings());
}

#[test]
fn the_car_is_asked_as_soon_as_the_view_opens() {
    // Waiting a whole second for the first reading looks like a link that
    // does not work.
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);
    watch.step(&mut link).expect("a step");
    assert_eq!(link.sent.len(), 1);
    assert_eq!(link.sent[0].get(2), Some(&KIND_PING));
}

#[test]
fn it_is_not_asked_again_on_every_frame() {
    let mut watch = Watch::new();
    let mut link = Fake::with_room(4096);
    for _ in 0..50 {
        watch.step(&mut link).expect("a step");
    }
    assert_eq!(link.sent.len(), 1, "the car was nagged");
}

#[test]
fn having_heard_nothing_is_not_the_same_as_having_gone_quiet() {
    // One is a link that never worked; the other is a car that stopped.
    let watch = Watch::new();
    assert!(watch.latest().is_none());
    assert!(
        !watch.silent(),
        "a car never heard from is not a silent one"
    );
}

#[test]
fn uptime_reads_as_time_rather_than_a_count() {
    assert_eq!(uptime(0), "0s");
    assert_eq!(uptime(45_000), "45s");
    assert_eq!(uptime(61_000), "1m 01s");
    assert_eq!(uptime(3_723_000), "1h 02m 03s");
}
