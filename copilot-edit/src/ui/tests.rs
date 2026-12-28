// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the link light, the values pane and the source tint.

use super::source::{pieces, word_boundary};
use super::*;

#[test]
fn connecting_status_keeps_progress_text_and_uses_a_spinner() {
    use crate::upload::ui::LinkState;
    let progress = "Connecting over Bluetooth…";
    let (colour, text) = link_status(LinkState::Connecting {
        what: progress.to_string(),
    });
    assert_eq!(colour, None);
    assert_eq!(text, progress);
    assert_eq!(link_status(LinkState::Off).1, "Not connected");
}

#[test]
fn open_link_status_distinguishes_waiting_fresh_and_stale_responses() {
    use crate::upload::ui::LinkState;
    use std::time::Duration;
    let status = |heard| {
        link_status(LinkState::Open {
            what: "Dashboard".to_string(),
            heard,
        })
    };
    let (waiting_colour, waiting) = status(None);
    let (fresh_colour, fresh) = status(Some(Duration::from_millis(1999)));
    let (stale_colour, stale) = status(Some(Duration::from_secs(2)));
    assert_eq!(
        waiting,
        "Connected to Dashboard · waiting for first response"
    );
    assert_eq!(fresh, "Connected to Dashboard");
    assert_eq!(stale, "Connected to Dashboard · no response for 2s");
    assert!(waiting_colour.is_some());
    assert!(fresh_colour.is_some());
    assert_eq!(waiting_colour, stale_colour);
    assert_ne!(waiting_colour, fresh_colour);
}

#[test]
fn preview_sweep_stops_playback_without_enabling_transmission() {
    fn frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 800.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.toolbar(ctx),
        )
    }

    let ctx = egui::Context::default();
    let mut app = App::new(None, &[]);
    app.driver.enabled = true;
    app.driver.driving = true;
    app.driver.sweep = false;
    app.driver.to_car = false;
    let document = app.text.clone();
    // Twice: a wrapped row is measured on its first frame and placed on
    // its second.
    let _ = frame(&mut app, &ctx, Vec::new());
    let output = frame(&mut app, &ctx, Vec::new());
    let pos = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Sweep" => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect("the toolbar offers a sweep");
    for pressed in [true, false] {
        let _ = frame(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    assert!(app.driver.sweep);
    assert!(!app.driver.driving);
    assert!(!app.driver.to_car);
    assert_eq!(app.text, document);
}

#[test]
fn toolbar_preserves_the_transmission_choice() {
    for sending in [false, true] {
        let ctx = egui::Context::default();
        let mut app = App::new(None, &[]);
        app.driver.enabled = true;
        app.driver.driving = true;
        app.driver.to_car = sending;
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.toolbar(ctx));
        assert_eq!(app.driver.to_car, sending);
    }
}

#[test]
fn pieces_cut_exactly_at_the_marks() {
    assert_eq!(
        pieces(10, std::slice::from_ref(&(2..5))),
        vec![(0..2, false), (2..5, true), (5..10, false)]
    );
}

#[test]
fn overlapping_marks_tint_once_and_cut_at_every_edge() {
    assert_eq!(
        pieces(10, &[2..8, 4..6]),
        vec![
            (0..2, false),
            (2..4, true),
            (4..6, true),
            (6..8, true),
            (8..10, false)
        ]
    );
}

#[test]
fn no_marks_is_one_plain_piece_and_nothing_runs_past_the_end() {
    assert_eq!(pieces(4, &[]), vec![(0..4, false)]);
    // A mark running past the end, which a stale span can, is cut at
    // the end rather than sending a piece off the text.
    assert_eq!(
        pieces(4, std::slice::from_ref(&(2..9))),
        vec![(0..2, false), (2..4, true)]
    );
    assert_eq!(pieces(0, &[]), vec![]);
}

#[test]
fn typing_in_the_source_is_undone_a_word_at_a_time() {
    assert!(!word_boundary("ab", "abc"), "a letter continues the word");
    assert!(!word_boundary("a1", "a12"), "a digit continues the word");
    assert!(word_boundary("ab", "ab "), "a space ends it");
    assert!(word_boundary("ab", "ab,"), "punctuation ends it");
    assert!(word_boundary("abc", "ab"), "a deletion ends it");
    assert!(word_boundary("ab", "abcd"), "a paste ends it");
    assert!(!word_boundary("", "a"), "the first letter starts a word");
}
