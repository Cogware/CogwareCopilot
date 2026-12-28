// SPDX-License-Identifier: GPL-3.0-only
//! Damage is enough for the widgets whose shape is not their box.
//!
//! The same check as `damage_is_enough`: change something, repaint only
//! what the tree marked, and compare every pixel with a full repaint.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose, compose_all};
use copilot::scene::{build_scene, parse};
use copilot::{MemorySurface, PixelFormat, Size};

/// Build `source`, then for each step of `steps` apply `change` and check a
/// repaint of the damage against a repaint of everything.
fn walk(what: &str, source: &str, steps: u32, change: impl Fn(&mut copilot::widget::Tree, u32)) {
    let doc = parse(source).expect("the scene parses");
    let mut scene = build_scene(&doc).expect("the scene builds");
    let bounds = scene.tree.get(copilot::widget::ROOT).expect("a root").rect;
    let surface = || MemorySurface::new(Size { ..bounds.size }, PixelFormat::Bgrx8888);
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let tree = &mut scene.tree;
    let mut incremental = surface();
    compose_all(&mut incremental, tree, res);
    tree.clear_damage();
    for step in 0..steps {
        change(tree, step);
        compose(&mut incremental, tree, tree.damage(), res);
        tree.clear_damage();
        let mut whole = surface();
        compose_all(&mut whole, tree, res);
        assert!(
            incremental.pixels() == whole.pixels(),
            "{what}, step {step}: a partial repaint left something a full one would not"
        );
    }
}

/// A wave from 0 to 1 and back with `period` steps a side.
fn triangle(i: u32, period: u32) -> f32 {
    let phase = i % (2 * period);
    let up = if phase <= period {
        phase
    } else {
        2 * period - phase
    };
    up as f32 / period as f32
}

#[test]
fn a_bank_cut_to_curves_repaints_what_its_reading_and_height_changed() {
    for vertical in [false, true] {
        for (divisions, aa) in [(0, false), (0, true), (6, true)] {
            for shape in ["lit", "envelope", "box"] {
                let source = format!(
                    r##"{{"width":120,"height":120,"antialias":{aa},"root":
                    {{"type":"panel","rect":[0,0,120,120],"background":"#05070aff","children":[
                    {{"type":"segbar","name":"bank","rect":[7,9,101,97],"segments":12,"gap":2,
                      "vertical":{vertical},"divisions":{divisions},"track_shape":"{shape}",
                      "cursor":"#cffb00ff","fill_to":"#c82800ff",
                      "edge_near":[[0,1],[0.4,0.8],[1,0.55]],
                      "edge_far":[[0,0.6],[0.5,0.1],[1,0.2]]}}]}}}}"##
                );
                let what = format!("vertical={vertical} divisions={divisions} aa={aa} {shape}");
                walk(&what, &source, 80, |tree, i| {
                    let id = tree.find("bank").expect("the bank");
                    if i % 2 == 0 {
                        tree.set_reading(id, triangle(i / 2, 37));
                    } else {
                        tree.set_height(id, triangle(i / 2, 23));
                    }
                });
            }
        }
    }
}

#[test]
fn a_lamp_with_print_on_it_repaints_all_that_its_level_changed() {
    let arrow = r#""points":[[0.5,0],[1,0.55],[0.72,0.55],[0.72,1],[0.28,1],[0.28,0.55],[0,0.55]]"#;
    for (what, fields) in [
        ("a legend", r#""legend":"BRAKE""#.to_string()),
        (
            "a masked legend",
            r##""legend":"OIL","mask":"#101010ff","radius":6"##.to_string(),
        ),
        (
            "an outline symbol",
            r#""symbol":"oil","symbol_style":"outline""#.to_string(),
        ),
        (
            "a bordered symbol",
            r##""symbol":"turn_left","border":"#c0c0c0ff""##.to_string(),
        ),
        ("a shape", format!(r##"{arrow},"border":"#c0c0c0ff""##)),
        (
            "a ring with a gap",
            r##""radius":14,"border":"#c0c0c0ff","stroke":2,"border_gap":3"##.to_string(),
        ),
        (
            "two outlines",
            r##""points":[[[0,0],[0.4,0],[0.2,0.9]],[[0.5,0.2],[1,0.2],[1,1],[0.5,1]]],
               "border":"#c0c0c0ff""##
                .to_string(),
        ),
        (
            "a hollow shape",
            format!(r#"{arrow},"symbol_style":"outline","stroke":5"#),
        ),
    ] {
        for haze in [0, 6] {
            let source = format!(
                r##"{{"width":120,"height":90,"antialias":true,"root":
                {{"type":"panel","rect":[0,0,120,90],"background":"#05070aff","children":[
                {{"type":"led","name":"lamp","rect":[20,15,80,60],"color":"#ffb000ff",
                  "off":"#33270cff","haze":{haze},{fields}}}]}}}}"##
            );
            walk(&format!("{what}, haze {haze}"), &source, 8, |tree, i| {
                let id = tree.find("lamp").expect("the lamp");
                tree.set_reading(id, triangle(i, 3));
            });
        }
    }
}

/// A bar, a readout and a hazed lamp inside `holder`, which is the opening
/// of a widget's scene text up to its children.
fn held_scene(holder: &str, aa: bool) -> String {
    format!(
        r##"{{"width":200,"height":140,"antialias":{aa},"root":
        {{"type":"panel","rect":[0,0,200,140],"background":"#05070aff","children":[
        {{"type":"led","name":"beside","rect":[2,40,26,30],"color":"#ff3020ff","haze":12}},
        {holder},"name":"holder","children":[
          {{"type":"segbar","name":"bar","rect":[8,8,40,104],"vertical":true,"segments":9,"gap":2,
            "cursor":"#ffffffff"}},
          {{"type":"sevenseg","name":"digits","rect":[56,10,70,40],"text":"12","digits":2}},
          {{"type":"led","name":"lamp","rect":[60,64,50,40],"symbol":"oil","color":"#ffb000ff","haze":7}}
        ]}}]}}}}"##
    )
}

fn stir(tree: &mut copilot::widget::Tree, i: u32) {
    let find = |tree: &copilot::widget::Tree, name: &str| tree.find(name).expect(name);
    match i % 4 {
        0 => tree.set_reading(find(tree, "bar"), triangle(i / 4, 11)),
        1 => tree.set_text(find(tree, "digits"), if i % 8 == 1 { "87" } else { "40" }),
        2 => tree.set_reading(find(tree, "lamp"), triangle(i / 4, 3)),
        // Its haze reaches into the holder, so damage arrives from outside.
        _ => tree.set_reading(find(tree, "beside"), triangle(i / 4, 2)),
    };
}

#[test]
fn widgets_cut_to_their_parents_outline_repaint_what_changed() {
    let shaped = r##"{"type":"polygon","rect":[30,10,150,120],"color":"#10202aff","radius":10,"clip":true,
        "points":[[0.2,0],[0.8,0],[1,0.4],[1,1],[0,1],[0,0.4]]"##;
    let round = r##"{"type":"roundrect","rect":[30,10,150,120],"background":"#10202aff","radius":40,"clip":true"##;
    let boxed = r##"{"type":"panel","rect":[30,10,60,60],"background":"#10202aff","clip":true"##;
    for (what, holder) in [
        ("an outline", shaped),
        ("a rounded box", round),
        ("a box", boxed),
    ] {
        for aa in [false, true] {
            walk(
                &format!("cut to {what}, aa={aa}"),
                &held_scene(holder, aa),
                48,
                stir,
            );
        }
    }
}

#[test]
fn a_group_leaning_as_one_repaints_what_changed_inside_it() {
    for lean in [14, -25, 52] {
        for (what, extra) in [
            ("leaning", ""),
            ("leaning and cut", r#","clip":true,"radius":20"#),
        ] {
            for aa in [false, true] {
                let holder = format!(
                    r##"{{"type":"roundrect","rect":[30,10,160,120],"background":"#10202aff","radius":0,
                        "lean":{lean},"lean_contents":true{extra}"##
                );
                let label = format!("{what} {lean}, aa={aa}");
                walk(&label, &held_scene(&holder, aa), 48, stir);
            }
        }
    }
}

#[test]
fn a_hazed_bank_and_ruler_in_a_leaning_group_repaint_what_changed() {
    for lean in [5, -17] {
        for aa in [false, true] {
            let source = format!(
                r##"{{"width":240,"height":120,"antialias":{aa},"root":
                {{"type":"panel","rect":[0,0,240,120],"background":"#00704aff","children":[
                {{"type":"panel","rect":[10,8,217,100],"lean":{lean},"lean_contents":true,"children":[
                  {{"type":"segbar","name":"bar","rect":[27,13,153,50],"segments":13,"gap":4,
                    "fill":"#a5fffaff","track":"#00704aff","haze":2,"haze_strength":0.3}},
                  {{"type":"ruler","name":"marks","rect":[36,67,158,6],"ticks":14,"length":6,"width":9,
                    "color":"#96fffaff","major_color":"#96fffaff","haze":3,"haze_strength":0.35}},
                  {{"type":"label","name":"word","rect":[30,80,90,16],"text":"FUEL","color":"#96fffaff",
                    "haze":3,"haze_strength":0.5}}
                ]}}]}}}}"##
            );
            walk(
                &format!("leaning {lean}, aa={aa}"),
                &source,
                40,
                |tree, i| {
                    if i % 3 == 2 {
                        let word = tree.find("word").expect("the label");
                        tree.set_text(word, if i % 2 == 0 { "FUEL" } else { "E 1/2 F" });
                    } else {
                        let bar = tree.find("bar").expect("the bank");
                        tree.set_reading(bar, triangle(i, 13));
                    }
                },
            );
        }
    }
}

#[test]
fn a_widget_leaning_past_forty_five_degrees_repaints_what_changed() {
    for (lean, aa) in [(60, true), (-58, false)] {
        let source = format!(
            r##"{{"width":200,"height":80,"antialias":{aa},"root":
            {{"type":"panel","rect":[0,0,200,80],"background":"#05070aff","children":[
            {{"type":"segbar","name":"bar","rect":[6,8,188,60],"lean":{lean},"segments":10,"gap":2}}]}}}}"##
        );
        walk(&format!("lean {lean}"), &source, 40, |tree, i| {
            tree.set_reading(tree.find("bar").expect("the bar"), triangle(i, 13));
        });
    }
}

#[test]
fn damage_in_the_corner_a_leaning_widget_slid_out_of_draws_nothing_there() {
    // The lamp's haze reaches the top-left corner of the bar's box, which
    // every row of the bar has slid away from.
    let source = r##"{"width":200,"height":120,"root":
        {"type":"panel","rect":[0,0,200,120],"background":"#05070aff","children":[
        {"type":"led","name":"lamp","rect":[4,10,20,20],"color":"#ff3020ff","haze":14},
        {"type":"segbar","rect":[30,10,160,100],"lean":40,"segments":6,"gap":2,"value":1.0}]}}"##;
    walk("a lamp beside a leaning bar", source, 6, |tree, i| {
        tree.set_reading(tree.find("lamp").expect("the lamp"), triangle(i, 2));
    });
}

#[test]
fn a_lamp_with_a_wash_repaints_as_far_as_the_wash_reaches() {
    for extra in [
        "",
        r##","haze":6,"haze_color":"#ff00ffff","haze_core":0.6"##,
    ] {
        let source = format!(
            r##"{{"width":200,"height":120,"root":
            {{"type":"panel","rect":[0,0,200,120],"background":"#101214ff","children":[
            {{"type":"led","name":"lamp","rect":[70,40,50,36],"symbol":"oil","color":"#35f08aff",
              "off":"#0b1f13ff","spill":55,"spill_strength":0.5{extra}}}]}}}}"##
        );
        walk("a lamp with a wash", &source, 8, |tree, i| {
            tree.set_reading(tree.find("lamp").expect("the lamp"), triangle(i, 3));
        });
    }
}

#[test]
fn a_readout_cut_its_own_way_repaints_the_digits_that_changed() {
    for (what, fields) in [
        (
            "blocks",
            r##""backing":"#062a14ff","backing_gap":3,"pad":4"##,
        ),
        ("a gap", r##""segment_gap":3"##),
        ("a slant", r##""slant":12"##),
        (
            "a slant the other way in blocks, no ghosts",
            r##""slant":-9,"ghosts":false,"backing":"#062a14ff","pad":2,"segment_gap":2"##,
        ),
        (
            "round blocks and a width",
            r##""slant":8,"backing":"#062a14ff","backing_radius":9,"backing_gap":4,"digit_width":16"##,
        ),
        (
            "a width with no blocks",
            r##""digit_width":14,"segment_gap":1"##,
        ),
        (
            "more than fits",
            r##""slant":30,"backing":"#062a14ff","backing_radius":40,"pad":25,"digit_width":90"##,
        ),
    ] {
        for aa in [false, true] {
            for digits in [0, 4] {
                let source = format!(
                    r##"{{"width":160,"height":80,"antialias":{aa},"root":
                    {{"type":"panel","rect":[0,0,160,80],"background":"#05070aff","children":[
                    {{"type":"sevenseg","name":"n","rect":[5,9,149,61],"text":"","thickness":4,
                      "digits":{digits},"color":"#00c839ff","ghost":"#00280bff",{fields}}}]}}}}"##
                );
                let shown = [
                    "0", "1", "9", "10", "11", "99", "100", "9.5", "9.6", "10.6", "106", "-12",
                    "12", "8888", "8889", "12345", "", "7",
                ];
                walk(
                    &format!("{what} aa={aa} digits={digits}"),
                    &source,
                    18,
                    |tree, i| {
                        let id = tree.find("n").expect("the readout");
                        tree.set_text(id, shown[i as usize]).expect("text");
                    },
                );
            }
        }
    }
}

#[test]
fn a_readout_too_small_for_its_bars_repaints_the_digits_that_changed() {
    for (rect, thickness) in [("[5,9,18,48]", 5), ("[5,9,40,12]", 6), ("[5,9,9,30]", 1)] {
        for aa in [false, true] {
            let source = format!(
                r##"{{"width":80,"height":80,"antialias":{aa},"root":
                {{"type":"panel","rect":[0,0,80,80],"background":"#05070aff","children":[
                {{"type":"sevenseg","name":"n","rect":{rect},"text":"","thickness":{thickness},
                  "slant":5,"backing":"#062a14ff","backing_gap":1}}]}}}}"##
            );
            let shown = ["E", "8", "", "1.", "42", "H", "7"];
            walk(&format!("{rect} aa={aa}"), &source, 7, |tree, i| {
                let id = tree.find("n").expect("the readout");
                tree.set_text(id, shown[i as usize]).expect("text");
            });
        }
    }
}

#[test]
fn a_bank_with_dashes_of_its_own_and_a_floor_repaints_what_changed() {
    let edges = r#","edge_near":[[0,1],[0.4,0.8],[1,0.55]],"edge_far":[[0,0.6],[0.5,0.1],[1,0.2]]"#;
    for vertical in [false, true] {
        for (aa, shape, cut) in [
            (false, "lit", ""),
            (true, "envelope", ""),
            (true, "box", edges),
            (false, "envelope", edges),
        ] {
            for extra in [
                r#""dashes":[[3,1,2,2],[1,1,4],[2,5,1,1,1]],"div_gap":2"#,
                r#""dashes":[4,1,3],"div_gap":1,"height_min":30"#,
                r#""divisions":7,"height_min":25"#,
                r#""height_min":40,"profile":[0.2,0.5,1,0.7]"#,
            ] {
                let source = format!(
                    r##"{{"width":120,"height":120,"antialias":{aa},"root":
                    {{"type":"panel","rect":[0,0,120,120],"background":"#05070aff","children":[
                    {{"type":"segbar","name":"bank","rect":[7,9,101,97],"segments":12,"gap":2,
                      "vertical":{vertical},"track_shape":"{shape}",{extra}{cut}}}]}}}}"##
                );
                let what = format!("vertical={vertical} aa={aa} {shape} {extra} {cut}");
                walk(&what, &source, 80, |tree, i| {
                    let id = tree.find("bank").expect("the bank");
                    if i % 2 == 0 {
                        tree.set_reading(id, triangle(i / 2, 37));
                    } else {
                        tree.set_height(id, triangle(i / 2, 23));
                    }
                });
            }
        }
    }
}

#[test]
fn banks_whose_bands_have_unlit_colours_repaint_the_cells_that_changed() {
    let zones = r##""zones":[{"at":0.5,"color":"#d29922ff","track":"#30240aff"},
        {"at":0.8,"color":"#f85149ff","track":"#3a0c0aff"}]"##;
    for (what, widget) in [
        ("a bank", r#""type":"segbar","segments":14,"gap":2"#),
        (
            "a dial",
            r#""type":"arc","start":225,"end":495,"thickness":12,"segments":14,"gap":2"#,
        ),
        (
            "a path bar",
            r#""type":"sweep","segments":14,"gap":2,"thickness":14,"points":[[0,1],[0.5,0],[1,0]]"#,
        ),
    ] {
        for aa in [false, true] {
            let source = format!(
                r##"{{"width":120,"height":120,"antialias":{aa},"root":
                {{"type":"panel","rect":[0,0,120,120],"background":"#05070aff","children":[
                {{{widget},"name":"bank","rect":[7,9,101,97],"track":"#101418ff",{zones}}}]}}}}"##
            );
            walk(&format!("{what} aa={aa}"), &source, 80, |tree, i| {
                let id = tree.find("bank").expect("the bank");
                tree.set_reading(id, triangle(i, 37));
            });
        }
    }
}

#[test]
fn a_line_that_comes_and_goes_repaints_the_part_of_it_past_its_box() {
    for aa in [false, true] {
        let source = format!(
            r##"{{"width":120,"height":120,"antialias":{aa},"root":
            {{"type":"panel","rect":[0,0,120,120],"background":"#05070aff","children":[
            {{"type":"line","name":"line","rect":[20,20,80,80],"width":9,"color":"#00c839ff",
              "points":[[0,0],[1,0.5],[0,1]]}}]}}}}"##
        );
        walk(&format!("aa={aa}"), &source, 4, |tree, i| {
            let id = tree.find("line").expect("the line");
            tree.set_visible(id, i % 2 == 1).expect("it is there");
        });
    }
}

#[test]
fn a_bank_in_groups_repaints_the_cells_that_changed() {
    let cut = r#","edge_far":[[0,0.7],[0.5,0.1],[1,0]]"#;
    for more in [
        "",
        r#","vertical":true"#,
        cut,
        r##","cursor":"#ff0000ff","divisions":6"##,
    ] {
        for aa in [false, true] {
            let source = format!(
                r##"{{"width":200,"height":120,"antialias":{aa},"root":
                {{"type":"panel","rect":[0,0,200,120],"background":"#05070aff","children":[
                {{"type":"segbar","name":"bar","rect":[7,9,181,100],"segments":17,"gap":2,
                  "group":5,"group_gap":11{more}}}]}}}}"##
            );
            walk(
                &format!("grouped{more}, aa={aa}"),
                &source,
                60,
                |tree, i| {
                    let bar = tree.find("bar").expect("the bank");
                    if i % 4 == 3 {
                        tree.set_height(bar, triangle(i, 11));
                    } else {
                        tree.set_reading(bar, triangle(i, 19));
                    }
                },
            );
        }
    }
}

#[test]
fn a_line_round_a_shape_and_a_dashed_line_repaint_where_they_were_and_are() {
    for aa in [false, true] {
        let source = format!(
            r##"{{"width":140,"height":120,"antialias":{aa},"root":
            {{"type":"panel","rect":[0,0,140,120],"background":"#05070aff","children":[
            {{"type":"polygon","name":"plate","rect":[30,30,50,50],"color":"#203040ff","smooth":true,
              "points":[[0,0],[1,0],[1,1],[0,1]],"stroke":"#ff8800ff","width":9}},
            {{"type":"line","name":"line","rect":[20,50,90,30],"width":8,"color":"#00c839ff",
              "smooth":true,"dash":9,"dash_gap":4,"points":[[0,0],[0.5,1],[1,0]]}},
            {{"type":"led","name":"lamp","rect":[60,60,50,50],"haze":3,"points":[
              [[0,0],[0.6,0],[0,0.6]],{{"line":[[0,1],[1,1],[1,0]],"width":7}}]}}]}}}}"##
        );
        walk(&format!("aa={aa}"), &source, 24, |tree, i| {
            let of = |tree: &copilot::widget::Tree, name| tree.find(name).expect("a widget");
            let step = i as i32;
            match i % 4 {
                0 => tree.set_visible(of(tree, "plate"), i % 8 == 4),
                1 => tree.set_rect(of(tree, "plate"), copilot::Rect::new(30 + step, 30, 50, 50)),
                2 => tree.set_rect(of(tree, "line"), copilot::Rect::new(20, 50 - step, 90, 30)),
                _ => tree.set_reading(of(tree, "lamp"), (i % 8) as f32 / 8.0),
            };
        });
    }
}
