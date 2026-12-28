// SPDX-License-Identifier: GPL-3.0-only
//! Tests for touch actions and paging.

use super::*;
use crate::input::Dir;
use crate::scene::{build_scene, parse};
use crate::widget::Kind;
use alloc::format;

/// A three-page horizontal pager filling a 100x100 scene, with `extra`
/// spliced in beside it at the root.
fn paged(extra: &str) -> Scene {
    let src = format!(
        r#"{{"width":100,"height":100,"root":{{
                 "type":"panel","rect":[0,0,100,100],"children":[
                   {{"type":"pager","rect":[0,0,100,100],"name":"pages","children":[
                      {{"type":"panel","rect":[0,0,100,100],"name":"drive"}},
                      {{"type":"panel","rect":[0,0,100,100],"name":"trip"}},
                      {{"type":"panel","rect":[0,0,100,100],"name":"gps"}}]}}
                   {extra}]}}}}"#
    );
    build_scene(&parse(&src).expect("must parse")).expect("must build")
}

fn at(x: i32, y: i32) -> Point {
    Point { x, y }
}

fn swipe(dir: Dir) -> Gesture {
    Gesture::Swipe {
        from: at(50, 50),
        to: at(50, 50),
        dir,
    }
}

/// Which page a scene's named pager is showing.
fn showing(s: &Scene) -> u32 {
    let id = s.tree.find("pages").expect("the pager is named");
    s.tree
        .get(id)
        .expect("it exists")
        .kind
        .page()
        .expect("a pager")
}

#[test]
fn a_pager_opens_on_its_first_page_with_the_rest_hidden() {
    let s = paged("");
    assert_eq!(showing(&s), 0);
    assert!(s.tree.get(s.tree.find("drive").unwrap()).unwrap().visible);
    assert!(!s.tree.get(s.tree.find("trip").unwrap()).unwrap().visible);
    assert!(!s.tree.get(s.tree.find("gps").unwrap()).unwrap().visible);
}

#[test]
fn a_pager_can_open_on_a_page_that_is_not_the_first() {
    let src = r#"{"width":10,"height":10,"root":
            {"type":"pager","rect":[0,0,10,10],"page":1,"name":"p","children":[
              {"type":"panel","rect":[0,0,10,10],"name":"a"},
              {"type":"panel","rect":[0,0,10,10],"name":"b"}]}}"#;
    let s = build_scene(&parse(src).unwrap()).unwrap();
    assert_eq!(
        s.tree.get(s.tree.find("p").unwrap()).unwrap().kind.page(),
        Some(1)
    );
    assert!(!s.tree.get(s.tree.find("a").unwrap()).unwrap().visible);
    assert!(s.tree.get(s.tree.find("b").unwrap()).unwrap().visible);
}

#[test]
fn a_page_past_the_last_one_opens_on_the_first_instead_of_on_nothing() {
    // A blank screen is the one thing a cluster must never do by
    // accident, so an out-of-range `page` is corrected at build time.
    let src = r#"{"width":10,"height":10,"root":
            {"type":"pager","rect":[0,0,10,10],"page":9,"name":"p","children":[
              {"type":"panel","rect":[0,0,10,10],"name":"a"}]}}"#;
    let s = build_scene(&parse(src).unwrap()).unwrap();
    assert_eq!(showing_named(&s, "p"), 0);
    assert!(s.tree.get(s.tree.find("a").unwrap()).unwrap().visible);
}

fn showing_named(s: &Scene, name: &str) -> u32 {
    let id = s.tree.find(name).expect("named");
    s.tree.get(id).unwrap().kind.page().expect("a pager")
}

#[test]
fn swiping_left_turns_a_horizontal_pager_forwards() {
    // Left, as in dragging the page away to the left, brings the next
    // one on -- the convention a page of text uses.
    let mut s = paged("");
    assert_eq!(
        s.touch(swipe(Dir::Left)),
        Some(Event::Paged {
            pager: s.tree.find("pages").unwrap(),
            page: 1,
            from: 0,
        })
    );
    assert_eq!(showing(&s), 1);
    assert!(s.tree.get(s.tree.find("trip").unwrap()).unwrap().visible);
    assert!(!s.tree.get(s.tree.find("drive").unwrap()).unwrap().visible);
}

#[test]
fn swiping_right_turns_it_back() {
    let mut s = paged("");
    s.touch(swipe(Dir::Left));
    s.touch(swipe(Dir::Right));
    assert_eq!(showing(&s), 0);
}

#[test]
fn a_pager_that_does_not_wrap_stops_at_its_ends() {
    // And says so by answering `None`, which is what lets the swipe fall
    // through to an enclosing pager rather than being swallowed.
    let mut s = paged("");
    assert_eq!(s.touch(swipe(Dir::Right)), None, "already at the first");
    for _ in 0..2 {
        s.touch(swipe(Dir::Left));
    }
    assert_eq!(showing(&s), 2);
    assert_eq!(s.touch(swipe(Dir::Left)), None, "already at the last");
    assert_eq!(showing(&s), 2);
}

#[test]
fn a_wrapping_pager_comes_round() {
    let src = r#"{"width":10,"height":10,"root":
            {"type":"pager","rect":[0,0,10,10],"wrap":true,"name":"p","children":[
              {"type":"panel","rect":[0,0,10,10]},
              {"type":"panel","rect":[0,0,10,10]}]}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    s.touch(Gesture::Swipe {
        from: at(5, 5),
        to: at(5, 5),
        dir: Dir::Right,
    });
    assert_eq!(
        showing_named(&s, "p"),
        1,
        "back past the first wraps to the last"
    );
}

#[test]
fn a_swipe_along_the_wrong_axis_turns_nothing() {
    let mut s = paged("");
    assert_eq!(s.touch(swipe(Dir::Up)), None);
    assert_eq!(s.touch(swipe(Dir::Down)), None);
    assert_eq!(showing(&s), 0);
}

#[test]
fn a_pager_with_swipe_off_is_left_to_its_buttons() {
    let src = r#"{"width":10,"height":10,"root":
            {"type":"pager","rect":[0,0,10,10],"swipe":false,"name":"p","children":[
              {"type":"panel","rect":[0,0,10,10]},
              {"type":"panel","rect":[0,0,10,10]}]}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    assert_eq!(s.touch(swipe(Dir::Left)), None);
    assert_eq!(showing_named(&s, "p"), 0);
}

#[test]
fn tapping_a_button_turns_the_pager_it_sits_inside() {
    // No "pager" named: the nearest enclosing one, found by walking up.
    let src = r#"{"width":100,"height":100,"root":
            {"type":"pager","rect":[0,0,100,100],"name":"p","children":[
              {"type":"panel","rect":[0,0,100,100],"children":[
                 {"type":"panel","rect":[0,0,20,20],"name":"btn",
                  "touch":{"action":"page","to":"next"}}]},
              {"type":"panel","rect":[0,0,100,100]}]}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    assert!(matches!(
        s.touch(Gesture::Tap(at(10, 10))),
        Some(Event::Paged { page: 1, .. })
    ));
}

#[test]
fn a_tap_on_a_child_fires_the_hotspot_on_its_parent() {
    // The label inside a button is what the finger actually lands on.
    let src = r#"{"width":100,"height":100,"root":
            {"type":"panel","rect":[0,0,100,100],"touch":{"action":"emit","name":"boom"},
             "children":[{"type":"label","rect":[10,10,40,10],"text":"go"}]}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    assert_eq!(
        s.touch(Gesture::Tap(at(15, 15))),
        Some(Event::Emit {
            name: "boom".into()
        })
    );
}

#[test]
fn a_named_page_is_jumped_to_directly() {
    let mut s = paged(
        r#",{"type":"panel","rect":[0,0,10,10],"name":"jump",
                "touch":{"action":"page","pager":"pages","to":"gps"}}"#,
    );
    assert!(matches!(
        s.touch(Gesture::Tap(at(5, 5))),
        Some(Event::Paged { page: 2, .. })
    ));
    assert_eq!(showing(&s), 2);
}

#[test]
fn a_page_named_by_index_is_jumped_to_as_well() {
    let mut s = paged(
        r#",{"type":"panel","rect":[0,0,10,10],
                "touch":{"action":"page","pager":"pages","to":1}}"#,
    );
    assert!(matches!(
        s.touch(Gesture::Tap(at(5, 5))),
        Some(Event::Paged { page: 1, .. })
    ));
}

#[test]
fn jumping_to_a_page_that_is_not_there_does_nothing() {
    let mut s = paged(
        r#",{"type":"panel","rect":[0,0,10,10],
                "touch":{"action":"page","pager":"pages","to":"nowhere"}}"#,
    );
    assert_eq!(s.touch(Gesture::Tap(at(5, 5))), None);
    assert_eq!(showing(&s), 0, "and leaves the page it was on up");
}

#[test]
fn a_menu_action_comes_back_for_the_host_to_press() {
    // The menus live on the rig, so the scene can only say what was asked.
    let src = r#"{"width":10,"height":10,"root":
            {"type":"panel","rect":[0,0,10,10],
             "touch":{"action":"menu","menu":"display","button":"centre"}}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    assert_eq!(
        s.touch(Gesture::Tap(at(5, 5))),
        Some(Event::Menu {
            menu: "display".into(),
            button: Button::Centre
        })
    );
}

#[test]
fn both_spellings_of_centre_are_accepted() {
    for spelling in ["centre", "center"] {
        let src = format!(
            r#"{{"width":10,"height":10,"root":
                  {{"type":"panel","rect":[0,0,10,10],
                    "touch":{{"action":"menu","menu":"m","button":"{spelling}"}}}}}}"#
        );
        let s = build_scene(&parse(&src).unwrap()).unwrap();
        assert_eq!(
            s.hotspots[0].action,
            Action::Menu {
                menu: "m".into(),
                button: Button::Centre
            },
            "{spelling}"
        );
    }
}

#[test]
fn a_mode_action_comes_back_for_the_host_to_ask_the_bus_for() {
    let src = r#"{"width":10,"height":10,"root":
            {"type":"panel","rect":[0,0,10,10],"touch":{"action":"mode","mode":"track"}}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    assert_eq!(
        s.touch(Gesture::Tap(at(5, 5))),
        Some(Event::Mode {
            mode: "track".into()
        })
    );
}

#[test]
fn a_press_and_a_release_ask_for_nothing() {
    // A finger that has landed has not committed to anything yet.
    let mut s = paged("");
    assert_eq!(s.touch(Gesture::Press(at(50, 50))), None);
    assert_eq!(s.touch(Gesture::Release(at(50, 50))), None);
    assert_eq!(showing(&s), 0);
}

#[test]
fn a_tap_on_nothing_asks_for_nothing() {
    let mut s = paged("");
    assert_eq!(s.touch(Gesture::Tap(at(50, 50))), None);
}

#[test]
fn a_host_can_ask_what_is_under_a_finger_before_it_lifts() {
    let s = paged(
        r#",{"type":"panel","rect":[0,0,10,10],"name":"btn",
                "touch":{"action":"emit","name":"trip"}}"#,
    );
    let id = s.tree.find("btn").unwrap();
    assert_eq!(s.hotspot_at(at(5, 5)).map(|h| h.node), Some(id));
    assert!(s.hotspot_at(at(80, 80)).is_none());
}

#[test]
fn an_action_nobody_has_heard_of_fails_to_build() {
    let src = r#"{"width":10,"height":10,"root":
            {"type":"panel","rect":[0,0,10,10],"touch":{"action":"explode"}}}"#;
    assert_eq!(
        build_scene(&parse(src).unwrap()).unwrap_err(),
        BuildError::UnknownAction("explode".into())
    );
}

#[test]
fn a_touch_block_with_no_action_fails_to_build() {
    let src = r#"{"width":10,"height":10,"root":
            {"type":"panel","rect":[0,0,10,10],"touch":{"to":"next"}}}"#;
    assert_eq!(
        build_scene(&parse(src).unwrap()).unwrap_err(),
        BuildError::Missing { field: "action" }
    );
}

#[test]
fn a_page_action_defaults_to_the_next_page() {
    let src = r#"{"width":10,"height":10,"root":
            {"type":"panel","rect":[0,0,10,10],"touch":{"action":"page"}}}"#;
    let s = build_scene(&parse(src).unwrap()).unwrap();
    assert_eq!(
        s.hotspots[0].action,
        Action::Page {
            pager: None,
            to: Page::Next
        }
    );
}

#[test]
fn an_inner_pager_takes_the_swipe_before_the_one_around_it() {
    // Innermost wins, so a strip of pages inside a page answers first.
    let src = r#"{"width":100,"height":100,"root":
            {"type":"pager","rect":[0,0,100,100],"name":"outer","children":[
              {"type":"pager","rect":[0,0,50,50],"name":"inner","children":[
                 {"type":"panel","rect":[0,0,50,50]},
                 {"type":"panel","rect":[0,0,50,50]}]},
              {"type":"panel","rect":[0,0,100,100]}]}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    let inner = s.tree.find("inner").unwrap();
    assert_eq!(
        s.touch(Gesture::Swipe {
            from: at(10, 10),
            to: at(10, 10),
            dir: Dir::Left
        }),
        Some(Event::Paged {
            pager: inner,
            page: 1,
            from: 0,
        })
    );
    // Outside the inner pager's rectangle, the outer one answers.
    let outer = s.tree.find("outer").unwrap();
    assert_eq!(
        s.touch(Gesture::Swipe {
            from: at(80, 80),
            to: at(80, 80),
            dir: Dir::Left
        }),
        Some(Event::Paged {
            pager: outer,
            page: 1,
            from: 0,
        })
    );
}

#[test]
fn a_hidden_pager_answers_nothing() {
    let src = r#"{"width":100,"height":100,"root":
            {"type":"pager","rect":[0,0,100,100],"name":"p","visible":false,"children":[
              {"type":"panel","rect":[0,0,100,100]},
              {"type":"panel","rect":[0,0,100,100]}]}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    assert_eq!(s.touch(swipe(Dir::Left)), None);
}

#[test]
fn an_empty_pager_turns_nothing_rather_than_dividing_by_zero() {
    let src = r#"{"width":10,"height":10,"root":
            {"type":"pager","rect":[0,0,10,10],"name":"p","wrap":true}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    let id = s.tree.find("p").unwrap();
    assert_eq!(s.tree.step_page(id, true), None);
    assert_eq!(s.tree.set_page(id, 0), None);
    assert_eq!(s.touch(swipe(Dir::Left)), None);
}

#[test]
fn stepping_something_that_is_not_a_pager_does_nothing() {
    let src = r#"{"width":10,"height":10,"root":
            {"type":"panel","rect":[0,0,10,10],"name":"p"}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    let id = s.tree.find("p").unwrap();
    assert_eq!(s.tree.step_page(id, true), None);
    assert_eq!(s.tree.set_page(id, 0), None);
    assert!(matches!(s.tree.get(id).unwrap().kind, Kind::Panel { .. }));
}

#[test]
fn turning_a_page_marks_both_pages_dirty() {
    // The one that went and the one that came: a page turn that only
    // repaints the arriving page leaves the old one showing through
    // wherever the new one is transparent.
    let src = r#"{"width":100,"height":100,"root":
            {"type":"pager","rect":[0,0,100,100],"name":"p","children":[
              {"type":"panel","rect":[0,0,10,10]},
              {"type":"panel","rect":[60,70,10,10]}]}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    s.tree.clear_damage();
    s.touch(swipe(Dir::Left));
    let dirty = s.tree.damage().bounds().expect("a page turn repaints");
    assert!(
        dirty.contains_rect(crate::Rect::new(0, 0, 10, 10)),
        "the page that left was not repainted: {dirty:?}"
    );
    assert!(
        dirty.contains_rect(crate::Rect::new(60, 70, 10, 10)),
        "the page that arrived was not repainted: {dirty:?}"
    );
}
