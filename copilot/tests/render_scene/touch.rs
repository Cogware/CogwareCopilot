// SPDX-License-Identifier: GPL-3.0-only
//! Touch, pages and tell-tales in the touch example.

use super::*;

/// Render a scene's tree, so a page turn can be checked in pixels rather than
/// only in the tree that produced them.
fn render_tree(scene: &copilot::asset::Scene, menus: &[copilot::menu::Menu]) -> MemorySurface {
    let bounds = scene.tree.get(ROOT).unwrap().rect;
    let mut s = MemorySurface::new(bounds.size, PixelFormat::Bgrx8888);
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    compose_all(
        &mut s,
        &scene.tree,
        Resources {
            images: &images,
            anims: &anims,
            font: FONT.get_or_init(default_font),
            menus,
            fonts: &[],
        },
    );
    s
}

#[test]
fn the_touch_example_binds_against_the_real_tables() {
    // Every gauge, unit and tell-tale it names resolves, or it would not have
    // built -- which is the whole point of resolving them at build time.
    let scene = touch_scene();
    assert!(!scene.hotspots.is_empty(), "nothing in it can be pressed");
    assert!(
        scene.bindings.iter().any(|b| b.indicator.is_some()),
        "no tell-tale is bound"
    );
    assert!(
        scene.bindings.iter().any(|b| b.gauge.name == "GPS_SPEED"),
        "the GPS page reads nothing"
    );
    assert!(
        scene.bindings.iter().any(|b| b.gauge.name == "ODOMETER"),
        "the trip page reads nothing"
    );
}

#[test]
fn it_subscribes_to_the_two_tell_tale_banks_as_ordinary_gauges() {
    // A display asks for gauge ids, and the banks are gauges, so nothing
    // about the subscription path had to learn what an indicator is.
    let wanted = touch_scene().wanted();
    assert!(wanted.contains(&(cogware_can::INDICATORS1.id as u8)));
    assert!(wanted.contains(&(cogware_can::INDICATORS2.id as u8)));
}

#[test]
fn swiping_turns_the_page_and_repaints_both() {
    use copilot::input::{Dir, Gesture};
    use copilot::{Point, scene::Event};

    let mut scene = touch_scene();
    let pager = scene
        .tree
        .find("pages")
        .expect("the example names its pager");
    assert_eq!(scene.tree.get(pager).unwrap().kind.page(), Some(0));
    let menus = copilot::rig::parse(MENU_RIG)
        .expect("the rig must parse")
        .menus;
    assert!(
        count_of(&render_tree(&scene, &menus), [0x3f, 0xb9, 0x50]) > 0,
        "the first page has no tachometer green to lose"
    );

    scene.tree.clear_damage();
    let swipe = Gesture::Swipe {
        from: Point { x: 240, y: 240 },
        to: Point { x: 60, y: 240 },
        dir: Dir::Left,
    };
    assert_eq!(
        scene.touch(swipe),
        Some(Event::Paged {
            pager,
            page: 1,
            from: 0
        }),
        "a swipe left brings the next page on"
    );
    assert!(
        !scene.tree.damage().is_empty(),
        "the page that went and the one that came both need painting"
    );

    // And it shows: the trip page's heading is on the screen, the tachometer
    // that was there is not.
    let after = render_tree(&scene, &menus);
    assert_eq!(
        count_of(&after, [0x3f, 0xb9, 0x50]),
        0,
        "the tachometer's green is still on the screen"
    );
}

#[test]
fn tapping_an_arrow_turns_the_page_the_swipe_would_have() {
    use copilot::input::Gesture;
    use copilot::{Point, scene::Event};

    let mut scene = touch_scene();
    let pager = scene.tree.find("pages").unwrap();
    // The right-hand arrow, whose rect the example puts at [432, 216, 40, 48].
    let arrow = Point { x: 452, y: 240 };
    assert!(scene.hotspot_at(arrow).is_some(), "nothing to press there");
    assert_eq!(
        scene.touch(Gesture::Tap(arrow)),
        Some(Event::Paged {
            pager,
            page: 1,
            from: 0
        })
    );
}

#[test]
fn a_button_over_a_menu_asks_the_host_to_press_it() {
    use copilot::input::{Dir, Gesture};
    use copilot::menu::Button;
    use copilot::{Point, scene::Event};

    let mut scene = touch_scene();
    // Onto the trip page, where the menu buttons live.
    scene.touch(Gesture::Swipe {
        from: Point { x: 240, y: 240 },
        to: Point { x: 60, y: 240 },
        dir: Dir::Left,
    });
    // The OK button, at [248, 366, 64, 48].
    assert_eq!(
        scene.touch(Gesture::Tap(Point { x: 280, y: 390 })),
        Some(Event::Menu {
            menu: "display".into(),
            button: Button::Centre
        }),
        "the menus live on the rig, so the scene can only say what was asked"
    );
}

#[test]
fn a_button_on_a_hidden_page_cannot_be_pressed() {
    use copilot::Point;

    // The OK button is on page 1 and page 0 is up, so the finger lands on the
    // tachometer instead. A hotspot that answered from behind another page
    // would be the worst kind of bug: invisible, and on a moving car.
    let scene = touch_scene();
    assert!(scene.hotspot_at(Point { x: 280, y: 390 }).is_none());
}

#[test]
fn a_lit_tell_tale_shows_and_an_out_one_hides() {
    use cogware_can::indicators::{Indicator, IndicatorSet};

    let _banks = banks();
    let mut scene = touch_scene();
    let word = scene
        .tree
        .find("low fuel")
        .or_else(|| {
            // The label has no name in the example; find it by its text.
            (0..scene.tree.len() as u32)
                .map(copilot::widget::NodeId)
                .find(|id| {
                    scene
                        .tree
                        .get(*id)
                        .and_then(|n| n.kind.text())
                        .is_some_and(|t| t == "LOW FUEL")
                })
        })
        .expect("the example has a low-fuel warning");

    let mut set = IndicatorSet::new();
    set.set(Indicator::LowFuel, true);
    cogware_can::indicators::apply(set);
    scene.apply_gauges();
    assert!(scene.tree.get(word).unwrap().visible, "lit, so it shows");

    cogware_can::indicators::apply(IndicatorSet::new());
    scene.apply_gauges();
    assert!(!scene.tree.get(word).unwrap().visible, "out, so it hides");
}

#[test]
fn a_pressed_button_is_drawn_lighter_than_one_at_rest() {
    let doc = copilot::scene::parse(
        r##"{"width":40,"height":40,"root":{"type":"panel","rect":[0,0,40,40],"children":[
            {"type":"roundrect","rect":[0,0,40,40],"radius":0,"background":"#202020",
             "touch":{"action":"emit","name":"x"}}]}}"##,
    )
    .unwrap();
    let mut scene = copilot::scene::build_scene(&doc).unwrap();
    let at_rest = render_tree(&scene, &[]);
    scene.touch(copilot::input::Gesture::Press(copilot::Point {
        x: 20,
        y: 20,
    }));
    let pressed = render_tree(&scene, &[]);
    let blue = |s: &MemorySurface| s.pixels()[20 * s.stride() + 20 * 4];
    assert!(
        blue(&pressed) > blue(&at_rest),
        "{} is no lighter than {}",
        blue(&pressed),
        blue(&at_rest)
    );
}

#[test]
fn a_pressed_widget_with_no_fill_is_veiled_instead() {
    let doc = copilot::scene::parse(
        r##"{"width":40,"height":40,"root":{"type":"panel","rect":[0,0,40,40],
            "background":"#202020","children":[
            {"type":"label","rect":[0,0,40,40],"text":"","touch":{"action":"emit","name":"x"}}]}}"##,
    )
    .unwrap();
    let mut scene = copilot::scene::build_scene(&doc).unwrap();
    let at_rest = render_tree(&scene, &[]);
    scene.touch(copilot::input::Gesture::Press(copilot::Point {
        x: 20,
        y: 20,
    }));
    let pressed = render_tree(&scene, &[]);
    let blue = |s: &MemorySurface| s.pixels()[20 * s.stride() + 20 * 4];
    assert!(blue(&pressed) > blue(&at_rest));
}
