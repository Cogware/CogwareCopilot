// SPDX-License-Identifier: GPL-3.0-only
//! The example cluster scene, from its file to pixels.

use super::*;

/// The same file the simulator opens, compiled in so the test cannot drift
/// from the example anyone is told to run.
const SCENE: &str = include_str!("../../../examples/cluster.scene");

fn render() -> MemorySurface {
    let doc = copilot::scene::parse(SCENE).expect("the example scene must parse");
    let tree = copilot::scene::build(&doc).expect("the example scene must build");
    let bounds = tree.get(ROOT).unwrap().rect;
    let mut s = MemorySurface::new(
        Size {
            w: bounds.size.w,
            h: bounds.size.h,
        },
        PixelFormat::Bgrx8888,
    );
    compose_all(&mut s, &tree, res(&ImageTable::new(), &AnimTable::new()));
    s
}

#[test]
fn the_example_scene_parses_and_builds() {
    let doc = copilot::scene::parse(SCENE).expect("parse");
    let tree = copilot::scene::build(&doc).expect("build");
    // Root, plus every node the file declares.
    assert!(
        tree.len() > 10,
        "expected a populated tree, got {}",
        tree.len()
    );
    for name in [
        "root", "fuel", "tacho", "rpm", "speed", "coolant", "oil", "volts",
    ] {
        assert!(tree.find(name).is_some(), "{name} missing from the tree");
    }
}

#[test]
fn the_backdrop_covers_the_whole_frame() {
    let s = render();
    let bg = bgr(Color::rgb(0x0d, 0x11, 0x17));
    assert_eq!(px(&s, 0, 0), bg);
    assert_eq!(px(&s, 799, 479), bg);
}

#[test]
fn the_fuel_bar_is_filled_from_the_bottom() {
    // value 0.62 of a 352-tall bar starting at y=64: 218 pixels, so the fill
    // runs from y=198 to y=415. A bar that filled downward would put the
    // boundary at the other end, which is the bug this pins.
    let s = render();
    let fill = bgr(Color::rgb(0x3f, 0xb9, 0x50));
    let track = bgr(Color::rgb(0x16, 0x1b, 0x22));
    assert_eq!(px(&s, 70, 410), fill, "near the bottom should be filled");
    assert_eq!(px(&s, 70, 70), track, "near the top should be track");
    assert_eq!(px(&s, 70, 200), fill, "just inside the fill");
    assert_eq!(px(&s, 70, 195), track, "just above it");
}

#[test]
fn a_horizontal_bar_is_filled_from_the_left() {
    let s = render();
    let fill = bgr(Color::rgb(0x58, 0xa6, 0xff));
    // rpm sits at 150,70 and is 500 wide at 0.45 -> 225 filled.
    assert_eq!(px(&s, 200, 100), fill);
    assert_ne!(px(&s, 600, 100), fill, "past 45% should not be filled");
    assert_eq!(px(&s, 372, 100), fill, "just short of 375");
    assert_ne!(px(&s, 378, 100), fill, "just past it");
}

#[test]
fn a_child_is_drawn_inside_its_parent() {
    // The fuel bar is a child of the frame at 40,60 and is itself at 4,4, so
    // it must land at 44,64 -- not at 4,4.
    let s = render();
    let track = bgr(Color::rgb(0x16, 0x1b, 0x22));
    assert_eq!(
        px(&s, 50, 70),
        track,
        "the bar should be offset by its parent"
    );
}

#[test]
fn a_widget_hanging_off_the_edge_is_clipped_not_wrapped() {
    // The last frame runs to x=900 on an 800-wide surface. If clipping were
    // done by wrapping rather than by intersection, its right edge would
    // reappear on the left of some row.
    let s = render();
    let edge = bgr(Color::rgb(0x8b, 0x94, 0x9e));
    assert_eq!(px(&s, 799, 430), edge, "the frame should reach the edge");
    for y in 420..480 {
        assert_ne!(px(&s, 0, y), edge, "wrapped onto the left edge at row {y}");
    }
}

#[test]
fn rendering_is_deterministic() {
    // Two renders of the same scene must be byte-identical, or the damage
    // tracker has nothing stable to compare against.
    assert_eq!(render().pixels(), render().pixels());
}

#[test]
fn presenting_does_not_disturb_the_pixels() {
    let mut a = render();
    let before = a.pixels().to_vec();
    a.present(None);
    assert_eq!(a.pixels(), &before[..]);
}

#[test]
fn the_speed_label_renders_ink() {
    let doc = copilot::scene::parse(SCENE).expect("parse");
    let tree = copilot::scene::build(&doc).expect("build");
    let bounds = tree.get(ROOT).unwrap().rect;
    let mut s = MemorySurface::new(
        Size {
            w: bounds.size.w,
            h: bounds.size.h,
        },
        PixelFormat::Bgrx8888,
    );
    compose_all(&mut s, &tree, res(&ImageTable::new(), &AnimTable::new()));

    // The panel sits at 140,200 and the label at 20,40 inside it, so the text
    // starts at 160,240 -- two 5x7 glyphs at a 6px advance.
    let text = bgr(Color::rgb(0xf0, 0xf6, 0xfc));
    let ink: usize = (160..175)
        .flat_map(|x| (238..250).map(move |y| (x, y)))
        .filter(|&(x, y)| px(&s, x, y) == text)
        .count();
    assert!(ink > 20, "the speed label drew {ink} pixels of ink");

    // And nothing outside the label's own box.
    assert_ne!(px(&s, 200, 240), text, "ink escaped to the right");
}

#[test]
fn the_cluster_scene_declares_its_animations() {
    let doc = copilot::scene::parse(SCENE).expect("parse");
    let scene = copilot::scene::build_scene(&doc).expect("build");
    assert_eq!(scene.anims.len(), 3, "fuel, rpm and oil are animated");
    assert!(!scene.anims.is_settled(), "looping animations never settle");
}

#[test]
fn ticking_the_clock_changes_what_is_drawn() {
    // The end-to-end proof that time reaches pixels: two renders of the same
    // scene at different clock values must differ.
    let doc = copilot::scene::parse(SCENE).expect("parse");
    let mut scene = copilot::scene::build_scene(&doc).expect("build");
    let bounds = scene.tree.get(ROOT).unwrap().rect;
    let size = Size {
        w: bounds.size.w,
        h: bounds.size.h,
    };

    let mut early = MemorySurface::new(size, PixelFormat::Bgrx8888);
    scene.anims.tick(&mut scene.tree, 0);
    compose_all(
        &mut early,
        &scene.tree,
        res(&ImageTable::new(), &AnimTable::new()),
    );

    // Several capped steps, since one tick may advance at most MAX_STEP_US.
    for i in 1..=12 {
        scene
            .anims
            .tick(&mut scene.tree, i * copilot::anim::MAX_STEP_US);
    }
    let mut later = MemorySurface::new(size, PixelFormat::Bgrx8888);
    compose_all(
        &mut later,
        &scene.tree,
        res(&ImageTable::new(), &AnimTable::new()),
    );

    assert_ne!(early.pixels(), later.pixels(), "nothing moved");
}

#[test]
fn an_animated_scene_reports_damage_so_a_partial_repaint_still_works() {
    // If ticking did not mark damage, the simulator's --damage mode would show
    // a frozen frame while compose_all showed motion -- the exact disagreement
    // that mode exists to surface.
    let doc = copilot::scene::parse(SCENE).expect("parse");
    let mut scene = copilot::scene::build_scene(&doc).expect("build");
    scene.anims.tick(&mut scene.tree, 0);
    scene.tree.clear_damage();
    scene
        .anims
        .tick(&mut scene.tree, copilot::anim::MAX_STEP_US);
    assert!(
        !scene.tree.damage().is_empty(),
        "a moving gauge marked nothing"
    );
}
