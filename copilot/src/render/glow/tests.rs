// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the haze: that it falls away smoothly, alike on every side,
//! and stays where the damage says it does.

use alloc::format;
use alloc::vec::Vec;

use crate::asset::{AnimTable, ImageTable};
use crate::font::default_font;
use crate::render::{Damage, Resources, compose, compose_all};
use crate::widget::Tree;
use crate::widget::shadow::Depth;
use crate::{Color, MemorySurface, PixelFormat, Rect, Size, Surface};

const SIDE: u32 = 240;

/// The spreads tried: one drawn a cell to the pixel, and three stretched.
const SPREADS: [u32; 4] = [4, 12, 30, 60];

/// A screen of `back` holding `widgets`.
fn scene(back: &str, widgets: &str) -> Tree {
    let src = format!(
        r##"{{"width":{SIDE},"height":{SIDE},"antialias":true,"light_from":0,"root":
        {{"type":"panel","rect":[0,0,{SIDE},{SIDE}],"background":"{back}","children":[
        {widgets}]}}}}"##
    );
    crate::scene::build(&crate::scene::parse(&src).expect("parses")).expect("builds")
}

/// A black screen holding `widget`, named `w`, which is given a haze of
/// `spread` at full strength and nothing else of itself.
fn lit(widget: &str, spread: u32) -> Tree {
    let only = r##""haze_strength":1.0,"haze_only":true,"name":"w""##;
    scene(
        "#000000",
        &format!(r##"{{{widget},"haze":{spread},{only}}}"##),
    )
}

fn with<R>(f: impl FnOnce(Resources<'_>) -> R) -> R {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    f(Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    })
}

fn shot(tree: &Tree) -> MemorySurface {
    let mut s = MemorySurface::new(Size { w: SIDE, h: SIDE }, PixelFormat::Bgrx8888);
    with(|res| compose_all(&mut s, tree, res));
    s
}

/// The green at a pixel, which on black is how much haze lies there.
fn at(s: &MemorySurface, x: i32, y: i32) -> i32 {
    i32::from(s.pixels()[y as usize * s.stride() + x as usize * 4 + 1])
}

/// How many pixels are at least `level` green.
fn count(s: &MemorySurface, level: i32) -> usize {
    let all = (0..SIDE as i32).flat_map(|y| (0..SIDE as i32).map(move |x| (x, y)));
    all.filter(|(x, y)| at(s, *x, *y) >= level).count()
}

/// A stroke two pixels thick across the middle of the screen.
const STROKE: &str = r##""type":"line","rect":[60,119,120,2],"points":[[0,0.5],[1,0.5]],
    "width":2,"color":"#ffffff""##;

/// A square whose side every spread's cells divide, so it sits evenly in
/// its picture.
const BLOCK: &str =
    r##""type":"roundrect","rect":[68,68,105,105],"background":"#ffffff","radius":0"##;

fn label(text: &str, rect: &str) -> alloc::string::String {
    format!(r##""type":"label","rect":{rect},"text":"{text}","scale":3,"color":"#ffffff""##)
}

#[test]
fn the_haze_of_a_thin_stroke_falls_away_with_no_second_peak() {
    for spread in SPREADS {
        let s = shot(&lit(STROKE, spread));
        let column: Vec<i32> = (0..SIDE as i32).map(|y| at(&s, 120, y)).collect();
        let peak = column.iter().copied().max().unwrap_or(0);
        assert!(peak > 20, "spread {spread}: no haze to speak of, {peak}");
        let top = column.iter().position(|v| *v == peak).expect("a peak");
        let rising = column[..=top].windows(2).all(|w| w[0] <= w[1]);
        let falling = column[top..].windows(2).all(|w| w[0] >= w[1]);
        assert!(rising && falling, "spread {spread}: {column:?}");
        // Nor a step such as the edge of a copy makes.
        let steepest = column.windows(2).map(|w| (w[0] - w[1]).abs()).max();
        assert!(
            spread < 8 || steepest.unwrap_or(0) * 6 <= peak,
            "spread {spread}: a step of {steepest:?} under a peak of {peak}"
        );
    }
}

#[test]
fn the_haze_along_a_slanting_stroke_has_no_lumps() {
    let slant = r##""type":"line","rect":[40,90,160,60],"points":[[0,0],[1,1]],
        "width":2,"color":"#ffffff""##;
    for spread in SPREADS {
        let s = shot(&lit(slant, spread));
        // The brightest haze in each column, well clear of the ends.
        let crest = |x: i32| (0..SIDE as i32).map(|y| at(&s, x, y)).max().unwrap_or(0);
        let crests: Vec<i32> = (110..=130).map(crest).collect();
        let low = crests.iter().copied().min().unwrap_or(0);
        let high = crests.iter().copied().max().unwrap_or(0);
        assert!(low > 10, "spread {spread}: {crests:?}");
        assert!((high - low) * 8 <= high, "spread {spread}: {crests:?}");
    }
}

#[test]
fn the_haze_is_alike_on_every_side() {
    for spread in SPREADS {
        let s = shot(&lit(BLOCK, spread));
        // A stretched picture rounds a pixel's place between two cells, so
        // mirrored pixels may differ by the last bit.
        let slack = i32::from(spread >= 8);
        for d in 0..=spread as i32 + 2 {
            let sides = [
                at(&s, 68 - d, 120),
                at(&s, 172 + d, 120),
                at(&s, 120, 68 - d),
                at(&s, 120, 172 + d),
            ];
            let low = sides.iter().copied().min().unwrap_or(0);
            let high = sides.iter().copied().max().unwrap_or(0);
            assert!(high - low <= slack, "spread {spread}, {d} out: {sides:?}");
        }
        assert!(at(&s, 67, 120) > 150, "spread {spread}: weak at the edge");
        assert!(at(&s, 120, 120) > 250, "spread {spread}: not full inside");
    }
}

#[test]
fn nothing_is_painted_past_the_spread_or_outside_the_damage() {
    let inside =
        |x: i32, y: i32, r: Rect| x >= r.left() && x < r.right() && y >= r.top() && y < r.bottom();
    for spread in SPREADS {
        let tree = lit(BLOCK, spread);
        let whole = shot(&tree);
        let reach = Rect::new(68, 68, 105, 105).inset(-(spread as i32));
        for y in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                assert!(
                    inside(x, y, reach) || at(&whole, x, y) == 0,
                    "spread {spread}: haze at {x},{y}"
                );
            }
        }
        assert!(at(&whole, reach.left() + spread as i32 / 2, 120) > 0);

        let clip = Rect::new(40, 100, 50, 30);
        let mut damage = Damage::new();
        damage.add(clip);
        let mut part = MemorySurface::new(Size { w: SIDE, h: SIDE }, PixelFormat::Bgrx8888);
        with(|res| compose(&mut part, &tree, &damage, res));
        for y in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                let kept = inside(x, y, clip);
                let want = if kept { at(&whole, x, y) } else { 0 };
                assert_eq!(at(&part, x, y), want, "spread {spread} at {x},{y}");
            }
        }
    }
}

#[test]
fn a_widget_that_is_only_its_haze_is_not_drawn_itself() {
    let text = label("8888", "[60,100,120,40]");
    let hazed = format!(r##"{{{text},"haze":6,"haze_strength":0.3,"name":"w"}}"##);
    let mut tree = scene("#000000", &hazed);
    let drawn = shot(&tree);
    assert!(count(&drawn, 255) > 100, "the label itself is missing");

    let id = tree.find("w").expect("the label");
    let only = Depth {
        glow_only: true,
        ..tree.depth(id)
    };
    tree.set_depth(id, only).expect("depth");
    let faint = shot(&tree);
    assert_eq!(count(&faint, 100), 0, "the label was drawn with its haze");
    assert!(count(&faint, 1) > 500, "no haze was drawn");
}

#[test]
fn a_change_to_the_widget_changes_its_haze() {
    for spread in [5, 14] {
        let mut tree = lit(&label("12", "[60,100,120,40]"), spread);
        let id = tree.find("w").expect("the label");
        let before = shot(&tree);
        tree.set_text(id, "777").expect("text");
        let after = shot(&tree);
        assert!(before.pixels() != after.pixels(), "the old haze was kept");
        let fresh = shot(&lit(&label("777", "[60,100,120,40]"), spread));
        assert!(after.pixels() == fresh.pixels(), "spread {spread}");

        // A new size is a new picture, sized as the widget was marked.
        tree.set_rect(id, Rect::new(20, 60, 200, 90)).expect("rect");
        let fresh = shot(&lit(&label("777", "[20,60,200,90]"), spread));
        assert!(shot(&tree).pixels() == fresh.pixels(), "spread {spread}");
        assert!(tree.glow_memory() > 0);
    }
}

/// A surface with the required methods and nothing else: it cannot be read
/// back, so it cannot blend.
struct Bare {
    spans: u32,
}

impl Surface for Bare {
    fn size(&self) -> Size {
        Size { w: SIDE, h: SIDE }
    }
    fn format(&self) -> PixelFormat {
        PixelFormat::Rgb565
    }
    fn fill_span(&mut self, _x: i32, _y: i32, _count: u32, _color: Color) {
        self.spans += 1;
    }
    fn blit_span(&mut self, _x: i32, _y: i32, _src: &[Color]) {
        self.spans += 1;
    }
    fn present(&mut self, _damage: Option<Rect>) {}
}

#[test]
fn a_surface_that_cannot_blend_gets_a_frame_all_the_same() {
    for spread in SPREADS {
        let widgets = format!(
            r##"{{"type":"sevenseg","rect":[40,40,160,80],"text":"88","color":"#ffffff",
              "haze":{spread},"haze_strength":1.0,"lean":10}},
            {{"type":"label","rect":[40,150,160,40],"text":"SOFT","color":"#ffffff",
              "shadow":5,"shadow_blur":{spread}}}"##
        );
        let tree = scene("#202020", &widgets);
        let mut bare = Bare { spans: 0 };
        with(|res| compose_all(&mut bare, &tree, res));
        assert!(bare.spans > SIDE, "spread {spread}: nothing was drawn");
    }
}

#[test]
fn a_soft_shadow_fades_out_from_the_shadow_it_softens() {
    let boxed = r##"{"type":"roundrect","rect":[80,60,80,40],"background":"#ffffff","radius":0,
        "shadow":40,"shadow_blur":12,"shadow_color":"#000000"}"##;
    let s = shot(&scene("#c8c8c8", boxed));
    // Lit from twelve o'clock, the shadow lies forty pixels below the box.
    let row: Vec<i32> = (60..=84).map(|x| at(&s, x, 120)).collect();
    assert!(row.windows(2).all(|w| w[0] >= w[1]), "{row:?}");
    assert_eq!(row[0], 200, "shadow past its soft edge: {row:?}");
    assert!(row[24] < 40, "no shadow inside its edge: {row:?}");
    assert!(row.windows(2).all(|w| w[0] - w[1] < 40), "{row:?}");
}
