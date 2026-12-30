// SPDX-License-Identifier: GPL-3.0-only
//! Soft light handed over as cells is the light the renderer draws itself.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose_all};
use copilot::scene::{build_scene, parse};
use copilot::surface::Soft;
use copilot::{Caps, Color, MemorySurface, PixelFormat, Rect, Size, Surface};

const W: u32 = 200;
const H: u32 = 120;

/// Samples soft light between its cells, as a texture unit does, and leaves
/// everything else to the renderer.
struct Sampler {
    glass: MemorySurface,
    lights: u32,
}

impl Surface for Sampler {
    fn size(&self) -> Size {
        self.glass.size()
    }
    fn format(&self) -> PixelFormat {
        self.glass.format()
    }
    fn caps(&self) -> Caps {
        self.glass.caps()
    }
    fn row_mut(&mut self, y: i32) -> Option<&mut [u8]> {
        self.glass.row_mut(y)
    }
    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        self.glass.fill_span(x, y, count, color);
    }
    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        self.glass.blit_span(x, y, src);
    }
    fn present(&mut self, _damage: Option<Rect>) {}

    fn draw_soft(&mut self, soft: &Soft<'_>) -> bool {
        self.lights += 1;
        let (left, top, w, h) = soft.cells();
        let mut cells = vec![[0u8; 4]; (w * h) as usize];
        for (y, row) in (top..).zip(cells.chunks_exact_mut(w as usize)) {
            (soft.row)(y, left, row);
        }
        // A pixel's place among the cells copied: the one before it, and how
        // far it is from there to the next.
        let place = |pixel: i32, origin: i32, first: i32| {
            let at = ((pixel - origin) as f32 + 0.5) / soft.scale as f32 - 0.5 - first as f32;
            (at.floor() as usize, at.fract())
        };
        for y in soft.area.top()..soft.area.bottom() {
            let (cy, fy) = place(y, soft.origin.1, top);
            let row = self.glass.row_mut(y).expect("the area is on the surface");
            for x in soft.area.left()..soft.area.right() {
                let (cx, fx) = place(x, soft.origin.0, left);
                let of = |i: usize| {
                    let cell = |dx: usize, dy: usize| {
                        let cell: [u8; 4] = cells[(cy + dy) * w as usize + cx + dx];
                        f32::from(cell[i])
                    };
                    let above = cell(0, 0) * (1.0 - fx) + cell(1, 0) * fx;
                    let below = cell(0, 1) * (1.0 - fx) + cell(1, 1) * fx;
                    above * (1.0 - fy) + below * fy
                };
                let kept = 1.0 - of(3) / 255.0;
                let px = &mut row[x as usize * 4..][..3];
                for (byte, i) in px.iter_mut().zip([2, 1, 0]) {
                    *byte = (f32::from(*byte) * kept + of(i)).round() as u8;
                }
            }
        }
        true
    }
}

/// Draw `widget` on a screen that is not black, so what the light leaves of
/// it is compared too. Gives back both pictures and how many lights there were.
fn both(widget: &str) -> (MemorySurface, MemorySurface, u32) {
    let source = format!(
        r##"{{"width":{W},"height":{H},"antialias":true,"root":{{"type":"panel",
            "rect":[0,0,{W},{H}],"background":"#28405c","children":[{widget}]}}}}"##
    );
    let scene = build_scene(&parse(&source).expect("parses")).expect("builds");
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let blank = || MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888);
    let mut plain = blank();
    compose_all(&mut plain, &scene.tree, res);
    let mut sampled = Sampler {
        glass: blank(),
        lights: 0,
    };
    compose_all(&mut sampled, &scene.tree, res);
    (plain, sampled.glass, sampled.lights)
}

#[track_caller]
fn alike(widget: &str, within: u8) {
    let (plain, sampled, lights) = both(widget);
    assert!(lights > 0, "no light was handed over");
    let pixels = plain.pixels().iter().zip(sampled.pixels());
    let (at, gap) = pixels
        .map(|(a, b)| a.abs_diff(*b))
        .enumerate()
        .max_by_key(|(_, gap)| *gap)
        .expect("a picture");
    let (x, y) = (at / 4 % W as usize, at / 4 / W as usize);
    assert!(gap <= within, "{gap} apart at {x},{y}");
}

fn block(at: &str, light: &str) -> String {
    format!(r##"{{"type":"roundrect","rect":{at},"radius":2,"background":"#ff9020ff",{light}}}"##)
}

#[test]
fn a_haze_is_the_same_light_at_every_spread() {
    for spread in [3, 8, 20, 45] {
        let light = format!(r#""haze":{spread},"haze_strength":1.0"#);
        alike(&block("[60,50,80,20]", &light), 3);
    }
}

#[test]
fn a_pool_of_light_is_the_same_light() {
    for spill in [10, 40, 90] {
        let light = format!(r#""spill":{spill},"spill_strength":0.8"#);
        alike(&block("[60,50,80,20]", &light), 3);
    }
}

#[test]
fn light_running_off_the_screen_lies_where_it_did() {
    for at in ["[-10,-6,40,30]", "[175,95,40,30]"] {
        alike(&block(at, r#""haze":24,"haze_strength":1.0"#), 3);
        alike(&block(at, r#""spill":40,"spill_strength":0.8"#), 3);
    }
}
