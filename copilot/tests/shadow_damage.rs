// SPDX-License-Identifier: GPL-3.0-only
//! A widget that casts a shadow, changed a little at a time and repainted
//! only where the tree says, must look the same as one repainted whole.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose, compose_all};
use copilot::widget::shadow::Shadow;
use copilot::widget::{Kind, NeedleShape, Node, NodeId, ROOT, Tree};
use copilot::{Color, MemorySurface, PixelFormat, Rect, Size};

const W: u32 = 160;
const H: u32 = 160;

fn surface() -> MemorySurface {
    MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888)
}

fn node(rect: Rect, kind: Kind) -> Node {
    Node {
        rect,
        kind,
        visible: true,
        antialias: Some(true),
        lean: 0,
        name: None,
        children: Vec::new(),
        parent: None,
    }
}

/// `kind` in the middle of a lit panel, casting a half-clear shadow.
fn scene(kind: Kind, light: i32) -> (Tree, NodeId) {
    let all = Rect::new(0, 0, W, H);
    let mut tree = Tree::new(all);
    let face = Kind::Panel {
        background: Color::rgb(180, 170, 150),
    };
    tree.push(ROOT, node(all, face)).expect("panel");
    let id = tree
        .push(ROOT, node(Rect::new(30, 30, 100, 100), kind))
        .expect("widget");
    tree.set_light(light);
    let cast = Shadow {
        distance: 9,
        color: Color::rgba(0, 0, 0, 120),
    };
    tree.set_shadow(id, Some(cast)).expect("a shadow");
    (tree, id)
}

/// Change the tree with `step` two hundred times, repainting only the damage,
/// and compare with a whole repaint after each.
fn walk(what: &str, mut tree: Tree, mut step: impl FnMut(&mut Tree, u32)) {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let mut incremental = surface();
    compose_all(&mut incremental, &tree, res);
    tree.clear_damage();
    for i in 1..=200 {
        step(&mut tree, i);
        compose(&mut incremental, &tree, tree.damage(), res);
        tree.clear_damage();
        let mut whole = surface();
        compose_all(&mut whole, &tree, res);
        assert!(
            incremental.pixels() == whole.pixels(),
            "{what}: step {i} left an old shadow or an old widget behind"
        );
    }
}

fn needle() -> Kind {
    Kind::Needle {
        start: 225,
        end: 495,
        value: 0.0,
        width: 9,
        color: Color::rgb(220, 60, 60),
        hub: 9,
        shape: NeedleShape::Taper,
        tip: 2,
        tail: 16,
        inset: 0,
        length: 0,
        points: Vec::new(),
        image: 0,
        pivot: None,
        hub_color: Color::rgb(40, 40, 40),
        cap: 3,
        cap_color: Color::rgb(200, 200, 200),
    }
}

#[test]
fn a_sweeping_needle_takes_its_shadow_with_it_wherever_the_light_is() {
    for light in [315, 0, 90, 200] {
        let (tree, id) = scene(needle(), light);
        walk(&format!("needle lit from {light}"), tree, |t, i| {
            t.set_reading(id, i as f32 / 200.0).expect("a reading");
        });
    }
}

#[test]
fn a_filling_arc_and_a_counting_readout_take_theirs() {
    let arc = Kind::Arc {
        start: 225,
        end: 495,
        value: 0.0,
        thickness: 12,
        fill: Color::rgb(0, 200, 60),
        track: Color::rgb(30, 30, 30),
        zones: Vec::new(),
        segments: 0,
        gap: 0,
        cursor: None,
        cursor_size: 0,
        lights: copilot::widget::Lights::Bar,
    };
    let (tree, id) = scene(arc, 315);
    walk("arc", tree, |t, i| {
        t.set_reading(id, i as f32 / 200.0).expect("a reading");
    });

    let digits = Kind::SevenSeg {
        text: "000".into(),
        color: Color::WHITE,
        ghost: Color::rgb(40, 40, 40),
        thickness: 5,
        digits: 3,
        style: copilot::widget::readout::SegStyle::default(),
    };
    let (tree, id) = scene(digits, 120);
    walk("readout", tree, |t, i| {
        t.set_text(id, &format!("{:03}", i * 7 % 1000))
            .expect("text");
    });
}

#[test]
fn moving_hiding_and_relighting_a_widget_leaves_nothing_behind() {
    let (tree, id) = scene(needle(), 315);
    walk("moves", tree, |t, i| match i % 4 {
        0 => t
            .set_rect(id, Rect::new(20 + (i as i32 % 30), 30, 100, 100))
            .expect("a move"),
        1 => t.set_visible(id, i % 8 != 1).expect("a show or hide"),
        2 => t.set_light(i as i32 * 13),
        _ => {
            let cast = Shadow {
                distance: i % 20,
                color: Color::rgba(0, 0, 0, 120),
            };
            t.set_shadow(id, Some(cast)).expect("a shadow");
        }
    });
}
