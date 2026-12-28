// SPDX-License-Identifier: GPL-3.0-only
//! Damage is enough for widgets that are turned.
//!
//! The same check as `damage_shaped`: change something, repaint only what
//! the tree marked, and compare every pixel with a full repaint of a scene
//! that never held a picture from before the change.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose, compose_all};
use copilot::scene::{build_scene, parse};
use copilot::widget::shadow::Shadow;
use copilot::widget::{ROOT, Tree};
use copilot::{Color, MemorySurface, PixelFormat, Rect};

const TURNS: [i32; 6] = [20, -33, 45, 90, 180, 271];

/// Build `children` twice, change both alike at each of `steps`, repaint the
/// first by its damage alone and the second whole.
fn walk(what: &str, children: &str, steps: u32, change: impl Fn(&mut Tree, u32)) {
    for aa in [true, false] {
        let source = format!(
            r##"{{"width":220,"height":200,"antialias":{aa},"root":{{"type":"panel",
                "rect":[0,0,220,200],"background":"#102030ff","children":[{children}]}}}}"##
        );
        let build = || build_scene(&parse(&source).expect("parses")).expect("builds");
        let bounds = build().tree.get(ROOT).expect("a root").rect;
        let surface = || MemorySurface::new(bounds.size, PixelFormat::Bgrx8888);
        let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
        let res = Resources {
            images: &images,
            anims: &anims,
            font: &font,
            menus: &[],
            fonts: &[],
        };
        let mut tree = build().tree;
        let mut incremental = surface();
        compose_all(&mut incremental, &tree, res);
        tree.clear_damage();
        for step in 0..steps {
            change(&mut tree, step);
            compose(&mut incremental, &tree, tree.damage(), res);
            tree.clear_damage();
            let mut fresh = build().tree;
            (0..=step).for_each(|s| change(&mut fresh, s));
            let mut whole = surface();
            compose_all(&mut whole, &fresh, res);
            assert!(
                incremental.pixels() == whole.pixels(),
                "{what}, aa {aa}, step {step}: a partial repaint left something a full one would not"
            );
        }
    }
}

/// A reading that wanders over the whole scale.
fn reading(step: u32) -> f32 {
    (step * 7 % 20) as f32 / 19.0
}

#[test]
fn a_turned_reading_repaints_what_changed() {
    for degrees in TURNS {
        for more in ["", r#","haze":4,"haze_strength":0.8"#, r#","lean":20"#] {
            let common = format!(r#""name":"it","rect":[50,70,120,50],"rotate":{degrees}{more}"#);
            for kind in [
                r##""type":"segbar","segments":12,"gap":2,"track":"#203040ff""##,
                r##""type":"sweep","points":[[0.1,0.9],[0.5,0.2],[0.9,0.6]],"track":"#203040ff","thickness":9"##,
                r##""type":"bar","track":"#203040ff""##,
            ] {
                let node = format!("{{{kind},{common}}}");
                walk(&node, &node, 12, |tree, step| {
                    let it = tree.find("it").expect("the widget");
                    tree.set_reading(it, reading(step));
                });
            }
        }
    }
}

#[test]
fn turned_text_repaints_what_changed() {
    for degrees in TURNS {
        for kind in [
            r##""type":"sevenseg","text":"88","digits":3,"ghost":"#203040ff","haze":3"##,
            r#""type":"label","text":"88","align":"center""#,
        ] {
            let node =
                format!(r#"{{{kind},"name":"it","rect":[50,70,120,50],"rotate":{degrees}}}"#);
            walk(&node, &node, 8, |tree, step| {
                let it = tree.find("it").expect("the widget");
                tree.set_text(
                    it,
                    ["8", "124", "125", "", "77", "777", "1", "88"][step as usize],
                );
            });
        }
    }
}

#[test]
fn a_turned_group_repaints_what_changed_inside_it_wherever_it_has_been_moved() {
    for degrees in TURNS {
        for group in [
            "",
            r#","lean":15,"lean_contents":true"#,
            r#","clip":true,"radius":12"#,
        ] {
            let node = format!(
                r##"{{"type":"panel","name":"around","rect":[10,10,190,170],"children":[
                {{"type":"panel","name":"group","rect":[30,40,130,80],"background":"#30405080",
                  "rotate":{degrees},"rotate_contents":true{group},"children":[
                  {{"type":"segbar","name":"bar","rect":[8,8,90,30],"segments":9,"gap":2,"haze":2}},
                  {{"type":"label","name":"word","rect":[8,46,90,16],"text":"FUEL","shadow":2}},
                  {{"type":"led","name":"lamp","rect":[96,56,20,20],"rotate":30,"haze":3}}
                ]}}]}}"##
            );
            walk(&node, &node, 14, |tree, step| {
                let of = |tree: &Tree, name| tree.find(name).expect("a widget");
                match step % 7 {
                    0 | 3 => tree.set_reading(of(tree, "bar"), reading(step)),
                    1 => tree.set_text(of(tree, "word"), if step > 7 { "FULL" } else { "E" }),
                    2 => tree.set_reading(of(tree, "lamp"), if step > 7 { 0.0 } else { 1.0 }),
                    // Its holder moves, which tells the group nothing.
                    4 => tree.set_rect(of(tree, "around"), Rect::new(14, 7, 190, 170)),
                    5 => {
                        tree.set_light(90 + step as i32);
                        Some(())
                    }
                    _ => tree.set_visible(of(tree, "word"), step > 7),
                };
            });
        }
    }
}

#[test]
fn turning_moving_and_sizing_a_widget_leaves_nothing_where_it_was() {
    let node = r##"{"type":"segbar","name":"it","rect":[50,70,120,40],"value":0.6,"segments":9}"##;
    walk(node, node, 12, |tree, step| {
        let it = tree.find("it").expect("the widget");
        let turn = |degrees| copilot::widget::turn::Turn {
            degrees,
            contents: false,
        };
        match step % 6 {
            0 => tree.set_turn(it, turn(25 + step as i16)),
            1 => tree.set_rect(it, Rect::new(40, 60 + step as i32, 120, 40)),
            2 => tree.set_rect(it, Rect::new(40, 60, 90, 50)),
            3 => tree.set_shadow(
                it,
                Some(Shadow {
                    distance: 6,
                    color: Color::BLACK,
                }),
            ),
            4 => tree.set_shadow(it, None),
            _ => tree.set_turn(it, turn(0)),
        };
    });
}
