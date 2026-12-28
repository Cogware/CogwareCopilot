// SPDX-License-Identifier: GPL-3.0-only
//! Back-pressure, lost writes and the pacing of the opening frame.

use super::tests_support::Fake;
use super::*;

/// A link that refuses everything, as a busy radio does.
struct Full;

impl Transport for Full {
    fn send(&mut self, _frame: &[u8]) -> Result<bool, Error> {
        Ok(false)
    }
    fn poll(&mut self, _out: &mut Vec<u8>) -> Result<(), Error> {
        Ok(())
    }
    fn describe(&self) -> String {
        "a full link".into()
    }
}

#[test]
fn a_frame_the_link_would_not_take_is_not_counted_as_sent() {
    // Counting it would have the push believe it is further ahead than
    // it is, stop feeding, and leave the car waiting until it gave the
    // push up as abandoned.
    let mut push = Push::new(2, 1, 0, vec![7; CHUNK * 4]);
    let mut full = Full;
    push.step(&mut full, 0).expect("a step");
    assert_eq!(push.sent, 0, "a refused frame was counted");
}

#[test]
fn what_the_car_never_received_is_sent_again() {
    // A radio drops a write without telling either end. The car then
    // refuses everything after the gap -- an image must arrive in order
    // -- so its count stands still while this one runs away.
    let image = vec![7u8; CHUNK * 8];
    let mut push = Push::new(2, 1, 0, image.clone());
    let mut link = Fake::with_room(CHUNK as u32 * 8);
    push.step(&mut link, 0).expect("a step");
    link.report(2, 0, image.len() as u32, 0);
    push.step(&mut link, 1).expect("a step");
    let ran_to = push.sent;
    assert!(ran_to > 0, "nothing was sent to lose");

    // The car goes on saying it has taken nothing.
    for ms in 2..REWIND_AFTER_MS + 2 {
        link.report(2, 0, image.len() as u32, 0);
        push.step(&mut link, ms).expect("a step");
    }
    // The lost stretch went again: the first block of the image appears
    // on the link more than once. Checking `sent` would prove nothing --
    // a rewind is followed immediately by feeding the same bytes again,
    // which is the point of it.
    assert!(
        link.at_offset(0) > 1,
        "the start of the image was never sent again"
    );
    assert_eq!(ran_to, push.sent, "and it caught back up to where it was");
}

#[test]
fn a_car_that_keeps_taking_more_is_never_rewound() {
    // The cost of getting this wrong is resending perfectly good image.
    let image = vec![7u8; CHUNK * 40];
    let mut push = Push::new(2, 1, 0, image.clone());
    let mut link = Fake::with_room(CHUNK as u32 * 4);
    push.step(&mut link, 0).expect("a step");
    let mut high = 0;
    for ms in 1..REWIND_AFTER_MS * 3 {
        link.taken = push.sent as u32;
        link.report(2, 0, image.len() as u32, 0);
        push.step(&mut link, ms).expect("a step");
        assert!(push.sent >= high, "a steady link was rewound");
        high = push.sent;
    }
}

#[test]
fn a_link_too_busy_for_the_opening_frame_does_not_spend_the_attempt() {
    // The car has not been asked, so the patience must not shrink.
    let mut push = Push::new(2, 1, 0, vec![7; 100]);
    let mut full = Full;
    for ms in 0..OPEN_EVERY_MS * u64::from(OPENS) + 2 {
        push.step(&mut full, ms)
            .expect("a busy link is not a failure");
    }
}

#[test]
fn the_opening_frame_is_not_re_sent_faster_than_it_can_be_answered() {
    // Attempts spent faster than a reply can arrive would report a car
    // that is answering as silent.
    let mut push = Push::new(2, 2, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    for ms in 0..OPEN_EVERY_MS {
        push.step(&mut link, ms).expect("a step must work");
    }
    assert_eq!(
        link.opens(),
        1,
        "the car was asked again before it could reply"
    );
}

#[test]
fn the_patience_is_the_whole_window_not_the_step_rate() {
    let mut push = Push::new(2, 2, 0, vec![7; 100]);
    let mut link = Fake::with_room(4096);
    let mut last = Ok(State::Starting);
    // Stepped every millisecond, as a busy editor would.
    for ms in 0..OPEN_EVERY_MS * u64::from(OPENS) + 2 {
        last = push.step(&mut link, ms);
        if last.is_err() {
            assert!(
                ms >= OPEN_EVERY_MS * u64::from(OPENS - 1),
                "gave up after only {ms}ms"
            );
            break;
        }
    }
    assert_eq!(last, Err(Error::Silent));
}
