// SPDX-License-Identifier: GPL-3.0-only
//! Damage is enough for a scene with reflections in it, and a reflection is
//! what it says it is.
//!
//! The same check as `damage_shaped`: change something, repaint only what
//! the tree marked, and compare every pixel with a full repaint of a scene
//! that never held a picture from before the change.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose, compose_all};
use copilot::scene::{BuildError, build_scene, parse};
use copilot::widget::Tree;
use copilot::{Color, MemorySurface, PixelFormat, Point, Rect, Size};

fn scene(children: &str, aa: bool) -> Tree {
    let source = format!(
        r##"{{"width":200,"height":180,"antialias":{aa},"root":{{"type":"panel","name":"all",
            "rect":[0,0,200,180],"background":"#000000ff","children":[{children}]}}}}"##
    );
    build_scene(&parse(&source).expect("parses"))
        .expect("builds")
        .tree
}

fn draw(tree: &Tree, surface: &mut MemorySurface, all: bool) {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    if all {
        compose_all(surface, tree, res);
    } else {
        compose(surface, tree, tree.damage(), res);
    }
}

fn blank() -> MemorySurface {
    MemorySurface::new(Size { w: 200, h: 180 }, PixelFormat::Bgrx8888)
}

fn drawn(children: &str) -> MemorySurface {
    let mut surface = blank();
    draw(&scene(children, false), &mut surface, true);
    surface
}

fn at(surface: &MemorySurface, x: usize, y: usize) -> Color {
    let i = (y * 200 + x) * 4;
    let px = &surface.pixels()[i..i + 4];
    Color::rgb(px[2], px[1], px[0])
}

/// Change a scene of `children` at each of `steps`, repainting one by its
/// damage alone and one whole.
fn walk(what: &str, children: &str, steps: u32, change: impl Fn(&mut Tree, u32)) {
    for aa in [true, false] {
        let mut tree = scene(children, aa);
        let mut incremental = blank();
        draw(&tree, &mut incremental, true);
        tree.clear_damage();
        for step in 0..steps {
            change(&mut tree, step);
            draw(&tree, &mut incremental, false);
            tree.clear_damage();
            let mut fresh = scene(children, aa);
            (0..=step).for_each(|s| change(&mut fresh, s));
            let mut whole = blank();
            draw(&fresh, &mut whole, true);
            assert!(
                incremental.pixels() == whole.pixels(),
                "{what}, aa {aa}, step {step}: a partial repaint left something a full one would not"
            );
        }
    }
}

const GAUGES: &str = r##"
    {"type":"segbar","name":"bar","rect":[20,20,120,40],"segments":12,"gap":2,"haze":4,"fill":"#e0ff20"},
    {"type":"label","name":"word","rect":[20,64,120,16],"text":"88","color":"#40ffc0","rotate":10},
    {"type":"panel","name":"group","rect":[150,20,40,60],"rotate":20,"rotate_contents":true,"children":[
      {"type":"led","name":"lamp","rect":[5,5,30,30],"color":"#ff4020"}]}"##;

fn of(tree: &Tree, name: &str) -> copilot::widget::NodeId {
    tree.find(name).unwrap_or_else(|| panic!("no {name}"))
}

#[test]
fn a_reflection_repaints_what_changed_in_what_it_reflects() {
    for look in [
        r#""rect":[10,85,180,70]"#,
        r#""rect":[10,85,180,70],"blur":3,"offset_x":7,"offset_y":4"#,
        r#""rect":[5,5,190,120],"style":"double","offset_x":-9,"offset_y":-14,"strength":0.5"#,
        r#""rect":[5,5,190,120],"style":"double","offset_x":5,"offset_y":30,"blur":2,"of":"bar""#,
        r#""rect":[5,5,60,120],"side":"right","blur":1"#,
        r#""rect":[80,5,60,120],"side":"left","fade":0.5"#,
        r#""rect":[5,0,190,19],"side":"below""#,
        r#""rect":[10,85,180,70],"of":"lamp","offset_y":-20"#,
    ] {
        let shine = format!(r##"{{"type":"reflection","name":"shine",{look}}}"##);
        for children in [
            format!("{GAUGES},{shine}"),
            // Under what it reflects, and inside a shape that leans and cuts.
            format!(
                r#"{{"type":"panel","name":"shelf","rect":[0,0,200,180],"clip":true,"lean":8,
                   "lean_contents":true,"radius":30,"children":[{shine}]}},{GAUGES}"#
            ),
        ] {
            walk(look, &children, 14, |tree, step| {
                let reading = (step * 7 % 20) as f32 / 19.0;
                let _ = match step % 7 {
                    0 | 4 => {
                        let id = of(tree, "bar");
                        tree.set_reading(id, reading)
                    }
                    1 => {
                        let id = of(tree, "word");
                        tree.set_text(id, if step > 7 { "1" } else { "123" })
                    }
                    2 => {
                        let id = of(tree, "lamp");
                        tree.set_reading(id, reading)
                    }
                    3 => {
                        let id = of(tree, "shine");
                        let now = tree.get(id).expect("shine").rect;
                        tree.set_rect(id, now.translate(3, 2))
                    }
                    5 => {
                        let id = of(tree, "bar");
                        tree.set_visible(id, step > 7)
                    }
                    _ => {
                        let id = of(tree, "shine");
                        tree.set_opacity(id, 90 + step as u8)
                    }
                };
            });
        }
    }
}

#[test]
fn a_mirror_turns_over_at_its_edge_and_a_double_image_does_not() {
    // Red over blue, ten rows of each, down to row 60.
    let source = r##"{"type":"panel","rect":[50,40,20,10],"background":"#ff0000"},
        {"type":"panel","rect":[50,50,20,10],"background":"#0000ff"}"##;
    let shelf = drawn(&format!(
        r#"{source},{{"type":"reflection","rect":[40,60,40,30],"strength":1,"fade":0}}"#
    ));
    assert_eq!(at(&shelf, 55, 60), Color::rgb(0, 0, 255));
    assert_eq!(at(&shelf, 55, 69), Color::rgb(0, 0, 255));
    assert_eq!(at(&shelf, 55, 70), Color::rgb(255, 0, 0));
    assert_eq!(at(&shelf, 55, 80), Color::BLACK);
    assert_eq!(at(&shelf, 49, 65), Color::BLACK);
    let glass = drawn(&format!(
        r#"{source},{{"type":"reflection","rect":[0,60,200,60],"style":"double","offset_x":5,"offset_y":30,"strength":1}}"#
    ));
    assert_eq!(at(&glass, 60, 70), Color::rgb(255, 0, 0));
    assert_eq!(at(&glass, 60, 80), Color::rgb(0, 0, 255));
    assert_eq!(at(&glass, 54, 80), Color::BLACK);
    let side = drawn(&format!(
        r#"{source},{{"type":"reflection","rect":[70,40,30,20],"side":"left","strength":1,"fade":0}}"#
    ));
    assert_eq!(at(&side, 89, 40), Color::rgb(255, 0, 0));
    assert_eq!(at(&side, 90, 40), Color::BLACK);
}

#[test]
fn black_throws_nothing_back_and_light_is_tinted_and_fades() {
    let lit = r##"{"type":"panel","rect":[0,0,200,60],"background":"#ffffff"},
        {"type":"panel","rect":[0,60,200,60],"background":"#102030"}"##;
    let shine = |extra: &str| {
        drawn(&format!(
            r#"{lit},{{"type":"reflection","rect":[0,60,200,50]{extra}}}"#
        ))
    };
    let fading = shine(r#","strength":0.8"#);
    let rows: Vec<u8> = (60..110).map(|y| at(&fading, 9, y).g).collect();
    assert!(rows.windows(2).all(|w| w[0] >= w[1]), "{rows:?}");
    assert!(rows[0] > 190 && rows[49] < 0x28, "{rows:?}");
    let green = at(
        &shine(r##","strength":1,"fade":0,"tint":"#00ff00""##),
        9,
        70,
    );
    assert_eq!((green.r, green.g, green.b), (0, 255, 0));
    // A dark thing beside it leaves the surface exactly as it was.
    let dark = drawn(
        r##"{"type":"panel","rect":[0,60,200,60],"background":"#102030"},
        {"type":"reflection","rect":[0,60,200,50],"strength":1}"##,
    );
    assert_eq!(at(&dark, 9, 60), Color::rgb(0x10, 0x20, 0x30));
}

#[test]
fn one_widget_is_reflected_alone_and_not_when_it_is_hidden() {
    let source = r##"{"type":"panel","name":"holder","rect":[40,30,120,30],"children":[
        {"type":"panel","name":"it","rect":[10,20,20,10],"background":"#ff0000"},
        {"type":"panel","rect":[60,20,20,10],"background":"#00ff00"}]},
        {"type":"reflection","rect":[0,60,200,40],"of":"it","strength":1,"fade":0}"##;
    let mut tree = scene(source, false);
    let mut surface = blank();
    draw(&tree, &mut surface, true);
    assert_eq!(at(&surface, 55, 62), Color::rgb(255, 0, 0));
    assert_eq!(at(&surface, 105, 62), Color::BLACK);
    let holder = tree.find("holder").expect("the holder");
    tree.clear_damage();
    tree.set_visible(holder, false);
    draw(&tree, &mut surface, false);
    assert_eq!(at(&surface, 55, 62), Color::BLACK);
}

#[test]
fn reflections_do_not_reflect_one_another_or_answer_a_finger() {
    let two = r##"{"type":"panel","name":"lit","rect":[0,0,200,40],"background":"#ffffff"},
        {"type":"reflection","name":"a","rect":[0,40,200,40],"strength":1,"fade":0},
        {"type":"reflection","name":"b","rect":[0,80,200,40],"strength":1,"fade":0}"##;
    let tree = scene(two, false);
    let mut surface = blank();
    draw(&tree, &mut surface, true);
    assert_eq!(at(&surface, 9, 60), Color::WHITE);
    assert_eq!(at(&surface, 9, 100), Color::BLACK);
    let finger = Point { x: 9, y: 60 };
    assert_eq!(copilot::widget::hit_test(&tree, finger), tree.find("all"));
    assert_eq!(
        copilot::widget::reflection_at(&tree, finger),
        tree.find("a")
    );
}

#[test]
fn a_name_that_is_not_there_is_refused_and_one_too_large_is_said_not_to_show() {
    let build = |extra: &str, w: u32| {
        let source = format!(
            r#"{{"width":2400,"height":900,"root":{{"type":"panel","rect":[0,0,2400,900],"children":[
               {{"type":"reflection","name":"it","rect":[0,0,{w},900]{extra}}}]}}}}"#
        );
        build_scene(&parse(&source).expect("parses")).map(|s| s.tree)
    };
    for bad in [r#","of":"nobody""#, r#","of":"it""#] {
        let said = build(bad, 9).expect_err("refused");
        assert_eq!(said, BuildError::BadField { field: "of" }, "{bad}");
    }
    assert!(build(r#","style":"glass""#, 9).is_err());
    let shows = |w: u32| {
        let tree = build("", w).expect("builds");
        tree.reflects(tree.find("it").expect("it"))
    };
    assert!(shows(1000) && !shows(2400));
}

#[test]
fn a_reflection_moved_by_what_holds_it_shows_what_is_beside_it_there() {
    let children = r##"{"type":"panel","rect":[20,40,30,10],"background":"#ff0000"},
        {"type":"panel","rect":[120,40,30,10],"background":"#00ff00"},
        {"type":"panel","name":"shelf","rect":[0,50,60,30],"children":[
          {"type":"reflection","rect":[0,0,60,30],"strength":1,"fade":0}]}"##;
    let mut tree = scene(children, false);
    let mut surface = blank();
    draw(&tree, &mut surface, true);
    assert_eq!(at(&surface, 30, 55), Color::rgb(255, 0, 0));
    tree.clear_damage();
    let shelf = tree.find("shelf").expect("the shelf");
    tree.set_rect(shelf, Rect::new(100, 50, 60, 30));
    draw(&tree, &mut surface, false);
    assert_eq!(at(&surface, 30, 55), Color::BLACK);
    assert_eq!(at(&surface, 130, 55), Color::rgb(0, 255, 0));
}
