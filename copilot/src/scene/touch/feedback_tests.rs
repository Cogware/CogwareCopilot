// SPDX-License-Identifier: GPL-3.0-only
//! Tests for what a touch lights up, and for a finger on a menu.

use super::*;
use crate::Rect;
use crate::font::default_font;
use crate::menu::{Item, Value};
use crate::scene::{build_scene, parse};

/// Two tabs over a two-page pager, and a menu on the second page.
fn tabbed() -> Scene {
    let src = r##"{"width":200,"height":200,"root":{
        "type":"panel","rect":[0,0,200,200],"children":[
          {"type":"roundrect","rect":[0,0,50,20],"name":"tab a","background":"#101010",
           "touch":{"action":"page","pager":"pages","to":"a"}},
          {"type":"roundrect","rect":[60,0,50,20],"name":"tab b","background":"#101010",
           "touch":{"action":"page","pager":"pages","to":"b"}},
          {"type":"pager","rect":[0,20,200,180],"name":"pages","swipe":false,"children":[
            {"type":"panel","rect":[0,0,200,180],"name":"a"},
            {"type":"panel","rect":[0,0,200,180],"name":"b","children":[
              {"type":"menu","rect":[0,0,200,180],"name":"list","menu":"display",
               "scale":1,"row":40,"steppers":true}]}]}]}}"##;
    build_scene(&parse(src).expect("must parse")).expect("must build")
}

fn at(x: i32, y: i32) -> Point {
    Point { x, y }
}

#[test]
fn a_button_is_lit_from_the_press_until_the_gesture_ends() {
    let mut s = tabbed();
    let tab = s.tree.find("tab b").unwrap();
    s.tree.clear_damage();
    assert_eq!(s.touch(Gesture::Press(at(70, 10))), None);
    assert!(s.tree.lift(tab) > 0, "nothing shows the finger landed");
    assert!(!s.tree.damage().is_empty(), "lit, and never repainted");
    // A finger that slides off and lifts fires nothing, and lets go.
    s.touch(Gesture::Release(at(150, 150)));
    assert_eq!(s.tree.lift(tab), 0);
}

#[test]
fn the_tab_of_the_page_on_show_is_lit_and_follows_a_turn() {
    let mut s = tabbed();
    let (a, b) = (s.tree.find("tab a").unwrap(), s.tree.find("tab b").unwrap());
    assert!(s.tree.lift(a) > 0, "the opening page's tab is not lit");
    assert_eq!(s.tree.lift(b), 0);
    assert!(matches!(
        s.touch(Gesture::Tap(at(70, 10))),
        Some(Event::Paged { page: 1, .. })
    ));
    assert_eq!(s.tree.lift(a), 0);
    assert!(s.tree.lift(b) > 0);
}

#[test]
fn a_finger_on_a_menu_reaches_the_row_it_landed_on() {
    let mut s = tabbed();
    s.touch(Gesture::Tap(at(70, 10)));
    let mut menu = Menu::new("display", "DISPLAY");
    menu.push(Item::number("a", "First", 5.0, 0.0, 10.0, 1.0));
    menu.push(Item::number("b", "Second", 5.0, 0.0, 10.0, 1.0));
    let font = default_font();
    // The second row's plus, at the right-hand end of the widget.
    let rows = Rows::of(&menu, Rect::new(0, 20, 200, 180), &font, 1, 40, true);
    let (_, row) = rows.shown().nth(1).unwrap();
    let plus = at(row.right() - 10, row.top() + 20);
    let Some(Event::MenuTap {
        menu: name,
        node,
        at: where_,
        held: false,
    }) = s.touch(Gesture::Tap(plus))
    else {
        panic!("a tap on a menu was not reported as one");
    };
    assert_eq!(name, "display");
    assert!(tap_menu(&s.tree, node, where_, false, &mut menu, &font));
    assert_eq!(menu.value("b"), Some(Value::Number(6.0)));
    assert_eq!(menu.value("a"), Some(Value::Number(5.0)));
    // The title is not a row.
    assert!(!tap_menu(
        &s.tree,
        node,
        at(100, 22),
        false,
        &mut menu,
        &font
    ));
}

#[test]
fn a_finger_held_on_a_stepper_keeps_stepping_and_never_refires_an_action() {
    let mut s = tabbed();
    s.touch(Gesture::Tap(at(70, 10)));
    let mut menu = Menu::new("display", "DISPLAY");
    menu.push(Item::number("a", "First", 5.0, 0.0, 10.0, 1.0));
    menu.push(Item::action("go", "Go"));
    let font = default_font();
    let rows = Rows::of(&menu, Rect::new(0, 20, 200, 180), &font, 1, 40, true);
    let mut rows = rows.shown();
    let (_, first) = rows.next().unwrap();
    let (_, second) = rows.next().unwrap();
    let plus = at(first.right() - 10, first.top() + 20);
    for _ in 0..3 {
        let Some(Event::MenuTap { node, at, held, .. }) = s.touch(Gesture::Hold(plus)) else {
            panic!("a held finger on a menu was not reported");
        };
        assert!(tap_menu(&s.tree, node, at, held, &mut menu, &font));
    }
    assert_eq!(menu.value("a"), Some(Value::Number(8.0)));
    let go = at(second.left() + 10, second.top() + 20);
    let Some(Event::MenuTap { node, at, held, .. }) = s.touch(Gesture::Hold(go)) else {
        panic!("a held finger on a menu was not reported");
    };
    assert!(!tap_menu(&s.tree, node, at, held, &mut menu, &font));
    assert!(!menu.take_action("go"));
}

#[test]
fn a_pager_with_a_slide_brings_its_page_in_from_the_side() {
    let src = r#"{"width":100,"height":100,"root":{
        "type":"panel","rect":[0,0,100,100],"children":[
          {"type":"pager","rect":[0,0,100,100],"name":"pages","slide":200,"children":[
            {"type":"panel","rect":[0,0,100,100],"name":"a"},
            {"type":"panel","rect":[0,0,100,100],"name":"b"}]}]}}"#;
    let mut s = build_scene(&parse(src).unwrap()).unwrap();
    let swipe = |dir| Gesture::Swipe {
        from: at(50, 50),
        to: at(50, 50),
        dir,
    };
    let b = s.tree.find("b").unwrap();
    let left = |s: &Scene| s.tree.get(b).unwrap().rect.left();
    s.anims.tick(&mut s.tree, 0);
    s.touch(swipe(crate::input::Dir::Left));
    assert_eq!(left(&s), 100, "the next page starts a pager's width ahead");
    s.anims.tick(&mut s.tree, 100_000);
    assert!((1..100).contains(&left(&s)), "part way at {}", left(&s));
    // Turned back before it arrived: the page goes home, not left adrift.
    s.touch(swipe(crate::input::Dir::Right));
    assert_eq!(left(&s), 0);
    s.touch(swipe(crate::input::Dir::Left));
    for step in 1..=5 {
        s.anims.tick(&mut s.tree, 100_000 + step * 100_000);
    }
    assert_eq!(left(&s), 0, "it stops where the scene put it");
}
