// SPDX-License-Identifier: GPL-3.0-only
//! Round trips of a touch draft through the scene parser.

use super::*;
use copilot::scene::{build_scene, parse};

/// Write a draft out, put it on a widget, and read back what it became.
///
/// The one thing worth testing here is the round trip: the rows produce
/// text, the parser reads it, and the two have to agree or the editor
/// writes files it cannot open.
pub(super) fn round(d: &Draft) -> Action {
    let src = format!(
        r#"{{"width":10,"height":10,"root":
            {{"type":"panel","rect":[0,0,10,10],"touch":{}}}}}"#,
        d.to_scene()
    );
    let scene = build_scene(&parse(&src).expect("the rows wrote bad JSON"))
        .expect("the rows wrote an action the parser refuses");
    scene.hotspots[0].action.clone()
}

#[test]
fn a_fresh_action_turns_the_next_page_of_the_nearest_pager() {
    assert_eq!(
        round(&Draft::default()),
        Action::Page {
            pager: None,
            to: Page::Next
        }
    );
}

#[test]
fn every_action_the_picker_offers_round_trips() {
    for action in ACTIONS {
        let d = Draft {
            action,
            pager: "pages".into(),
            to: "gps".into(),
            page_named: true,
            menu: "display".into(),
            button: Button::Left,
            mode: "track".into(),
            emit: "reset trip".into(),
        };
        assert_eq!(action_name(&round(&d)), *action, "{action}");
    }
}

#[test]
fn a_page_named_by_a_number_stays_a_number() {
    // `"to": 1` is the second page; `"to": "1"` is a page called "1".
    let d = Draft {
        to: "1".into(),
        ..Draft::default()
    };
    assert_eq!(
        round(&d),
        Action::Page {
            pager: None,
            to: Page::Index(1)
        }
    );
}

#[test]
fn an_empty_pager_name_is_left_out_rather_than_written_blank() {
    // `"pager": ""` would name a widget called nothing, and find none.
    let d = Draft::default();
    assert!(!d.to_scene().contains("pager"));
    assert_eq!(
        round(&d),
        Action::Page {
            pager: None,
            to: Page::Next
        }
    );
}

#[test]
fn every_button_survives_the_trip() {
    for button in [
        Button::Up,
        Button::Down,
        Button::Left,
        Button::Right,
        Button::Centre,
    ] {
        let d = Draft {
            action: "menu",
            menu: "display".into(),
            button,
            ..Draft::default()
        };
        assert_eq!(
            round(&d),
            Action::Menu {
                menu: "display".into(),
                button
            },
            "{button:?}"
        );
    }
}

#[test]
fn a_name_with_a_quote_in_it_does_not_end_the_document() {
    let d = Draft {
        action: "emit",
        emit: r#"say "hi""#.into(),
        ..Draft::default()
    };
    assert_eq!(
        round(&d),
        Action::Emit {
            name: r#"say "hi""#.into()
        }
    );
}

#[test]
fn an_action_missing_what_it_needs_is_not_written() {
    // A `menu` action with no menu would fail to build, and the preview
    // would go red on a widget still being set up.
    let d = Draft {
        action: "menu",
        ..Draft::default()
    };
    assert!(!d.complete());
    assert!(Draft::default().complete(), "a page action needs nothing");
}

#[test]
fn the_draft_keeps_what_was_typed_when_the_picker_moves_past_it() {
    // Switching from menu to mode and back must not lose the menu name.
    let mut d = Draft {
        action: "menu",
        menu: "display".into(),
        ..Draft::default()
    };
    d.set_action("mode");
    d.mode = "track".into();
    assert_eq!(
        round(&d),
        Action::Mode {
            mode: "track".into()
        }
    );
    d.set_action("menu");
    assert_eq!(
        round(&d),
        Action::Menu {
            menu: "display".into(),
            button: Button::Centre
        },
        "the menu name did not survive the detour"
    );
}

#[test]
fn every_action_the_picker_offers_says_what_it_is_for() {
    for a in ACTIONS {
        assert!(!about(a).is_empty(), "{a} has no description");
    }
}
