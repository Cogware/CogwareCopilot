// SPDX-License-Identifier: GPL-3.0-only
//! A scene's fonts asked about, sent or skipped, against a scripted car.

use cogware_can::wire::{PHASE_DONE, Target};

use super::super::tests_support::Fake;
use super::super::{KIND_XFER_BEGIN, Push, State};
use super::*;

const SCENE: u8 = kind::SCENE;
/// The phases a report can carry besides done: under way, and failed.
const SENDING: u8 = 2;
const FAILED: u8 = 4;

fn atlas(len: usize, seed: u8) -> Font {
    Font {
        name: format!("fonts/face-{seed}.cpfn"),
        atlas: (0..len).map(|i| (i as u8).wrapping_add(seed)).collect(),
    }
}

/// What the car was last asked to take.
fn begun(link: &Fake) -> Target {
    let frame = link
        .sent
        .iter()
        .rev()
        .find(|f| f.get(2) == Some(&KIND_XFER_BEGIN))
        .expect("something was opened");
    Target::decode(&frame[5..16]).expect("an opening frame")
}

/// Every kind of image the car was asked to take, in order and once each
/// however many times it was offered.
fn kinds_begun(link: &Fake) -> Vec<u8> {
    let mut kinds: Vec<(u8, u8)> = link
        .sent
        .iter()
        .filter(|f| f.get(2) == Some(&KIND_XFER_BEGIN))
        .map(|f| (f[6], f[7]))
        .collect();
    kinds.dedup();
    kinds.into_iter().map(|(kind, _)| kind).collect()
}

/// Have the car answer whatever is open: `Ok` takes it whole, `Err` ends it
/// with a reason. Steps the push either side, and returns the last state.
fn answer(push: &mut Push, link: &mut Fake, now_ms: &mut u64, with: Result<(), u8>) -> State {
    push.step(link, *now_ms).expect("a step that opens");
    let size = begun(link).size;
    link.report(SENDING, 0, size, 0);
    *now_ms += 10;
    push.step(link, *now_ms).expect("a step that feeds");
    match with {
        Ok(()) => {
            link.taken = size;
            link.report(PHASE_DONE, 0, size, 100);
        }
        Err(reason) => link.report(FAILED, reason, size, 0),
    }
    *now_ms += 10;
    push.step(link, *now_ms)
        .expect("a step that hears the answer")
}

#[test]
fn a_question_and_a_font_image_read_back_as_the_firmware_reads_them() {
    let (a, b) = (atlas(300, 1), atlas(20, 2));
    let question = question(&[&a, &b]);
    let asked: Vec<_> = font::asks(&question).collect();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0].name, "fonts/face-1.cpfn");
    assert_eq!(asked[0].size, 300);
    assert_eq!(asked[0].crc, cogware_can::crc::crc32(&a.atlas));
    assert_eq!(asked[1].size, 20);
    let sent = image(&a);
    assert_eq!(
        font::split(&sent),
        Some(("fonts/face-1.cpfn", a.atlas.as_slice()))
    );
}

#[test]
fn a_scene_with_fonts_asks_about_them_before_anything_else_goes() {
    let mut push = Push::new(1, SCENE, 0, vec![7; 100]).with_fonts(vec![atlas(50, 1)]);
    let mut link = Fake::with_room(4096);
    assert_eq!(push.step(&mut link, 0), Ok(State::Starting));
    assert_eq!(push.step(&mut link, 1), Ok(State::Starting));
    assert_eq!(kinds_begun(&link), [kind::FONT_ASK]);
}

#[test]
fn fonts_the_display_holds_are_not_sent_and_the_scene_follows() {
    let fonts = vec![atlas(5000, 1), atlas(6000, 2), atlas(7000, 3)];
    let mut push = Push::new(1, SCENE, 2, vec![7; 100]).with_fonts(fonts);
    let mut link = Fake::with_room(4096);
    let mut now = 0;
    answer(&mut push, &mut link, &mut now, Err(HELD));
    assert_eq!(push.notes(), ["3 fonts: already on the display"]);
    assert_eq!(answer(&mut push, &mut link, &mut now, Ok(())), State::Done);
    assert_eq!(kinds_begun(&link), [kind::FONT_ASK, SCENE]);
    assert_eq!(begun(&link).slot, 2);
    assert_eq!(push.percent(), 100);
}

#[test]
fn only_the_fonts_the_display_lacks_are_sent() {
    let fonts = vec![atlas(500, 1), atlas(600, 2)];
    let second = image(&fonts[1]);
    let mut push = Push::new(1, SCENE, 0, vec![7; 100]).with_fonts(fonts);
    let mut link = Fake::with_room(4096);
    let mut now = 0;
    // Not all of them: so each is asked about. It has the first.
    answer(&mut push, &mut link, &mut now, Ok(()));
    answer(&mut push, &mut link, &mut now, Err(HELD));
    answer(&mut push, &mut link, &mut now, Ok(()));
    assert_eq!(
        answer(&mut push, &mut link, &mut now, Ok(())),
        State::Sending
    );
    assert_eq!(begun(&link).kind, kind::FONT);
    assert_eq!(begun(&link).size as usize, second.len());
    assert_eq!(begun(&link).crc, cogware_can::crc::crc32(&second));
    let notes = push.notes();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].starts_with("fonts/face-1.cpfn: 500 bytes already on the display"));
    assert!(notes[1].starts_with("fonts/face-2.cpfn: 600 bytes sent"));
    assert_eq!(answer(&mut push, &mut link, &mut now, Ok(())), State::Done);
    assert_eq!(
        kinds_begun(&link),
        [
            kind::FONT_ASK,
            kind::FONT_ASK,
            kind::FONT_ASK,
            kind::FONT,
            SCENE
        ]
    );
}

#[test]
fn a_display_that_keeps_no_fonts_still_gets_its_scene() {
    let mut push = Push::new(2, SCENE, 0, vec![7; 100]).with_fonts(vec![atlas(50, 1)]);
    let mut link = Fake::with_room(4096);
    let mut now = 0;
    answer(&mut push, &mut link, &mut now, Err(NO_SUCH_KIND));
    assert!(push.notes()[0].contains("takes no fonts"));
    assert_eq!(answer(&mut push, &mut link, &mut now, Ok(())), State::Done);
    assert_eq!(kinds_begun(&link), [kind::FONT_ASK, SCENE]);
}

#[test]
fn a_font_the_display_refuses_fails_the_push_with_its_reason() {
    let mut push = Push::new(1, SCENE, 0, vec![7; 100]).with_fonts(vec![atlas(50, 1)]);
    let mut link = Fake::with_room(4096);
    let mut now = 0;
    answer(&mut push, &mut link, &mut now, Ok(()));
    push.step(&mut link, now).expect("the font opens");
    link.report(FAILED, 0x05, begun(&link).size, 0);
    assert_eq!(push.step(&mut link, now + 1), Err(Error::Refused(0x05)));
    assert!(!kinds_begun(&link).contains(&SCENE));
}

#[test]
fn a_lost_link_takes_up_the_same_font_on_the_next_connection() {
    let fonts = vec![atlas(500, 1), atlas(600, 2)];
    let mut push = Push::new(1, SCENE, 0, vec![7; 100]).with_fonts(fonts);
    let mut link = Fake::with_room(4096);
    let mut now = 0;
    answer(&mut push, &mut link, &mut now, Ok(()));
    answer(&mut push, &mut link, &mut now, Err(HELD));
    answer(&mut push, &mut link, &mut now, Ok(()));
    // The second font is on its way when the car stops answering.
    push.step(&mut link, now).expect("the font opens");
    link.report(SENDING, 0, begun(&link).size, 0);
    push.step(&mut link, now + 1).expect("the font is fed");
    let before = push.percent();
    assert_eq!(push.step(&mut link, now + 60_000), Err(Error::Silent));

    let mut push = push.again();
    let mut link = Fake::with_room(4096);
    let mut now = 0;
    assert!(push.percent() >= before, "the bar does not go back");
    // One font left, so it is asked about alone.
    answer(&mut push, &mut link, &mut now, Ok(()));
    answer(&mut push, &mut link, &mut now, Ok(()));
    assert!(push.notes().iter().any(|n| n.contains("face-2")));
    assert_eq!(answer(&mut push, &mut link, &mut now, Ok(())), State::Done);
    assert_eq!(kinds_begun(&link), [kind::FONT_ASK, kind::FONT, SCENE]);
}

#[test]
fn a_transfer_begun_late_in_a_long_push_is_not_taken_for_a_stalled_one() {
    // Every transfer after the first starts with the clock far from nought.
    let mut push = Push::new(1, SCENE, 0, vec![7; 20_000]).with_fonts(vec![atlas(50, 1)]);
    let mut link = Fake::with_room(1 << 20);
    let mut now = 900_000;
    answer(&mut push, &mut link, &mut now, Err(HELD));
    push.step(&mut link, now).expect("the scene opens");
    link.report(SENDING, 0, 20_000, 0);
    push.step(&mut link, now + 1).expect("the scene is fed");
    let fed = link.at_offset(0);
    // The car is slow to say it has taken any, but not yet too slow.
    for ms in 2..1000 {
        push.step(&mut link, now + ms).expect("a quiet step");
    }
    assert_eq!(link.at_offset(0), fed, "nothing was sent again");
}

#[test]
fn the_bar_counts_fonts_and_scene_together_and_only_climbs() {
    let fonts = vec![atlas(4000, 1), atlas(4000, 2)];
    let mut push = Push::new(1, SCENE, 0, vec![7; 2000]).with_fonts(fonts);
    let mut link = Fake::with_room(1 << 20);
    let mut now = 0;
    let mut seen = vec![push.percent()];
    answer(&mut push, &mut link, &mut now, Ok(()));
    for with in [Err(HELD), Ok(()), Ok(()), Ok(())] {
        answer(&mut push, &mut link, &mut now, with);
        seen.push(push.percent());
    }
    assert_eq!(seen, [0, 40, 40, 80, 100]);
}

#[test]
fn a_font_the_bus_cannot_carry_is_left_out_and_said_so() {
    let long = Font {
        name: "f".repeat(font::NAME_MAX + 1),
        atlas: vec![1; 10],
    };
    let empty = Font {
        name: "fonts/empty.cpfn".into(),
        atlas: Vec::new(),
    };
    let mut fonts = Fonts::new(1, vec![long, empty]);
    assert!(fonts.finished());
    assert_eq!(fonts.notes().len(), 2);
}

#[test]
fn the_fonts_beside_a_scene_are_the_ones_it_lists_and_can_be_read() {
    let dir = std::env::temp_dir().join(format!("copilot-push-fonts-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("fonts")).expect("a folder");
    std::fs::write(dir.join("fonts/a.cpfn"), copilot::font::DEFAULT).expect("a font");
    std::fs::write(dir.join("fonts/bad.cpfn"), b"not an atlas").expect("a file");
    std::fs::write(dir.join("fonts/unlisted.cpfn"), copilot::font::DEFAULT).expect("a font");
    let scene = r#"{ "width": 10, "height": 10,
        "fonts": ["fonts/a.cpfn", "fonts/bad.cpfn", "fonts/gone.cpfn", "fonts/a.cpfn"],
        "root": { "type": "panel", "rect": [0, 0, 10, 10] } }"#;
    let (fonts, missing) = beside(scene, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(fonts.len(), 1, "{missing:?}");
    assert_eq!(fonts[0].name, "fonts/a.cpfn");
    assert_eq!(fonts[0].atlas, copilot::font::DEFAULT);
    assert_eq!(missing, ["fonts/bad.cpfn", "fonts/gone.cpfn"]);
    // A scene that will not parse lists nothing, and is refused elsewhere.
    assert_eq!(beside("{", &dir), (Vec::new(), Vec::new()));
}
