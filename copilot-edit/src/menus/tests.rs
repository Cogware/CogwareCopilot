// SPDX-License-Identifier: GPL-3.0-only
//! Menu drafts read from a rig's text and written back to it.

use super::*;

const RIG: &str = r#"{
  "modes": ["normal", "sport"],
  "displays": [ { "name": "d", "node": "0x01",
                  "scenes": { "normal": "a.scene", "sport": "b.scene" } } ],
  "menus": [
    // The display's own.
    { "name": "display", "title": "DISPLAY",
      "items": [
        { "setting": "brightness", "label": "Lights off", "step": 10 },
        { "name": "theme", "label": "Theme", "options": ["night", "day"], "value": 1 },
        { "name": "trip", "label": "Trip", "value": 5, "min": 0, "max": 9, "step": 1, "unit": "km" },
        { "name": "mode sport", "label": "Sport" },
        { "name": "settings reset", "label": "Reset" },
        { "name": "horn" },
      ] },
    { "name": "all", "from": "config" },
  ],
}"#;

fn modes() -> Vec<String> {
    vec!["normal".into(), "sport".into()]
}

#[test]
fn a_draft_reads_what_each_row_is_from_the_file() {
    let draft = MenuDraft::of(RIG, 0, &modes()).unwrap();
    let kinds: Vec<Kind> = draft.items.iter().map(|i| i.kind).collect();
    assert_eq!(
        kinds,
        [
            Kind::Setting,
            Kind::Choice,
            Kind::Number,
            Kind::Mode,
            Kind::Reset,
            Kind::Action
        ]
    );
    assert_eq!(draft.items[0].setting, "brightness");
    assert_eq!(draft.items[0].step, 10.0);
    assert_eq!(draft.items[1].option_list(), ["night", "day"]);
    assert_eq!(draft.items[2].unit, "km");
    assert_eq!(draft.items[3].mode, "sport");
    assert!(MenuDraft::of(RIG, 1, &modes()).unwrap().every_setting);
    assert!(MenuDraft::of(RIG, 2, &modes()).is_none());
}

#[test]
fn a_draft_written_back_reads_as_the_same_draft() {
    for index in 0..2 {
        let draft = MenuDraft::of(RIG, index, &modes()).unwrap();
        let rig = format!(
            r#"{{ "modes": ["normal", "sport"], "displays": [ {{ "name": "d", "node": "0x01",
                "scenes": {{ "normal": "a.scene", "sport": "b.scene" }} }} ],
                "menus": [ {} ] }}"#,
            draft.to_rig()
        );
        copilot::rig::parse(&rig).expect("what a draft writes must be a rig");
        assert_eq!(MenuDraft::of(&rig, 0, &modes()).unwrap(), draft);
    }
}

#[test]
fn a_draft_builds_the_menu_a_display_would_show() {
    let menu = MenuDraft::of(RIG, 0, &modes())
        .unwrap()
        .built(&modes())
        .unwrap();
    assert_eq!(menu.items().len(), 6);
    assert_eq!(menu.items()[0].label, "Lights off");
    assert_eq!(menu.items()[2].unit, "km");
}

#[test]
fn an_incomplete_draft_says_what_it_lacks() {
    let mut draft = MenuDraft::of(RIG, 0, &modes()).unwrap();
    assert_eq!(draft.problem(), None);
    draft.items[2].max = -1.0;
    assert!(draft.problem().unwrap().contains("Row 3"));
    draft.items.clear();
    assert!(draft.problem().is_some());
    draft.every_setting = true;
    assert_eq!(draft.problem(), None, "a spec menu has no rows to lack");
}

#[test]
fn saving_adds_changes_and_removes_menus_in_the_rig_file() {
    use crate::pins::test_support::{Fixture, TestApp};
    let files = Fixture::new("menus");
    let dir = files.parent().unwrap();
    std::fs::write(
        dir.join("a.scene"),
        r#"{ "width": 64, "height": 64, "root": { "type": "panel", "rect": [0, 0, 64, 64] } }"#,
    )
    .unwrap();
    std::fs::write(
        &files,
        r#"{
  "modes": ["normal"],
  // The only screen.
  "displays": [ { "name": "d", "node": "0x01", "scenes": { "normal": "a.scene" } } ],
}"#,
    )
    .unwrap();
    let mut app = TestApp::open(files);
    let modes = vec![String::from("normal")];

    // The rig has no menus at all yet.
    let mut draft = MenuDraft::fresh(&[], &modes);
    app.save_menu(None, &draft).unwrap();
    let path = app.rig.as_ref().unwrap().path.clone();
    let rig = || std::fs::read_to_string(&path).unwrap();
    assert!(rig().contains("// The only screen."), "a comment was lost");
    assert_eq!(app.rig.as_ref().unwrap().rig.menus.len(), 1);

    draft.title = "SETUP".into();
    draft.items.push(ItemDraft::fresh(Kind::Reset, &modes));
    app.save_menu(Some(0), &draft).unwrap();
    let menu = &app.rig.as_ref().unwrap().rig.menus[0];
    assert_eq!((menu.title.as_str(), menu.items().len()), ("SETUP", 2));
    let read_back = MenuDraft::of(&rig(), 0, &modes).unwrap();
    assert_eq!(read_back.to_rig(), draft.to_rig());

    // A second, then the first taken away: the second is what is left.
    let second = MenuDraft::fresh(&[draft.name.clone()], &modes);
    app.save_menu(None, &second).unwrap();
    app.delete_menu(0).unwrap();
    let menus = &app.rig.as_ref().unwrap().rig.menus;
    assert_eq!(menus.len(), 1);
    assert_eq!(menus[0].name, second.name);

    // A draft the rig would refuse leaves the file as it was.
    let before = rig();
    let mut bad = second.clone();
    bad.name.clear();
    assert!(app.save_menu(Some(0), &bad).is_err());
    assert_eq!(rig(), before);
}

#[test]
fn the_phone_rows_save_as_rows_the_toolkit_reads() {
    let mut draft = MenuDraft::fresh(&[], &modes());
    draft.items = phone::rows(&modes())
        .into_iter()
        .map(|(_, row)| row)
        .collect();
    assert_eq!(draft.problem(), None);
    let menu = draft.built(&modes()).unwrap();
    let names: Vec<&str> = menu.items().iter().map(|i| i.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "phone wifi",
            "phone bluetooth",
            "phone visible",
            "phone device",
            "phone forget"
        ]
    );
    assert_eq!(
        menu.value("phone wifi"),
        Some(copilot::menu::Value::Choice(1))
    );
    assert_eq!(
        menu.value("phone forget"),
        Some(copilot::menu::Value::Action(false))
    );
}
