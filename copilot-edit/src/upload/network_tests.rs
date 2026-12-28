// SPDX-License-Identifier: GPL-3.0-only
//! Readings and network credentials as the frames the master parses.

use super::tests_support::Fake;
use super::*;

#[test]
fn busy_connections_do_not_claim_settings_or_cancellation_were_sent() {
    struct Busy;
    impl Transport for Busy {
        fn send(&mut self, _: &[u8]) -> Result<bool, Error> {
            Ok(false)
        }
        fn poll(&mut self, _: &mut Vec<u8>) -> Result<(), Error> {
            Ok(())
        }
        fn describe(&self) -> String {
            "busy connection".into()
        }
    }
    let mut link = Busy;
    assert!(set_network(&mut link, "test network", "").is_err());
    let mut push = Push::new(2, 1, 0, vec![]);
    assert!(
        !push
            .cancel(&mut link)
            .expect("back-pressure, not a link failure")
    );
}

/// The payload of the one frame that went out.
fn payload_of(link: &Fake) -> Vec<u8> {
    let frame = link.sent.first().expect("one frame");
    assert_eq!(frame[2], KIND_NETWORK, "the kind the master stores");
    // Sync, kind, a two-byte length, then the payload; the tail is a CRC.
    let len = u16::from_le_bytes([frame[3], frame[4]]) as usize;
    frame[5..5 + len].to_vec()
}

#[test]
fn a_report_from_somebody_else_s_transfer_does_not_panic() {
    // A push that was interrupted leaves its staging on the server, so the
    // first report of the next one can count more bytes than this push has
    // sent, and the difference must not go below zero.
    let mut link = Fake::with_room(4096);
    let mut push = Push::new(0x02, 1, 0, vec![0u8; 8192]);
    // The server says it already holds more than this push has sent.
    push.staged = 60_000;
    push.free = 4096;
    push.feed(&mut link)
        .expect("carries on rather than panicking");
}

#[test]
fn a_drive_goes_out_as_readings_the_master_can_parse() {
    // The master reads a two-byte id then a four-byte value, and rejects a
    // payload that is not a whole number of those. A mismatch here would
    // not error anywhere -- the gauges would simply never move.
    let mut link = Fake::default();
    let mut driver = crate::drive::Driver::playback(None);
    driver.tick(3_000_000);
    let readings = driver.generated_readings();
    assert_eq!(readings.len(), cogware_can::ALL_GAUGES.len() - 3);
    assert!(readings.len() * GAUGE_ENTRY <= wire::MAX_PAYLOAD);
    feed_readings(&mut link, &readings).expect("the complete catalogue fits one frame");
    assert_eq!(link.sent.len(), 1);

    let frame = link.sent.first().expect("one frame");
    assert_eq!(frame[2], KIND_GAUGE);
    let len = u16::from_le_bytes([frame[3], frame[4]]) as usize;
    assert_eq!(len % GAUGE_ENTRY, 0, "a whole number of readings");
    assert_eq!(len, readings.len() * GAUGE_ENTRY);
    for ((id, raw), entry) in readings
        .iter()
        .zip(frame[5..5 + len].as_chunks::<GAUGE_ENTRY>().0)
    {
        assert_eq!(*id, u16::from_le_bytes([entry[0], entry[1]]));
        assert_eq!(
            *raw,
            i32::from_le_bytes([entry[2], entry[3], entry[4], entry[5]])
        );
    }

    let payload = &frame[5..5 + len];
    let rpm = cogware_can::RPM.id;
    let found = payload
        .as_chunks::<GAUGE_ENTRY>()
        .0
        .iter()
        .find(|e| u16::from_le_bytes([e[0], e[1]]) == rpm);
    let entry = found.expect("the drive carries rpm");
    let value = i32::from_le_bytes([entry[2], entry[3], entry[4], entry[5]]);
    assert!((0..=8000).contains(&value), "rpm reads {value}");
}

#[test]
fn a_name_and_secret_go_out_separated_by_a_zero() {
    let mut link = Fake::default();
    set_network(&mut link, "HomeNet", "hunter2").expect("sends");
    assert_eq!(payload_of(&link), b"HomeNet\0hunter2");
}

#[test]
fn an_open_network_is_a_name_and_nothing_after_the_zero() {
    let mut link = Fake::default();
    set_network(&mut link, "cafe", "").expect("sends");
    assert_eq!(payload_of(&link), b"cafe\0");
}

#[test]
fn what_the_board_would_refuse_is_refused_here_first() {
    // Said in the window rather than swallowed by a board that ignores
    // the frame, which looks identical to a link that is not there.
    let mut link = Fake::default();
    assert!(set_network(&mut link, "", "x").is_err(), "an empty name");
    assert!(
        set_network(&mut link, &"a".repeat(SSID_MAX + 1), "x").is_err(),
        "an over-long name"
    );
    assert!(
        set_network(&mut link, "net", &"a".repeat(PASS_MAX + 1)).is_err(),
        "an over-long secret"
    );
    assert!(link.sent.is_empty(), "nothing goes out when it is refused");
}
