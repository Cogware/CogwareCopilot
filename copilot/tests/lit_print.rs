// SPDX-License-Identifier: GPL-3.0-only
//! Print that lights: a label, a line, a polygon and a panel with an unlit
//! colour, switched by the scene or by a binding.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose, compose_all};
use copilot::scene::{BuildError, build_scene, parse};
use copilot::widget::BindTarget;
use copilot::{Color, MemorySurface, PixelFormat, Size};

const LIT: [u8; 3] = [255, 200, 0];
const OUT: [u8; 3] = [50, 40, 0];

fn source(widget: &str) -> String {
    format!(
        r##"{{"width":80,"height":60,"root":{{"type":"panel","rect":[0,0,80,60],
            "background":"#000000ff","children":[{{"name":"p","rect":[10,10,60,40],{widget}}}]}}}}"##
    )
}

fn surface() -> MemorySurface {
    MemorySurface::new(Size { w: 80, h: 60 }, PixelFormat::Bgrx8888)
}

fn px(s: &MemorySurface, x: usize, y: usize) -> [u8; 3] {
    let o = y * s.stride() + x * 4;
    [s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o]]
}

fn count(s: &MemorySurface, colour: [u8; 3]) -> usize {
    (0..60)
        .flat_map(|y| (0..80).map(move |x| (x, y)))
        .filter(|&(x, y)| px(s, x, y) == colour)
        .count()
}

/// The four kinds of print, each lit in [`LIT`] with [`OUT`] to go to.
const PRINT: [(&str, &str); 5] = [
    (
        "a label",
        r##""type":"label","text":"OIL","scale":2,"color":"#ffc800ff","off":"#322800ff""##,
    ),
    (
        "a line",
        r##""type":"line","width":4,"points":[[0,0.5],[1,0.5]],"color":"#ffc800ff","off":"#322800ff""##,
    ),
    (
        "a polygon",
        r##""type":"polygon","points":[[0,0],[1,0],[0.5,1]],"color":"#ffc800ff","off":"#322800ff""##,
    ),
    (
        "a panel",
        r##""type":"panel","background":"#ffc800ff","off":"#322800ff""##,
    ),
    (
        "a rounded panel",
        r##""type":"roundrect","radius":6,"background":"#ffc800ff","off":"#322800ff""##,
    ),
];

#[test]
fn print_with_an_unlit_colour_shows_it_when_the_scene_says_it_is_not_lit() {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    for (what, widget) in PRINT {
        let shot = |extra: &str| {
            let text = source(&format!("{widget}{extra}"));
            let scene = build_scene(&parse(&text).expect("parses")).expect("builds");
            let mut s = surface();
            compose_all(&mut s, &scene.tree, res);
            s
        };
        let (lit, out) = (shot(""), shot(r#","lit":false"#));
        assert!(count(&lit, LIT) > 20 && count(&lit, OUT) == 0, "{what}");
        assert_eq!(count(&out, LIT), 0, "{what}");
        assert_eq!(count(&out, OUT), count(&lit, LIT), "{what}: the same shape");
    }
}

#[test]
fn a_binding_lights_print_and_puts_it_out_and_repaints_no_more_than_that() {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    for (what, widget) in PRINT {
        let bound = format!(r#"{widget},"bind":{{"indicator":"TURN_LEFT","property":"lit"}}"#);
        let mut scene = build_scene(&parse(&source(&bound)).expect("parses")).expect("builds");
        let binding = scene.bindings[0].clone();
        assert_eq!(binding.target, BindTarget::Lit, "{what}");
        let tree = &mut scene.tree;
        let id = tree.find("p").expect("the print");
        let mut incremental = surface();
        compose_all(&mut incremental, tree, res);
        tree.clear_damage();
        for (step, on) in [false, false, true, true, false, true]
            .into_iter()
            .enumerate()
        {
            let was = tree.lit(id).expect("two colours").on;
            binding
                .apply_value(tree, f32::from(u8::from(on)))
                .expect("print takes a lit binding");
            assert_eq!(
                tree.damage().rects().is_empty(),
                was == on,
                "{what}, step {step}: damage only when it changes"
            );
            compose(&mut incremental, tree, tree.damage(), res);
            tree.clear_damage();
            let mut whole = surface();
            compose_all(&mut whole, tree, res);
            assert!(
                incremental.pixels() == whole.pixels(),
                "{what}, step {step}"
            );
            let (want, other) = if on { (LIT, OUT) } else { (OUT, LIT) };
            assert!(
                count(&whole, want) > 20 && count(&whole, other) == 0,
                "{what}"
            );
        }
    }
}

#[test]
fn print_bound_to_light_with_no_unlit_colour_goes_to_a_dimmed_one() {
    let bound = r##""type":"label","text":"OIL","color":"#ffc800ff",
        "bind":{"indicator":"TURN_LEFT","property":"lit"}"##;
    let scene = build_scene(&parse(&source(bound)).expect("parses")).expect("builds");
    let lit = scene
        .tree
        .lit(scene.tree.find("p").unwrap())
        .expect("two colours");
    assert_eq!(lit.color, Color::rgb(255, 200, 0));
    assert_eq!(lit.off, Color::rgb(63, 50, 0));
    assert!(lit.on);

    // Print with one colour and nothing to switch it keeps no second one.
    let plain = r##""type":"label","text":"OIL","color":"#ffc800ff""##;
    let scene = build_scene(&parse(&source(plain)).expect("parses")).expect("builds");
    assert_eq!(scene.tree.lit(scene.tree.find("p").unwrap()), None);
}

#[test]
fn an_unlit_line_is_one_colour_and_a_lit_one_keeps_its_ramp() {
    let line = r##""type":"line","width":4,"points":[[0,0.5],[1,0.5]],"color":"#ff0000ff",
        "color_to":"#0000ffff","off":"#322800ff""##;
    let mut scene = build_scene(&parse(&source(line)).expect("parses")).expect("builds");
    let id = scene.tree.find("p").unwrap();
    let ink = |tree: &copilot::widget::Tree| tree.get(id).unwrap().kind.ink().unwrap();
    assert_eq!(
        ink(&scene.tree),
        (Color::rgb(255, 0, 0), Color::rgb(0, 0, 255))
    );
    scene.tree.set_lit(id, false).expect("it has two colours");
    assert_eq!(
        ink(&scene.tree),
        (Color::rgb(50, 40, 0), Color::rgb(50, 40, 0))
    );
    scene.tree.set_lit(id, true).expect("it has two colours");
    assert_eq!(
        ink(&scene.tree),
        (Color::rgb(255, 0, 0), Color::rgb(0, 0, 255))
    );
}

#[test]
fn only_print_takes_a_lit_binding() {
    for widget in [
        r#""type":"bar""#,
        r#""type":"led""#,
        r#""type":"sevenseg","text":"8""#,
    ] {
        let bound = format!(r#"{widget},"bind":{{"indicator":"TURN_LEFT","property":"lit"}}"#);
        assert_eq!(
            build_scene(&parse(&source(&bound)).expect("parses")).unwrap_err(),
            BuildError::BadField { field: "property" },
            "{widget}"
        );
    }
    // And lighting something that has no second colour is refused, not
    // quietly ignored.
    let plain = r##""type":"label","text":"OIL""##;
    let mut scene = build_scene(&parse(&source(plain)).expect("parses")).expect("builds");
    let id = scene.tree.find("p").unwrap();
    assert_eq!(scene.tree.set_lit(id, false), None);
}
