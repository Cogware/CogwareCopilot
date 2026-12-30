// SPDX-License-Identifier: GPL-3.0-only
//! The compiled-in examples parse, build and open the way the menu opens them.

use super::*;

/// Open an example the way the menu does.
fn opened(label: &str) -> crate::App {
    let (label, _, files) = EXAMPLES
        .iter()
        .find(|(l, _, _)| l.starts_with(label))
        .expect("the example");
    let mut a = crate::App::new(None, &[]);
    a.open_example(label, files);
    a
}

/// Remove what opening an example unpacked.
fn clear(a: &crate::App) {
    let dir = a.path.as_ref().and_then(|p| p.parent()).expect("unpacked");
    std::fs::remove_dir_all(dir).expect("remove the unpacked example");
}

/// The examples are compiled in, so a scene that stops parsing, or a font
/// left out of the list, takes the editor's Examples menu with it silently.
#[test]
fn every_example_opens_with_everything_it_names() {
    for (label, hint, files) in EXAMPLES {
        assert!(!hint.is_empty(), "the {label} example has no description");
        let mut a = crate::App::new(None, &[]);
        a.open_example(label, files);
        assert!(a.preview.error.is_none(), "{label}: {:?}", a.preview.error);
        assert!(
            a.preview.missing.is_empty(),
            "{label} lacks {:?}",
            a.preview.missing
        );
        assert!(!a.preview.bindings.is_empty(), "{label} binds nothing");
        assert!(!a.dirty, "unpacked files are saved files");
        assert!(a.undo.is_empty() && a.redo.is_empty());
        clear(&a);
    }
}

#[test]
fn an_unpacked_example_is_told_from_a_file_of_ones_own() {
    let a = opened("Nissan Maxima");
    assert!(is_unpacked(a.path.as_deref().expect("a path")));
    assert!(!is_unpacked(std::path::Path::new("/home/me/maxima.scene")));
    assert!(!is_unpacked(&std::env::temp_dir().join("maxima.scene")));
    clear(&a);
}

#[test]
fn the_touchscreen_example_opens_the_way_the_menu_opens_it() {
    // Through `open_example`, which is the path File > Examples takes:
    // unpacked to a directory, the rig read from there, the scene found
    // beside it. Parsing the strings proves the files are good; this
    // proves the editor can get to them.
    let a = opened("Touchscreen");

    let rig = a.rig.as_ref().unwrap_or_else(|| panic!("{}", a.status));
    assert_eq!(rig.docs.len(), 1, "one screen");
    assert_eq!(rig.rig.modes.len(), 1);
    assert!(a.preview.error.is_none(), "{:?}", a.preview.error);

    // The menu widgets draw their menus rather than the placeholder,
    // which is the whole reason this is a rig and not a bare scene.
    for name in ["display", "settings"] {
        assert!(rig.rig.menu(name).is_some(), "no {name} menu");
    }

    // The Pins dialog opens on the display being edited, and has
    // something to show.
    let display = &rig.rig.displays[rig.active];
    assert!(display.pins.count() > 0, "the Pins dialog would be empty");

    // And the driver offers a switch per bound tell-tale, which is what
    // makes the lamps checkable without a bus.
    let tree = a.preview.tree.clone().expect("a tree");
    let mut driver = Driver::default();
    driver.sync(&tree, &a.preview.bindings, &[], &[]);
    assert!(!driver.lamps.is_empty(), "no tell-tale to drive");
    assert!(
        driver.gauges.contains_key("GPS_SPEED"),
        "the GPS page has no slider"
    );
}

#[test]
fn the_touchscreen_example_still_shows_what_it_is_for() {
    // An example is a claim about what the toolkit does. Without this,
    // the pager or the pins could quietly fall out of it and the only
    // thing that would notice is somebody opening the menu to learn.
    let text = |i: usize| std::str::from_utf8(TOUCH_RIG[i].1).expect("text");
    let rig = copilot::rig::parse(text(0)).expect("the rig must parse");
    let doc = copilot::scene::parse(text(1)).expect("the scene must parse");
    let scene = copilot::scene::build_scene(&doc).expect("it must build");

    // Pages you swipe between, without the bus being told.
    let pager = scene.tree.find("pages").expect("it has a pager");
    assert_eq!(
        scene.tree.get(pager).map(|n| n.children.len()),
        Some(4),
        "drive, trip, gps and setup"
    );

    // Widgets a finger presses, and tell-tales bound by name.
    assert!(!scene.hotspots.is_empty(), "nothing can be pressed");
    assert!(
        scene.bindings.iter().any(|b| b.indicator.is_some()),
        "no lamp is bound"
    );
    // Including one that shows a widget rather than brightening it.
    assert!(
        scene
            .bindings
            .iter()
            .any(|b| b.target == copilot::widget::BindTarget::Visible),
        "nothing is shown or hidden on a reading"
    );

    // The readings that came with the bus spec.
    for gauge in ["GPS_SPEED", "GPS_LOCK", "GPS_SATS", "ODOMETER"] {
        assert!(
            scene.bindings.iter().any(|b| b.gauge.name == gauge),
            "{gauge} is not shown"
        );
    }

    // A menu the spec describes rather than the file listing.
    let settings = rig.menu("settings").expect("a settings menu");
    assert_eq!(
        settings.items().len(),
        copilot::cogware_can::config::ALL_SETTINGS.len(),
        "the settings menu is not built from the spec"
    );
    // And the hand-written one the scene's other buttons press.
    assert!(rig.menu("display").is_some());

    // Pins behind the screen: an input, a hard button and an output.
    let pins = &rig.displays[0].pins;
    assert!(pins.count() > 0, "the display declares no pins");
    assert!(pins.reported().count() > 0, "no tell-tale is wired in");
    assert!(
        pins.mapped().iter().any(|p| p.action().is_some()),
        "no hard button"
    );
    assert!(
        pins.mapped()
            .iter()
            .any(|p| p.dir == copilot::gpio::Dir::Out),
        "nothing is driven"
    );
    // Every menu a button names has to exist, or the screen draws the
    // placeholder where the driver expects a list.
    for h in &scene.hotspots {
        if let copilot::scene::Action::Menu { menu, .. } = &h.action {
            assert!(rig.menu(menu).is_some(), "no menu called {menu}");
        }
    }
    // And a pin turning a page has to name a pager that is there.
    for p in pins.mapped() {
        if let Some(copilot::scene::Action::Page { pager: Some(n), .. }) = p.action() {
            assert!(scene.tree.find(n).is_some(), "no pager called {n}");
        }
    }
}

#[test]
fn the_phone_presets_carry_the_names_a_firmware_looks_for() {
    let named = |kind: &str, name: &str| {
        let source = format!(
            "{{\"width\":800,\"height\":480,\"root\":{}}}",
            starter_widget(kind)
        );
        let document = copilot::scene::parse(&source).expect("preset parses");
        let scene = copilot::scene::build_scene(&document).expect("preset builds");
        let found = scene.tree.find(name);
        assert!(found.is_some(), "{kind} has no node named {name}");
        (scene, found.expect("just checked"))
    };
    named("phone:screen", "phone");
    named("phone:map", "map");
    named("phone:guidance", "nav");
    named("phone:guidance", "nav road");
    named("phone:battery", "phone battery");

    // A page for every turn a phone can name, or the arrow never changes.
    let (scene, pager) = named("phone:arrows", "nav turn");
    for turn in [
        "none",
        "depart",
        "straight",
        "keep left",
        "keep right",
        "slight left",
        "slight right",
        "left",
        "right",
        "sharp left",
        "sharp right",
        "u-turn",
        "exit left",
        "exit right",
        "fork left",
        "fork right",
        "merge",
        "roundabout",
        "ferry",
        "arrive",
    ] {
        assert!(
            scene.tree.page_named(pager, turn).is_some(),
            "no page for {turn}"
        );
    }
}
