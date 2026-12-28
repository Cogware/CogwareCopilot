// SPDX-License-Identifier: GPL-3.0-only
//! The Z31 panels and the rig that places them.

use super::*;

/// The Z31 wired to the bus: the same panel with each instrument bound to
/// the gauge it reads, for the cluster at node 0x01.
const Z31_NORMAL: &str = include_str!("../../../examples/z31-normal.scene");

#[test]
fn the_wired_z31_binds_every_instrument_it_labels() {
    let doc = copilot::scene::parse(Z31_NORMAL).expect("z31-normal must parse");
    let scene = copilot::scene::build_scene(&doc).expect("z31-normal must build");
    assert_eq!(scene.node, Some(1), "the main cluster is node 0x01");

    // Which gauges, deliberately not pinned: this is a panel somebody is still
    // drawing, and a test that names its instruments turns rebinding one into
    // a failing build. What has to hold is that the wiring is *sound*,
    // whatever it has been wired to.
    let bound: Vec<&str> = scene.bindings.iter().map(|b| b.gauge.name).collect();
    assert!(
        bound.len() >= 6,
        "a cluster this size reads more: {bound:?}"
    );

    // The subscription the display derives: one id per gauge, in bus order,
    // asked for once however many widgets show it.
    let wanted = scene.wanted();
    let mut distinct = bound.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
        wanted.len(),
        distinct.len(),
        "one subscription per gauge, however many widgets show it"
    );
    assert!(wanted.windows(2).all(|w| w[0] < w[1]), "{wanted:?}");
    for id in &wanted {
        assert!(
            copilot::cogware_can::gauge_by_id(u16::from(*id)).is_some(),
            "0x{id:02X} is not a gauge"
        );
    }
}

/// The example rig: every display in every mode parses, builds, binds against
/// the real gauge table, needs no asset, and sits on the node the rig says.
///
/// Read from disk rather than compiled in, because the point is that the
/// files name each other and a rig is only as good as the set on the card.
#[test]
fn the_example_rig_and_all_its_scenes_agree() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    let text = std::fs::read_to_string(dir.join("z31.rig")).expect("z31.rig");
    let rig = copilot::rig::parse(&text).expect("the rig parses");
    assert_eq!(rig.modes, ["normal", "sport", "track"]);
    let nodes: Vec<u8> = rig.displays.iter().map(|d| d.node).collect();
    assert_eq!(nodes, [1, 2, 3], "gateway at 0, then the three displays");

    for d in &rig.displays {
        for (m, file) in d.scenes.iter().enumerate() {
            let text =
                std::fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
            let doc = copilot::scene::parse(&text).unwrap_or_else(|e| panic!("{file}: {e:?}"));
            let scene =
                copilot::scene::build_scene(&doc).unwrap_or_else(|e| panic!("{file}: {e:?}"));
            assert_eq!(rig.check(d.node, m, &scene), Ok(()), "{file}");
            assert!(
                !scene.bindings.is_empty(),
                "{file} binds nothing to the bus"
            );
            assert!(
                scene.requests.is_empty(),
                "{file} wants an asset the rig does not ship"
            );
            if d.node != 1 {
                assert_eq!(scene.shape, copilot::scene::Shape::Round, "{file}");
                assert_eq!(scene.tree.get(ROOT).unwrap().rect.size.w, 480, "{file}");
            }
        }
    }
}

/// The loop a display on the bus actually runs, as the README states it:
/// subscribe to what the scene binds, tick the animations, lay the live
/// readings over the top, compose. Here to prove it type-checks -- the
/// animator and the tree are two fields of one `Scene` and are borrowed
/// together -- and that live data wins over an authored animation.
#[test]
fn a_display_ticks_animations_then_lays_the_bus_over_them() {
    use cogware_can::{ACCEL_ENRICH, clear_all};

    let src = r#"{"width":40,"height":10,"root":{"type":"panel","rect":[0,0,40,10],
        "children":[
          {"type":"bar","rect":[0,0,40,10],"name":"demo","value":0.0,
           "animate":{"property":"value","from":0.0,"to":1.0,"duration_ms":1000},
           "bind":{"gauge":"ACCEL_ENRICH","min":0,"max":200}}]}}"#;
    let doc = copilot::scene::parse(src).expect("parse");
    let mut scene = copilot::scene::build_scene(&doc).expect("build");

    // What the display would hand `Subscription::new`.
    assert_eq!(scene.wanted(), vec![0x2E], "ACCEL_ENRICH's id");

    let id = scene.tree.find("demo").expect("the bar");
    // `clear_all` empties the tell-tale banks too, so this waits its turn
    // behind the tests that are lighting them.
    let _banks = banks();
    clear_all();

    // Frame by frame, as a display runs it. The first tick only sets the
    // clock's baseline, and no tick may step further than `MAX_STEP_US`, so
    // half of a one-second animation is the baseline plus five 100ms frames.
    let mut now_us = 0;
    let frame = |scene: &mut copilot::asset::Scene, now: &mut u64| {
        scene.anims.tick(&mut scene.tree, *now);
        let fed = scene.apply_gauges();
        *now += copilot::anim::MAX_STEP_US;
        fed
    };
    for _ in 0..6 {
        // No reading yet: the animation has the widget to itself, which is
        // what lets a bound scene still demonstrate itself in the simulator.
        assert_eq!(frame(&mut scene, &mut now_us), 0);
    }
    let animated = scene.tree.get(id).unwrap().kind.reading().unwrap();
    assert!((animated - 0.5).abs() < 1e-3, "got {animated}");

    // Once the bus speaks, it wins wherever it has something to say.
    ACCEL_ENRICH.set(500); // 50.0 %, scale 10, over a 0..200 range
    assert_eq!(frame(&mut scene, &mut now_us), 1);
    let live = scene.tree.get(id).unwrap().kind.reading().unwrap();
    assert!((live - 0.25).abs() < 1e-3, "got {live}");

    let b = scene.tree.get(ROOT).unwrap().rect;
    let mut s = MemorySurface::new(
        Size {
            w: b.size.w,
            h: b.size.h,
        },
        PixelFormat::Bgrx8888,
    );
    compose_all(
        &mut s,
        &scene.tree,
        res(&ImageTable::new(), &AnimTable::new()),
    );
    ACCEL_ENRICH.clear();
    // A quarter of forty columns is filled, and the rest is not.
    assert_ne!(
        px(&s, 5, 5),
        px(&s, 30, 5),
        "the reading never reached pixels"
    );
    assert_eq!(px(&s, 5, 5), px(&s, 9, 5));
    assert_eq!(px(&s, 10, 5), px(&s, 30, 5));
}

/// The Z31 replica that ships on the SD card, rendered headless.
///
/// The scene lives in this tree, beside the other examples, because it is
/// written entirely in copilot widgets and this is where the renderer that
/// draws it is tested. digidash copies it to the boot partition; a scene the
/// board is meant to boot into must not be able to stop parsing unnoticed.
const Z31: &str = include_str!("../../../examples/z31.scene");

#[test]
fn the_z31_replica_builds_and_draws() {
    let doc = copilot::scene::parse(Z31).expect("z31 scene must parse");
    let scene = copilot::scene::build_scene(&doc).expect("z31 scene must build");
    assert!(
        scene.tree.len() > 30,
        "expected a full panel, got {}",
        scene.tree.len()
    );
    assert_eq!(
        scene.anims.len(),
        1,
        "the tank is the only reading that moves on its own"
    );

    // Every part of the panel this scene draws, by the name it gives it. A
    // replica that quietly loses its oil gauge still renders, which is the
    // whole reason to name them here.
    //
    // The lamps along the top are absent on purpose: on the real car they sit
    // above the display rather than on it.
    for name in [
        "cluster",
        "lens",
        "turn_left",
        "turn_right",
        "speed_box",
        "speed",
        "cruise",
        "tacho",
        "rpm_digits",
        "rpm",
        "power_curve",
        "coolant",
        "coolant_scale",
        "oil",
        "oil_scale",
        "volts",
        "volts_scale",
        "fuel",
        "fuel_scale",
        "oil_lamp",
        "batt_lamp",
    ] {
        assert!(scene.tree.find(name).is_some(), "{name} missing");
    }

    let b = scene.tree.get(ROOT).unwrap().rect;
    let mut s = MemorySurface::new(
        Size {
            w: b.size.w,
            h: b.size.h,
        },
        PixelFormat::Bgrx8888,
    );
    compose_all(
        &mut s,
        &scene.tree,
        res(&ImageTable::new(), &AnimTable::new()),
    );

    // Something was actually drawn across the whole panel, not just a corner.
    let backdrop = bgr(Color::rgb(0x07, 0x09, 0x0c));
    let lit = (0..b.size.h as usize)
        .step_by(7)
        .flat_map(|y| (0..b.size.w as usize).step_by(7).map(move |x| (x, y)))
        .filter(|&(x, y)| px(&s, x, y) != backdrop)
        .count();
    assert!(
        lit > 2000,
        "only {lit} sampled pixels differ from the backdrop"
    );
}

/// Build the Z31 tree and a surface the right size for it.
fn z31() -> (copilot::widget::Tree, MemorySurface) {
    let doc = copilot::scene::parse(Z31).expect("z31 scene must parse");
    let tree = copilot::scene::build(&doc).expect("z31 scene must build");
    let bounds = tree.get(ROOT).unwrap().rect;
    let s = MemorySurface::new(
        Size {
            w: bounds.size.w,
            h: bounds.size.h,
        },
        PixelFormat::Bgrx8888,
    );
    (tree, s)
}

#[test]
fn a_partial_repaint_of_every_widget_matches_a_full_one() {
    // The bug this exists to catch: a widget that draws correctly when the
    // clip is the whole screen but wrongly when it is a rectangle around
    // itself. It shows up as debris left on screen after something moves,
    // which is exactly what nobody notices in a still screenshot.
    let (tree, mut full) = z31();
    compose_all(&mut full, &tree, res(&ImageTable::new(), &AnimTable::new()));

    let mut repainted = 0;
    for i in 0..tree.len() as u32 {
        let id = copilot::widget::NodeId(i);
        let (Some(node), Some(rect)) = (tree.get(id), tree.absolute_rect(id)) else {
            continue;
        };
        if rect.is_empty() {
            continue;
        }
        repainted += 1;

        // Start from the finished frame, scrub one widget's box to a colour
        // the scene never uses, and let the damage path put it back. Rendering
        // afresh rather than copying the buffer: `rendering_is_deterministic`
        // already holds, and the surface exposes no way to write bytes
        // wholesale.
        let mut partial = MemorySurface::new(full.size(), PixelFormat::Bgrx8888);
        compose_all(
            &mut partial,
            &tree,
            res(&ImageTable::new(), &AnimTable::new()),
        );
        for y in rect.top()..rect.bottom() {
            partial.fill_span(rect.left(), y, rect.size.w, Color::rgb(0xff, 0x00, 0xff));
        }

        let mut damage = copilot::render::Damage::default();
        damage.add(rect);
        copilot::render::compose(
            &mut partial,
            &tree,
            &damage,
            res(&ImageTable::new(), &AnimTable::new()),
        );

        assert_eq!(
            partial.pixels(),
            full.pixels(),
            "repainting just {:?} did not reproduce the full frame",
            node.name
        );
    }
    assert!(repainted > 30, "only {repainted} widgets were tried");
}
