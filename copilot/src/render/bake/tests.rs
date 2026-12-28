// SPDX-License-Identifier: GPL-3.0-only
//! Tests for faces drawn once and held by the backend.

use alloc::vec::Vec;

use super::*;
use crate::asset::{AnimTable, ImageTable};
use crate::font::default_font;
use crate::render::{Resources, compose_all};
use crate::surface::Primitive;
use crate::widget::Node;
use crate::widget::mech::{Bezel, Dial};

/// A backend that keeps what it is offered and counts what reaches it.
#[derive(Default)]
struct Gpu {
    keeps: bool,
    held: Vec<(TextureId, Vec<Color>, u32, u32)>,
    quads: Vec<(TextureId, Rect, Rect)>,
    prims: Vec<(Primitive, Color, bool)>,
    outlines: Vec<(Color, bool)>,
    spans: usize,
}

impl Surface for Gpu {
    fn size(&self) -> Size {
        Size { w: 200, h: 200 }
    }
    fn format(&self) -> PixelFormat {
        PixelFormat::Rgb565
    }
    fn fill_span(&mut self, _x: i32, _y: i32, _n: u32, _c: Color) {
        self.spans += 1;
    }
    fn blit_span(&mut self, _x: i32, _y: i32, _s: &[Color]) {
        self.spans += 1;
    }
    fn blend_span(&mut self, _x: i32, _y: i32, _s: &[Color]) {
        self.spans += 1;
    }
    fn upload(&mut self, id: TextureId, pixels: &[Color], w: u32, h: u32) -> bool {
        if self.keeps {
            self.held.push((id, pixels.to_vec(), w, h));
        }
        self.keeps
    }
    fn draw_texture(&mut self, id: TextureId, dst: Rect, area: Rect) -> bool {
        let held = self.held.iter().any(|(have, ..)| *have == id);
        if held {
            self.quads.push((id, dst, area));
        }
        held
    }
    fn draw_primitive(&mut self, p: Primitive, _area: Rect, c: Color, aa: bool) -> bool {
        self.prims.push((p, c, aa));
        self.keeps
    }
    fn draw_outline(&mut self, _p: &[(f32, f32)], _area: Rect, c: Color, aa: bool) -> bool {
        self.outlines.push((c, aa));
        self.keeps
    }
    fn release(&mut self, id: TextureId) {
        self.held.retain(|(have, ..)| *have != id);
    }
    fn present(&mut self, _damage: Option<Rect>) {}
}

/// A bezel 100 across with a dial 80 across inside it, on a clear root.
fn cluster() -> (Tree, NodeId, NodeId) {
    let mut tree = Tree::new(Rect::new(0, 0, 200, 200));
    let node = |rect, kind| Node {
        rect,
        kind,
        visible: true,
        antialias: Some(true),
        lean: 0,
        name: None,
        children: Vec::new(),
        parent: None,
    };
    let rim = tree
        .push(
            ROOT,
            node(
                Rect::new(20, 30, 100, 100),
                Kind::Bezel(Bezel {
                    thickness: 10,
                    light: Color::WHITE,
                    dark: Color::BLACK,
                    from: 315,
                }),
            ),
        )
        .unwrap();
    let face = tree
        .push(
            ROOT,
            node(
                Rect::new(30, 40, 80, 80),
                Kind::Dial(Dial {
                    color: Color::rgb(200, 0, 0),
                    edge: Color::rgb(90, 0, 0),
                    recess: 6,
                    recess_color: Color::BLACK,
                    from: 315,
                }),
            ),
        )
        .unwrap();
    (tree, rim, face)
}

fn compose(gpu: &mut Gpu, tree: &Tree) {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    compose_all(gpu, tree, res);
}

#[test]
fn each_face_is_offered_once_as_a_picture_with_clear_corners() {
    let (tree, rim, face) = cluster();
    let mut gpu = Gpu {
        keeps: true,
        ..Gpu::default()
    };
    assert_eq!(upload_faces(&mut gpu, &tree), 2);
    let (id, pixels, w, h) = &gpu.held[0];
    assert_eq!((*id, *w, *h), (TextureId::Face { node: rim.0 }, 100, 100));
    assert_eq!(pixels.len(), 100 * 100);
    assert!(pixels[0].is_transparent(), "the corner");
    assert!(pixels[50 * 100 + 50].is_transparent(), "the hole");
    assert!(pixels[50 * 100 + 4].is_opaque(), "the ring");

    let (id, pixels, ..) = &gpu.held[1];
    assert_eq!(*id, TextureId::Face { node: face.0 });
    assert_eq!(pixels[40 * 80 + 40], Color::rgb(200, 0, 0), "the centre");
    // The rim's shadow is in the picture, on the top-left and not opposite.
    assert!(pixels[14 * 80 + 14].r < pixels[65 * 80 + 65].r / 2);
    // And the edge keeps its coverage for the backend to blend with.
    assert!(pixels.iter().any(|c| !c.is_opaque() && !c.is_transparent()));
}

#[test]
fn a_held_face_is_drawn_as_one_quad_and_no_spans() {
    let (tree, rim, face) = cluster();
    let mut gpu = Gpu {
        keeps: true,
        ..Gpu::default()
    };
    upload_faces(&mut gpu, &tree);
    compose(&mut gpu, &tree);
    assert_eq!(gpu.spans, 0);
    assert_eq!(
        gpu.quads,
        [
            (
                TextureId::Face { node: rim.0 },
                Rect::new(20, 30, 100, 100),
                Rect::new(20, 30, 100, 100)
            ),
            (
                TextureId::Face { node: face.0 },
                Rect::new(30, 40, 80, 80),
                Rect::new(30, 40, 80, 80)
            ),
        ]
    );
}

#[test]
fn a_backend_that_keeps_nothing_still_gets_the_faces_as_spans() {
    let (tree, ..) = cluster();
    let mut gpu = Gpu::default();
    assert_eq!(upload_faces(&mut gpu, &tree), 0);
    compose(&mut gpu, &tree);
    assert!(gpu.quads.is_empty());
    assert!(gpu.spans > 100);
}

#[test]
fn releasing_gives_every_face_back() {
    let (tree, ..) = cluster();
    let mut gpu = Gpu {
        keeps: true,
        ..Gpu::default()
    };
    upload_faces(&mut gpu, &tree);
    release_faces(&mut gpu, &tree);
    assert!(gpu.held.is_empty());
    compose(&mut gpu, &tree);
    assert!(gpu.spans > 100, "and they are spans again");
}

#[test]
fn a_face_too_big_to_draw_once_is_not_offered() {
    let (mut tree, rim, _) = cluster();
    tree.set_rect(rim, Rect::new(0, 0, 4096, 4096)).unwrap();
    let mut gpu = Gpu {
        keeps: true,
        ..Gpu::default()
    };
    assert_eq!(upload_faces(&mut gpu, &tree), 1);
}
