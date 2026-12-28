// SPDX-License-Identifier: GPL-3.0-only
//! A surface that cannot be read back, as a framebuffer too slow to read is
//! given to the renderer: what reaches it, and in how many calls.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Damage, Resources, compose, compose_all};
use copilot::widget::Tree;
use copilot::{Color, MemorySurface, PixelFormat, Rect, Size, Surface};

const W: u32 = 240;
const H: u32 = 120;

/// Written through the two required methods and never read, counting the
/// calls each takes.
struct WriteOnly {
    glass: MemorySurface,
    fills: u32,
    blits: u32,
}

impl WriteOnly {
    fn new() -> Self {
        Self {
            glass: MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888),
            fills: 0,
            blits: 0,
        }
    }
}

impl Surface for WriteOnly {
    fn size(&self) -> Size {
        self.glass.size()
    }
    fn format(&self) -> PixelFormat {
        self.glass.format()
    }
    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        self.fills += 1;
        self.glass.fill_span(x, y, count, color);
    }
    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        self.blits += 1;
        self.glass.blit_span(x, y, src);
    }
    fn present(&mut self, _damage: Option<Rect>) {}
}

fn tree(widgets: &str) -> Tree {
    let text = format!(
        r##"{{"width":240,"height":120,"antialias":true,"root":
        {{"type":"panel","rect":[0,0,240,120],"background":"#101418","children":[{widgets}]}}}}"##
    );
    let doc = copilot::scene::parse(&text).expect("scene must parse");
    copilot::scene::build(&doc).expect("scene must build")
}

fn shot(tree: &Tree) -> WriteOnly {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let mut glass = WriteOnly::new();
    compose_all(&mut glass, tree, res);
    glass
}

#[test]
fn what_is_blended_reaches_it_solid_where_half_covered_and_a_run_at_a_time() {
    let mut glass = WriteOnly::new();
    let (solid, faint) = (
        Color::rgba(200, 100, 50, 128),
        Color::rgba(200, 100, 50, 127),
    );
    let mut span = vec![solid; 5];
    span.push(faint);
    span.extend([solid; 2]);
    glass.blend_span(10, 3, &span);
    assert_eq!((glass.blits, glass.fills), (2, 0), "a call for each run");
    let px = |x: usize| glass.glass.pixels()[(3 * W as usize + x) * 4..][..3].to_vec();
    for x in [10, 14, 16, 17] {
        assert_eq!(px(x), [50, 100, 200], "pixel {x} is at least half covered");
    }
    for x in [9, 15, 18] {
        assert_eq!(px(x), [0, 0, 0], "pixel {x} is not");
    }

    // More than one call holds is still every pixel, in as few as hold them.
    let mut glass = WriteOnly::new();
    glass.blend_span(0, 0, &[solid; 200]);
    assert!(glass.blits <= 4, "{} calls for 200 pixels", glass.blits);
    assert!(
        glass.glass.pixels()[..200 * 4]
            .chunks(4)
            .all(|p| p[..3] == [50, 100, 200])
    );

    // One colour with nothing showing through it is a fill.
    let mut glass = WriteOnly::new();
    glass.blend_run(0, 0, 200, Color::rgb(1, 2, 3));
    assert_eq!((glass.blits, glass.fills), (0, 1));
}

#[test]
fn a_haze_too_faint_for_it_to_show_is_not_drawn_and_one_strong_enough_is() {
    let readout = |haze: &str| {
        tree(&format!(
            r##"{{"type":"sevenseg","rect":[30,30,180,60],"text":"188","digits":3,"thickness":7,
            "color":"#d6fff0","ghost":"#00000000"{haze}}},
            {{"type":"led","rect":[200,5,30,14],"color":"#ff3b45","off":"#2b1113","level":1.0{haze}}}"##
        ))
    };
    let plain = shot(&readout(""));
    let faint = shot(&readout(r#","haze":6,"haze_strength":0.45"#));
    assert!(
        faint.glass.pixels() == plain.glass.pixels(),
        "a haze under half strength showed on a surface that cannot blend"
    );
    assert_eq!(
        (faint.fills, faint.blits),
        (plain.fills, plain.blits),
        "a haze that cannot show was still sent"
    );
    let strong = shot(&readout(r#","haze":6,"haze_strength":1.0"#));
    assert!(strong.glass.pixels() != plain.glass.pixels());
}

#[test]
fn damage_that_overlaps_is_painted_once() {
    // Half clear over white: blended twice it would be darker.
    let tree = tree(
        r##"{"type":"panel","rect":[20,20,200,80],"background":"#ffffff"},
        {"type":"panel","rect":[40,30,160,60],"background":"#00000080"},
        {"type":"sevenseg","rect":[50,35,140,50],"text":"42","thickness":6,"color":"#40ff80",
         "ghost":"#00000000","haze":5,"haze_strength":0.9}"##,
    );
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let new = || MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888);
    let mut whole = new();
    compose_all(&mut whole, &tree, res);
    let mut parts = new();
    compose_all(&mut parts, &tree, res);
    let mut damage = Damage::new();
    for rect in [
        Rect::new(30, 25, 80, 40),
        Rect::new(90, 40, 80, 50),
        Rect::new(100, 30, 20, 20),
        Rect::new(200, 100, 10, 10),
    ] {
        damage.add(rect);
    }
    compose(&mut parts, &tree, &damage, res);
    assert!(parts.pixels() == whole.pixels());
}
