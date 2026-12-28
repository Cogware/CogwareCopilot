// SPDX-License-Identifier: GPL-3.0-only
//! The compiled-in examples parse, build and open the way the menu opens them.

use super::*;

/// The examples are compiled in, so a scene that stops parsing takes the
/// editor's Examples menu with it silently. This is what makes that loud.
#[test]
fn every_example_parses_and_builds() {
    let build = |label: &str, text: &str| {
        let doc = copilot::scene::parse(text)
            .unwrap_or_else(|e| panic!("the {label} example does not parse: {e:?}"));
        let scene = copilot::scene::build_scene(&doc)
            .unwrap_or_else(|e| panic!("the {label} example does not build: {e:?}"));
        assert!(
            scene.tree.len() > 1,
            "the {label} example built an empty tree"
        );
        assert!(
            scene.requests.is_empty(),
            "the {label} example wants an asset, which a compiled-in copy \
             has no directory to find"
        );
        scene
    };
    for (label, hint, ex) in EXAMPLES {
        assert!(!hint.is_empty(), "the {label} example has no description");
        match ex {
            Example::Scene(text) => {
                build(label, text);
            }
            Example::Rig(files) => {
                let (_, rig_text) = files
                    .iter()
                    .find(|(n, _)| n.ends_with(".rig"))
                    .unwrap_or_else(|| panic!("the {label} example has no rig"));
                let rig = copilot::rig::parse(rig_text)
                    .unwrap_or_else(|e| panic!("the {label} rig does not parse: {e:?}"));
                for d in &rig.displays {
                    for (m, scene) in d.scenes.iter().enumerate() {
                        let (_, text) = files
                            .iter()
                            .find(|(n, _)| n == scene)
                            .unwrap_or_else(|| panic!("{label}: {scene} is not packed"));
                        let s = build(&format!("{label} / {scene}"), text);
                        assert_eq!(rig.check(d.node, m, &s), Ok(()), "{scene}");
                    }
                }
            }
        }
    }
}

#[test]
fn opening_an_example_leaves_nowhere_to_save_over() {
    let (label, text) = EXAMPLES
        .iter()
        .find_map(|(l, _, e)| match e {
            Example::Scene(t) => Some((*l, *t)),
            Example::Rig(_) => None,
        })
        .expect("a scene example");
    let mut a = crate::App::new(None, &[]);
    a.path = Some("somewhere.scene".into());
    a.checkpoint();
    a.open_example(label, &Example::Scene(text));
    assert!(
        a.path.is_none(),
        "Ctrl+S must ask, not overwrite the example"
    );
    assert!(a.undo.is_empty() && a.redo.is_empty());
    assert!(a.dirty, "an example is not saved anywhere yet");
    assert!(a.preview.error.is_none(), "{:?}", a.preview.error);
    assert_eq!(a.text, text);
}

#[test]
fn the_rig_example_opens_as_a_rig_of_three() {
    let (label, _, ex) = EXAMPLES
        .iter()
        .find(|(_, _, e)| matches!(e, Example::Rig(_)))
        .expect("a rig example");
    let mut a = crate::App::new(None, &[]);
    a.open_example(label, ex);
    let rig = a.rig.as_ref().unwrap_or_else(|| panic!("{}", a.status));
    assert_eq!(rig.docs.len(), 3);
    assert_eq!(rig.rig.modes.len(), 3);
    assert!(a.preview.error.is_none(), "{:?}", a.preview.error);
    for d in rig.docs.iter().skip(1) {
        assert!(d.preview.error.is_none(), "{:?}", d.preview.error);
    }
    assert!(!a.dirty, "unpacked files are saved files");
}

#[test]
fn the_touchscreen_example_opens_the_way_the_menu_opens_it() {
    // Through `open_example`, which is the path File > Examples takes:
    // unpacked to a directory, the rig read from there, the scene found
    // beside it. Parsing the strings proves the files are good; this
    // proves the editor can get to them.
    let (label, _, ex) = EXAMPLES
        .iter()
        .find(|(l, _, _)| l.starts_with("Touchscreen"))
        .expect("the touchscreen example");
    let mut a = crate::App::new(None, &[]);
    a.open_example(label, ex);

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
    let (_, _, ex) = EXAMPLES
        .iter()
        .find(|(l, _, _)| l.starts_with("Touchscreen"))
        .expect("the touchscreen example");
    let Example::Rig(files) = ex else {
        panic!("it has to be a rig: the menus and the pins live there");
    };
    let rig = copilot::rig::parse(files[0].1).expect("the rig must parse");
    let doc = copilot::scene::parse(files[1].1).expect("the scene must parse");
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
