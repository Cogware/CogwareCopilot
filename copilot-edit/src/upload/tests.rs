// SPDX-License-Identifier: GPL-3.0-only
//! Opening, feeding and finishing a push against a scripted car.

use super::tests_support::Fake;
use super::*;

fn kinds(link: &Fake) -> Vec<u8> {
    link.sent.iter().filter_map(|f| f.get(2).copied()).collect()
}

#[test]
fn the_opening_frame_is_offered_before_any_image() {
    let mut push = Push::new(2, 2, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    push.step(&mut link, 0).expect("a step must work");
    assert_eq!(kinds(&link).first(), Some(&KIND_XFER_BEGIN));
}

#[test]
fn it_is_offered_again_until_the_car_admits_it() {
    // The one frame that must not be assumed to have landed.
    let mut push = Push::new(2, 2, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    for i in 0..3 {
        push.step(&mut link, i * OPEN_EVERY_MS)
            .expect("a step must work");
    }
    let opens = kinds(&link)
        .iter()
        .filter(|k| **k == KIND_XFER_BEGIN)
        .count();
    assert_eq!(opens, 3, "a silent car must be asked again");
}

#[test]
fn a_car_that_never_admits_it_is_given_up_on_rather_than_asked_for_ever() {
    let mut push = Push::new(2, 2, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    let mut last = Ok(State::Starting);
    for i in 0..u64::from(OPENS) + 1 {
        last = push.step(&mut link, i * OPEN_EVERY_MS);
    }
    assert_eq!(last, Err(Error::Silent));
}

#[test]
fn image_follows_once_the_car_says_it_has_begun() {
    let mut push = Push::new(2, 2, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    push.step(&mut link, 0).expect("a step");
    link.report(1, 0, 100, 0);
    push.step(&mut link, 1).expect("a step");
    assert!(kinds(&link).contains(&KIND_XFER_DATA));
}

#[test]
fn nothing_is_sent_past_the_room_the_car_said_it_had() {
    // A host that simply writes is refused for most of a transfer and
    // spends the link finding the limit by hitting it.
    let image = vec![7u8; CHUNK * 8];
    let mut push = Push::new(2, 1, 0, image);
    let mut link = Fake::with_room(CHUNK as u32);
    push.step(&mut link, 0).expect("a step");
    link.report(1, 0, (CHUNK * 8) as u32, 0);
    push.step(&mut link, 1).expect("a step");
    let data = kinds(&link)
        .iter()
        .filter(|k| **k == KIND_XFER_DATA)
        .count();
    assert_eq!(data, 1, "only one frame fits the room claimed");
}

#[test]
fn more_room_lets_more_through() {
    let image = vec![7u8; CHUNK * 8];
    let mut push = Push::new(2, 1, 0, image);
    let mut link = Fake::with_room(CHUNK as u32 * 4);
    push.step(&mut link, 0).expect("a step");
    link.report(1, 0, (CHUNK * 8) as u32, 0);
    push.step(&mut link, 1).expect("a step");
    let data = kinds(&link)
        .iter()
        .filter(|k| **k == KIND_XFER_DATA)
        .count();
    assert_eq!(data, 4);
}

#[test]
fn the_whole_image_goes_as_the_car_takes_it() {
    let image = vec![7u8; CHUNK * 3 + 11];
    let mut push = Push::new(2, 1, 0, image.clone());
    let mut link = Fake::with_room(CHUNK as u32);
    push.step(&mut link, 0).expect("a step");
    for i in 0..8u64 {
        link.taken = push.sent as u32;
        link.report(2, 0, image.len() as u32, 0);
        push.step(&mut link, i + 1).expect("a step");
    }
    assert_eq!(push.sent, image.len(), "the image did not finish");
}

#[test]
fn a_refusal_is_reported_with_the_cars_own_reason() {
    let mut push = Push::new(2, 1, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    push.step(&mut link, 0).expect("a step");
    link.report(wire::PHASE_FAILED, 0x05, 100, 0);
    assert_eq!(push.step(&mut link, 1), Err(Error::Refused(0x05)));
}

#[test]
fn every_reason_the_server_can_give_has_words() {
    // Taken from where the codes are defined: a list copied here would
    // match the table it checks and pass while a real code had no words.
    use cogware_can::xfer::Status;
    let from_the_node = [
        Status::Ready,
        Status::Ok,
        Status::Missing,
        Status::Done,
        Status::CrcFail,
        Status::Refused,
        Status::Aborted,
    ];
    for status in from_the_node {
        let code = status as u8;
        assert_ne!(reason(code), "no reason given", "{status:?} ({code:#04x})");
    }
    for code in [0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86] {
        assert_ne!(reason(code), "no reason given", "code {code:#04x}");
    }
}

#[test]
fn a_finished_push_says_so_and_reads_as_whole() {
    let mut push = Push::new(2, 1, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    push.step(&mut link, 0).expect("a step");
    link.report(PHASE_DONE, 0, 100, 100);
    assert_eq!(push.step(&mut link, 1), Ok(State::Done));
    assert_eq!(push.percent(), 100);
}

#[test]
fn a_report_about_another_image_is_not_taken_as_this_one() {
    // Two editors, or one that reconnected: a stale report would move
    // this push's bar to somebody else's progress.
    let mut push = Push::new(2, 1, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    push.step(&mut link, 0).expect("a step");
    link.report(2, 0, 999_999, 42);
    push.step(&mut link, 1).expect("a step");
    assert_eq!(push.percent(), 0, "another push's progress was taken");
}

#[test]
fn the_checksum_is_of_the_whole_image() {
    // The standard check string, whose CRC-32 every table of them gives.
    let push = Push::new(2, 1, 0, b"123456789".to_vec());
    assert_eq!(push.target.crc, 0xCBF4_3926);
    assert_eq!(push.target.size, 9);
}

#[test]
fn a_car_that_takes_the_whole_image_and_then_says_nothing_is_given_up_on() {
    // The result is said once. If that one report is lost, nothing is behind
    // and nothing rewinds, so only the silence itself can end the push.
    let mut push = Push::new(2, 2, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    push.step(&mut link, 0).expect("a step");
    link.taken = 100;
    link.report(2, 0, 100, 0);
    assert_eq!(push.step(&mut link, 100), Ok(State::Sending));
    assert_eq!(
        push.step(&mut link, 100 + SILENT_AFTER_MS - 1),
        Ok(State::Sending),
        "not before the deadline"
    );
    assert_eq!(
        push.step(&mut link, 100 + SILENT_AFTER_MS),
        Err(Error::Silent)
    );
}

#[test]
fn a_car_that_keeps_reporting_is_never_called_silent() {
    let mut push = Push::new(2, 2, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    push.step(&mut link, 0).expect("a step");
    link.taken = 100;
    for second in 1..60 {
        link.report(2, 0, 100, 50);
        assert_eq!(push.step(&mut link, second * 1_000), Ok(State::Sending));
    }
}

#[test]
fn a_car_that_kept_part_of_the_image_is_not_sent_it_again() {
    // A new connection after the link dropped: the car still holds the first
    // 2040 bytes and says so in answer to the opening frame.
    let mut push = Push::new(2, 2, 0, vec![7; 4000]);
    let mut link = Fake::with_room(4096);
    link.about = Some([2, 2, 0]);
    link.taken = 2040;
    link.report(2, 0, 4000, 51);
    push.step(&mut link, 0).expect("a step");
    assert_eq!(push.resumed(), Some(2040));
    assert_eq!(
        link.at_offset(0),
        0,
        "image the car already held was resent"
    );
    assert_eq!(link.at_offset(2040), 1, "it did not carry on from there");
}

#[test]
fn a_car_that_kept_nothing_is_sent_the_image_from_the_start() {
    let mut push = Push::new(2, 2, 0, vec![7; 4000]);
    let mut link = Fake::with_room(4096);
    link.report(2, 0, 4000, 0);
    push.step(&mut link, 0).expect("a step");
    assert_eq!(push.resumed(), None);
    assert_eq!(link.at_offset(0), 1);
}

#[test]
fn the_same_image_for_a_new_connection_starts_clean() {
    let mut push = Push::new(2, 2, 0, vec![7; 4000]);
    let mut link = Fake::with_room(4096);
    link.taken = 1020;
    link.report(2, 0, 4000, 25);
    push.step(&mut link, 0).expect("a step");
    let again = push.again();
    assert_eq!(again.target, push.target);
    assert_eq!(again.confirmed(), 0);
    assert_eq!(again.resumed(), None);
}

#[test]
fn only_a_lost_link_is_worth_connecting_again_for() {
    assert!(Error::Silent.lost_link());
    assert!(Error::Link("reset".into()).lost_link());
    assert!(!Error::Refused(0x05).lost_link());
    assert!(!Error::NotFound("no adapter".into()).lost_link());
}

#[test]
fn another_images_result_does_not_finish_this_one() {
    let mut push = Push::new(2, 2, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    link.report(3, 0, 999, 100);
    assert_eq!(push.step(&mut link, 0), Ok(State::Starting));
}

#[test]
fn a_displays_answer_about_another_image_is_not_this_ones() {
    // Two questions the same length follow each other when fonts are asked
    // about, and the answer to the first must not settle the second.
    let mut push = Push::new(2, 7, 4, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    push.step(&mut link, 0).expect("a step");
    let report = |slot: u8, phase: u8, reason: u8| {
        let mut payload = [0u8; wire::REPORT_LEN];
        payload[0] = phase;
        payload[1] = reason;
        payload[2..5].copy_from_slice(&[2, 7, slot]);
        payload[9..13].copy_from_slice(&100u32.to_le_bytes());
        let mut frame = [0u8; wire::MAX_FRAME];
        let n = wire::encode(KIND_XFER_REPORT, &payload, &mut frame).expect("a report frames");
        frame[..n].to_vec()
    };
    link.replies.extend(report(3, 4, 0x07));
    link.replies.extend(report(3, PHASE_DONE, 0));
    assert_eq!(push.step(&mut link, 1), Ok(State::Starting));
    // The server's own refusal names no image, and is always this one's.
    link.replies.extend(report(0, 4, 0x82));
    assert_eq!(push.step(&mut link, 2), Err(Error::Refused(0x82)));
}
