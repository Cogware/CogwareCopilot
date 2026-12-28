// SPDX-License-Identifier: GPL-3.0-only
//! Tests for shadows: where they fall, how they blend, and what hardware is
//! offered.

use alloc::vec::Vec;

use super::*;
use crate::MemorySurface;
use crate::asset::{AnimTable, ImageTable};
use crate::font::default_font;
use crate::render::compose_all;
use crate::widget::shadow::Shadow;
use crate::widget::{NeedleShape, Node, NodeId, ROOT, Tree};

const SIDE: u32 = 100;
const HALF: Color = Color::rgba(0, 0, 0, 128);

fn node(rect: Rect, kind: Kind) -> Node {
    Node {
        rect,
        kind,
        visible: true,
        antialias: Some(false),
        lean: 0,
        name: None,
        children: Vec::new(),
        parent: None,
    }
}

/// A grey panel filling the screen with a white square in the middle of it.
fn square() -> (Tree, NodeId) {
    let all = Rect::new(0, 0, SIDE, SIDE);
    let mut tree = Tree::new(all);
    let grey = Kind::Panel {
        background: Color::rgb(200, 200, 200),
    };
    tree.push(ROOT, node(all, grey)).unwrap();
    let white = Kind::Panel {
        background: Color::WHITE,
    };
    let id = tree
        .push(ROOT, node(Rect::new(40, 40, 20, 20), white))
        .unwrap();
    (tree, id)
}

fn draw<S: Surface>(surface: &mut S, tree: &Tree) {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    compose_all(surface, tree, res);
}

fn red(tree: &Tree, x: usize, y: usize) -> u8 {
    let mut s = MemorySurface::new(Size { w: SIDE, h: SIDE }, PixelFormat::Bgrx8888);
    draw(&mut s, tree);
    s.pixels()[y * s.stride() + x * 4 + 2]
}

#[test]
fn a_shadow_falls_directly_away_from_the_light() {
    let (mut tree, id) = square();
    let cast = Shadow {
        distance: 10,
        color: HALF,
    };
    tree.set_shadow(id, Some(cast)).unwrap();
    for (light, fall) in [
        (315, (7, 7)),
        (0, (0, 10)),
        (90, (-10, 0)),
        (180, (0, -10)),
        (270, (10, 0)),
        (-45, (7, 7)),
        (675, (7, 7)),
    ] {
        tree.set_light(light);
        assert_eq!(tree.shadow_offset(id), Some(fall), "lit from {light}");
    }
}

#[test]
fn a_shadow_lets_what_is_behind_it_show_and_lies_under_its_widget() {
    let (mut tree, id) = square();
    assert_eq!(
        red(&tree, 63, 63),
        200,
        "bare panel before there is a shadow"
    );
    let cast = Shadow {
        distance: 10,
        color: HALF,
    };
    tree.set_shadow(id, Some(cast)).unwrap();
    // Half-clear black over 200 grey, where the shadow shows past the square.
    let shaded = red(&tree, 63, 63);
    assert!((98..=102).contains(&shaded), "{shaded}");
    assert_eq!(red(&tree, 50, 50), 255, "the square is over its own shadow");
    assert_eq!(red(&tree, 35, 35), 200, "nothing on the lit side");
    assert_eq!(red(&tree, 68, 68), 200, "nor past where it falls");

    // A solid shadow is written as it is.
    let solid = Shadow {
        distance: 10,
        color: Color::rgb(9, 9, 9),
    };
    tree.set_shadow(id, Some(solid)).unwrap();
    assert_eq!(red(&tree, 63, 63), 9);
}

#[test]
fn taking_a_shadow_away_leaves_nothing_and_says_what_to_repaint() {
    let (mut tree, id) = square();
    let cast = Shadow {
        distance: 10,
        color: HALF,
    };
    tree.set_shadow(id, Some(cast)).unwrap();
    tree.clear_damage();
    for gone in [
        None,
        Some(Shadow {
            distance: 0,
            ..cast
        }),
        Some(Shadow {
            color: Color::TRANSPARENT,
            ..cast
        }),
    ] {
        tree.set_shadow(id, Some(cast)).unwrap();
        tree.clear_damage();
        tree.set_shadow(id, gone).unwrap();
        assert_eq!(tree.shadow(id), None);
        let fallen = Rect::new(47, 47, 20, 20);
        assert!(
            tree.damage()
                .rects()
                .iter()
                .any(|r| r.contains_rect(fallen))
        );
        assert_eq!(red(&tree, 63, 63), 200);
    }
    assert_eq!(tree.set_shadow(NodeId(99), Some(cast)), None);
}

#[test]
fn a_change_to_a_widget_marks_where_its_shadow_changes_too() {
    let all = Rect::new(0, 0, SIDE, SIDE);
    let mut tree = Tree::new(all);
    let label = Kind::Label {
        text: "12".into(),
        color: Color::WHITE,
        scale: 1,
        align: crate::widget::Align::Left,
        valign: crate::widget::VAlign::Top,
        font: 0,
    };
    let id = tree
        .push(ROOT, node(Rect::new(10, 10, 30, 10), label))
        .unwrap();
    let cast = Shadow {
        distance: 20,
        color: HALF,
    };
    tree.set_light(0);
    tree.set_shadow(id, Some(cast)).unwrap();
    tree.clear_damage();
    tree.set_text(id, "13").unwrap();
    let marked = tree.damage().rects();
    assert!(
        marked
            .iter()
            .any(|r| r.contains_rect(Rect::new(10, 10, 30, 10)))
    );
    assert!(
        marked
            .iter()
            .any(|r| r.contains_rect(Rect::new(10, 30, 30, 10)))
    );
}

/// A backend that takes every shape and records what it was offered.
#[derive(Default)]
struct Gpu {
    prims: Vec<(&'static str, Color, bool)>,
    rects: Vec<(Rect, Color)>,
    blended: usize,
    solid: usize,
    declines: bool,
}

impl Surface for Gpu {
    fn size(&self) -> Size {
        Size { w: SIDE, h: SIDE }
    }
    fn format(&self) -> PixelFormat {
        PixelFormat::Rgb565
    }
    fn fill_span(&mut self, _x: i32, _y: i32, _n: u32, _c: Color) {
        self.solid += 1;
    }
    fn blit_span(&mut self, _x: i32, _y: i32, _s: &[Color]) {
        self.solid += 1;
    }
    fn blend_span(&mut self, _x: i32, _y: i32, _s: &[Color]) {
        self.blended += 1;
    }
    fn draw_rect(&mut self, rect: Rect, color: Color) -> bool {
        self.rects.push((rect, color));
        !self.declines
    }
    fn draw_primitive(&mut self, p: Primitive, _area: Rect, c: Color, aa: bool) -> bool {
        let name = match p {
            Primitive::Line { .. } => "line",
            Primitive::Disc { .. } => "disc",
            _ => "other",
        };
        self.prims.push((name, c, aa));
        !self.declines
    }
    fn present(&mut self, _damage: Option<Rect>) {}
}

fn pointer() -> Tree {
    let all = Rect::new(0, 0, SIDE, SIDE);
    let mut tree = Tree::new(all);
    let needle = Kind::Needle {
        start: 0,
        end: 360,
        value: 0.0,
        width: 4,
        color: Color::rgb(250, 0, 0),
        hub: 6,
        shape: NeedleShape::Bar,
        tip: 0,
        tail: 0,
        inset: 0,
        length: 0,
        points: Vec::new(),
        image: 0,
        pivot: None,
        hub_color: Color::rgb(0, 250, 0),
        cap: 0,
        cap_color: Color::BLACK,
    };
    let mut n = node(all, needle);
    n.antialias = Some(true);
    let id = tree.push(ROOT, n).unwrap();
    let cast = Shadow {
        distance: 6,
        color: HALF,
    };
    tree.set_shadow(id, Some(cast)).unwrap();
    tree
}

#[test]
fn hardware_is_offered_a_shadow_as_the_widgets_own_shapes_to_blend() {
    let mut gpu = Gpu::default();
    draw(&mut gpu, &pointer());
    assert_eq!((gpu.solid, gpu.blended), (0, 0));
    assert_eq!(
        gpu.prims,
        [
            ("line", HALF, true),
            ("disc", HALF, true),
            ("line", Color::rgb(250, 0, 0), true),
            ("disc", Color::rgb(0, 250, 0), true),
        ]
    );

    // A flat widget is a rectangle either way, in the shadow's colour first.
    let (mut tree, id) = square();
    let cast = Shadow {
        distance: 10,
        color: HALF,
    };
    tree.set_shadow(id, Some(cast)).unwrap();
    let mut gpu = Gpu::default();
    draw(&mut gpu, &tree);
    assert_eq!(gpu.rects[1], (Rect::new(47, 47, 20, 20), HALF));
    assert_eq!(gpu.rects[2], (Rect::new(40, 40, 20, 20), Color::WHITE));
    assert_eq!((gpu.solid, gpu.blended), (0, 0));
}

#[test]
fn a_shadow_hardware_declines_is_blended_in_spans_and_never_written_solid() {
    let (mut tree, id) = square();
    let cast = Shadow {
        distance: 10,
        color: HALF,
    };
    tree.set_shadow(id, Some(cast)).unwrap();
    let (mut with, mut without) = (
        Gpu {
            declines: true,
            ..Gpu::default()
        },
        Gpu {
            declines: true,
            ..Gpu::default()
        },
    );
    draw(&mut with, &tree);
    tree.set_shadow(id, None).unwrap();
    draw(&mut without, &tree);
    assert_eq!(with.blended, 20, "one blended span a row of the shadow");
    assert_eq!(with.solid, without.solid, "and not one more solid one");
}

#[test]
fn a_widget_that_is_only_its_haze_leaves_its_own_box_to_the_haze() {
    let src = r##"{"width":60,"height":60,"root":{"type":"panel","rect":[0,0,60,60],"children":[
        {"type":"led","rect":[20,20,20,20],"color":"#ffffff","level":1.0,"haze":8,"haze_only":true}]}}"##;
    let tree = crate::scene::build(&crate::scene::parse(src).unwrap()).unwrap();
    let (images, anims) = (
        crate::asset::ImageTable::new(),
        crate::asset::AnimTable::new(),
    );
    let font = crate::font::default_font();
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        fonts: &[],
        menus: &[],
    };
    let mut s =
        crate::MemorySurface::new(crate::Size { w: 60, h: 60 }, crate::PixelFormat::Bgrx8888);
    crate::render::compose_all(&mut s, &tree, res);
    let at = |x: usize, y: usize| s.pixels()[y * s.stride() + x * 4];
    // Light past the box, and no solid lamp in the middle of it.
    assert!(at(15, 30) > 0, "no haze outside the box");
    assert!(at(30, 30) < 255, "the lamp itself was drawn");
    assert!(
        at(30, 30) > at(13, 30),
        "the haze is not strongest at its middle"
    );
}
