// SPDX-License-Identifier: GPL-3.0-only
//! Widgets with a haze, changed a little at a time and repainted only where
//! the tree says, must look the same as ones repainted whole.
//!
//! A haze is blended from a picture kept between frames, so this is also
//! the check that the picture follows the widget.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose, compose_all};
use copilot::widget::{Kind, Tree};
use copilot::{Color, MemorySurface, PixelFormat, Rect, Size};

const W: u32 = 200;
const H: u32 = 160;

/// A label and a stroke whose hazes overlap, a leaning readout under both,
/// and a label with a soft shadow.
const SCENE: &str = r##"{"width":200,"height":160,"antialias":true,"root":
    {"type":"panel","rect":[0,0,200,160],"background":"#05070a","children":[
    {"type":"sevenseg","rect":[20,70,120,60],"text":"88","color":"#d8ffe6","ghost":"#124a2c",
     "lean":12,"haze":30,"haze_strength":0.8,"name":"digits"},
    {"type":"label","rect":[30,20,120,24],"text":"TRIP","scale":2,"color":"#00ff66",
     "haze":6,"haze_strength":0.9,"name":"label"},
    {"type":"line","rect":[40,40,110,50],"points":[[0,0],[1,1]],"width":2,"color":"#ffaa00",
     "haze":14,"haze_strength":1.0,"name":"line"},
    {"type":"label","rect":[110,120,80,24],"text":"SOFT","scale":2,"color":"#c0c0c0",
     "shadow":4,"shadow_blur":9,"name":"soft"}]}}"##;

fn surface() -> MemorySurface {
    MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888)
}

#[test]
fn a_hazed_label_and_a_hazed_line_repaint_what_a_full_repaint_would() {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let doc = copilot::scene::parse(SCENE).expect("scene must parse");
    let mut tree: Tree = copilot::scene::build(&doc).expect("scene must build");
    let find = |tree: &Tree, name: &str| tree.find(name).expect("a named widget");
    let (label, line) = (find(&tree, "label"), find(&tree, "line"));
    let (digits, soft) = (find(&tree, "digits"), find(&tree, "soft"));

    let mut incremental = surface();
    compose_all(&mut incremental, &tree, res);
    tree.clear_damage();
    let mut check = |tree: &mut Tree, step: &str| {
        compose(&mut incremental, tree, tree.damage(), res);
        tree.clear_damage();
        let mut whole = surface();
        compose_all(&mut whole, tree, res);
        assert!(
            incremental.pixels() == whole.pixels(),
            "{step}: a partial repaint left something a full one would not"
        );
    };

    for (i, text) in ["TRIP", "TRIP A", "", "88:88", "T"].into_iter().enumerate() {
        tree.set_text(label, text).expect("a label takes text");
        check(&mut tree, &format!("label {text:?}"));

        // The stroke swings, moves and changes size under the label's haze.
        let i = i as i32;
        let stroke = Kind::Line {
            points: vec![(0.0, 0.2 * i as f32), (1.0, 1.0 - 0.2 * i as f32)],
            width: 2 + i as u32 % 2,
            color: Color::rgb(255, 170, 0),
            color_to: Color::rgb(255, 170, 0),
            closed: false,
            pen: Default::default(),
        };
        tree.set_kind(line, stroke).expect("a line");
        check(&mut tree, &format!("line swung, step {i}"));
        let moved = Rect::new(
            40 + 7 * i,
            40 - 3 * i,
            110 - 9 * i as u32,
            50 + 4 * i as u32,
        );
        tree.set_rect(line, moved).expect("a line moves");
        check(&mut tree, &format!("line moved, step {i}"));

        tree.set_text(digits, &format!("{}", 17 * i))
            .expect("a readout takes text");
        check(&mut tree, &format!("digits, step {i}"));
        tree.set_text(soft, &text[..text.len().min(4)])
            .expect("a label takes text");
        check(&mut tree, &format!("soft shadow, step {i}"));
    }
    tree.set_visible(label, false).expect("a label hides");
    check(&mut tree, "label hidden");
}
