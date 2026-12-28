// SPDX-License-Identifier: GPL-3.0-only
//! A haze kept between frames and redrawn only where its widget changed
//! must be the haze a widget never drawn before would be given.
//!
//! Repainting the same tree whole would blend from the same kept picture,
//! so every step here is compared with a tree built afresh and put in the
//! same state.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose, compose_all};
use copilot::widget::Tree;
use copilot::{MemorySurface, PixelFormat, Size};

const W: u32 = 400;
const H: u32 = 400;

/// Banks, a swept band, a dial, pointers, a bar and readouts, upright and
/// leaning, with a haze narrow enough to be kept a cell to the pixel and
/// ones wide enough to be kept smaller, and one soft shadow.
fn scene(antialias: bool) -> String {
    format!(
        r##"{{"width":400,"height":400,"antialias":{antialias},"root":
    {{"type":"panel","rect":[0,0,400,400],"background":"#05070a","children":[
    {{"type":"segbar","rect":[10,10,260,80],"segments":19,"gap":4,"divisions":10,"div_gap":1,
     "profile":[0.2,0.25,0.3,0.4,0.5,0.6,0.7,0.8,0.9,1.0,0.9,0.8],"value":0.0,"height":0.27,
     "lights":"all","fill":"#2bd39c","cursor":"#d6fff0","track":"#00000000",
     "track_shape":"envelope","haze":3,"haze_strength":0.25,"name":"tach"}},
    {{"type":"segbar","rect":[290,10,40,120],"vertical":true,"segments":12,"gap":5,"value":0.3,
     "fill":"#d6fff0","track":"#2bd39c","haze":3,"haze_strength":0.25,"name":"fuel"}},
    {{"type":"sweep","rect":[10,100,200,120],"points":[[0.0,1.0],[0.62,0.0],[1.0,0.0]],
     "segments":19,"gap":3,"thickness":24,"value":0.0,"upright":true,"fill":"#c5f014",
     "track":"#00000000","haze":9,"haze_strength":0.6,"name":"sweep"}},
    {{"type":"sevenseg","rect":[220,140,160,60],"text":"  0","digits":3,"thickness":8,
     "lean":17,"color":"#d6fff0","ghost":"#0a1610","haze":4,"haze_strength":0.35,
     "name":"speed"}},
    {{"type":"segbar","rect":[10,235,200,30],"segments":10,"gap":3,"value":0.5,"lean":12,
     "fill":"#ffa02e","track":"#2b1e0e","haze":5,"haze_strength":0.5,"name":"leaning"}},
    {{"type":"arc","rect":[340,20,50,50],"start":225,"end":495,"value":0.2,"thickness":6,
     "fill":"#00c839","track":"#003e0b","haze":12,"haze_strength":0.7,"name":"dial"}},
    {{"type":"sevenseg","rect":[230,225,150,50],"text":"0.0","digits":4,"thickness":5,
     "color":"#2bd39c","ghost":"#00000000","shadow":4,"shadow_blur":6,"name":"trip"}},
    {{"type":"needle","rect":[10,295,100,100],"start":225,"end":495,"value":0.4,
     "shape":"taper","width":6,"tip":2,"tail":12,"length":44,"color":"#f85149","hub":8,
     "hub_color":"#21262d","haze":5,"haze_strength":0.8,"name":"pointer"}},
    {{"type":"needle","rect":[130,295,100,100],"start":210,"end":510,"value":0.1,
     "width":3,"length":46,"color":"#ffd24a","haze":14,"haze_strength":0.9,"name":"hand"}},
    {{"type":"bar","rect":[250,320,140,24],"value":0.3,"fill":"#35a8ff","track":"#101c2a",
     "haze":6,"haze_strength":0.6,"name":"bar"}}]}}}}"##
    )
}

/// What every widget shows at one step.
#[derive(Clone, Copy)]
struct Shown {
    step: u32,
}

impl Shown {
    /// A reading that climbs and falls with a period of its own, so the
    /// widgets do not move together.
    fn wave(self, period: u32) -> f32 {
        let at = self.step % period;
        at.min(period - at) as f32 * 2.0 / period as f32
    }

    fn apply(self, tree: &mut Tree) {
        let find = |tree: &Tree, name: &str| tree.find(name).expect("a named widget");
        for (name, period) in [("tach", 46), ("fuel", 30), ("sweep", 38), ("leaning", 26)] {
            let id = find(tree, name);
            tree.set_reading(id, self.wave(period)).expect("a reading");
        }
        for (name, period) in [("dial", 34), ("pointer", 42), ("hand", 18), ("bar", 58)] {
            let id = find(tree, name);
            tree.set_reading(id, self.wave(period)).expect("a reading");
        }
        let tach = find(tree, "tach");
        tree.set_height(tach, self.wave(22)).expect("a height");
        let speed = format!("{:>3}", self.step * 7 % 1000);
        tree.set_text(find(tree, "speed"), &speed).expect("text");
        let trip = format!("{:.1}", f64::from(self.step) * 0.3);
        tree.set_text(find(tree, "trip"), &trip).expect("text");
    }
}

fn build(antialias: bool) -> Tree {
    let doc = copilot::scene::parse(&scene(antialias)).expect("scene must parse");
    copilot::scene::build(&doc).expect("scene must build")
}

fn surface() -> MemorySurface {
    MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888)
}

#[test]
fn a_haze_redrawn_in_part_is_the_haze_drawn_whole() {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    for antialias in [true, false] {
        let mut tree = build(antialias);
        assert!(tree.glow_memory() > 0, "the scene must keep pictures");
        let mut incremental = surface();
        compose_all(&mut incremental, &tree, res);
        tree.clear_damage();
        for step in 1..=70 {
            let shown = Shown { step };
            shown.apply(&mut tree);
            compose(&mut incremental, &tree, tree.damage(), res);
            tree.clear_damage();

            let mut afresh = build(antialias);
            shown.apply(&mut afresh);
            let mut whole = surface();
            compose_all(&mut whole, &afresh, res);
            let wrong = incremental
                .pixels()
                .chunks(4)
                .zip(whole.pixels().chunks(4))
                .position(|(a, b)| a != b);
            if let Some(at) = wrong {
                let (x, y) = (at as u32 % W, at as u32 / W);
                panic!(
                    "step {step}, antialias {antialias}: pixel {x},{y} is not what a tree built afresh draws"
                );
            }
        }
    }
}

#[test]
fn a_leaning_readout_marks_the_digits_that_changed_and_not_its_whole_box() {
    let mut tree = build(true);
    tree.clear_damage();
    let speed = tree.find("speed").expect("a named widget");
    let all = tree.absolute_rect(speed).expect("a place");
    tree.set_text(speed, "  1").expect("text");
    let marked: usize = tree.damage().rects().iter().map(|r| r.area()).sum();
    assert!(
        marked > 0 && marked < all.area() * 2 / 3,
        "one digit of three marked {marked} px of {}",
        all.area()
    );
    // The last digit is at the right of the box, slid as its rows are.
    let bounds = tree.damage().bounds().expect("something marked");
    assert!(
        bounds.left() > all.left() + all.size.w as i32 / 3,
        "{bounds:?}"
    );
}
