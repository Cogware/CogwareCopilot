// SPDX-License-Identifier: GPL-3.0-only
//! Tests for building a ruler, a bank's edges and the tie between them,
//! and what a lamp prints.

use super::*;
use crate::widget::ruler::{Ruler, TextSide};

fn ruler_of(t: &Tree, name: &str) -> Ruler {
    match &t.get(t.find(name).expect("the ruler")).unwrap().kind {
        Kind::Ruler(ruler) => (**ruler).clone(),
        other => panic!("expected a ruler, got {other:?}"),
    }
}

fn pair(extra: &str, bar: &str) -> alloc::string::String {
    doc(&alloc::format!(
        r##"{{"type":"panel","rect":[0,0,100,50],"children":[
            {{"type":"ruler","name":"marks","rect":[5,5,90,10],"follows":"revs"{extra}}},
            {{"type":"panel","rect":[10,20,80,30],"children":[{bar}]}}]}}"##
    ))
}

const BAR: &str = r#"{"type":"segbar","name":"revs","rect":[2,3,70,20],
    "edge_far":[[0,0.5],[1,0]],
    "bind":{"gauge":"RPM","stops":[[0,0],[1000,0.25],[7000,1]]}}"#;

#[test]
fn a_plain_ruler_builds_as_it_always_has() {
    let t = go(&doc(r#"{"type":"ruler","name":"r","rect":[0,0,50,10]}"#)).unwrap();
    let r = ruler_of(&t, "r");
    assert!(r.is_plain());
    assert_eq!((r.ticks, r.length, r.width), (11, 8, 2));
}

#[test]
fn a_bank_reads_the_curves_of_its_two_sides() {
    let t = go(&doc(
        r#"{"type":"segbar","rect":[0,0,50,10],"edge_near":[[0,1],[1,0.5]],"edge_far":[[0,0.5],[1,0]]}"#,
    ))
    .unwrap();
    let Kind::SegBar { ref edges, .. } = top(&t).kind else {
        panic!("expected a bank");
    };
    assert_eq!(edges.near, [(0.0, 1.0), (1.0, 0.5)]);
    assert_eq!(edges.far.len(), 2);
    let bad = go(&doc(
        r#"{"type":"segbar","rect":[0,0,50,10],"edge_far":[[0,1,2]]}"#,
    ));
    assert_eq!(bad.unwrap_err(), BuildError::BadField { field: "edge_far" });
}

#[test]
fn a_ruler_takes_the_box_edges_and_scale_of_the_bar_it_follows() {
    let t = go(&pair("", BAR)).unwrap();
    let r = ruler_of(&t, "marks");
    let track = r.track.expect("the bar");
    // The bar is at 12,23 on the screen and the ruler at 5,5.
    assert_eq!(track.rect, Rect::new(7, 18, 70, 20));
    assert!(!track.vertical);
    assert_eq!(track.edges.far, [(0.0, 0.5), (1.0, 0.0)]);
    assert_eq!(r.stops, [(0.0, 0.0), (1000.0, 0.25), (7000.0, 1.0)]);
}

#[test]
fn a_ruler_with_a_scale_of_its_own_keeps_it() {
    let t = go(&pair(r#","label_from":0,"label_to":70"#, BAR)).unwrap();
    assert_eq!(ruler_of(&t, "marks").stops, [(0.0, 0.0), (70.0, 1.0)]);
}

#[test]
fn an_end_the_ruler_leaves_out_is_the_bars_or_else_one_past_the_other() {
    let first = |extra: &str| ruler_of(&go(&pair(extra, BAR)).unwrap(), "marks").stops;
    assert_eq!(first(r#","label_from":500"#), [(500.0, 0.0), (7000.0, 1.0)]);
    assert_eq!(first(r#","label_to":70"#), [(0.0, 0.0), (70.0, 1.0)]);
    let alone = |extra: &str| {
        let src = alloc::format!(r#"{{"type":"ruler","name":"r","rect":[0,0,50,10]{extra}}}"#);
        ruler_of(&go(&doc(&src)).unwrap(), "r").stops
    };
    assert_eq!(alone(r#","label_from":5"#), [(5.0, 0.0), (6.0, 1.0)]);
    assert_eq!(
        alone(r#","label_from":10,"label_to":10"#),
        [(10.0, 0.0), (11.0, 1.0)]
    );
    assert_eq!(
        alone(r#","label_from":8,"label_to":0"#),
        [(8.0, 0.0), (0.0, 1.0)]
    );
}

#[test]
fn a_straight_range_on_the_bar_becomes_the_rulers_two_ends() {
    let bar = r#"{"type":"bar","name":"revs","rect":[0,0,70,20],"vertical":true,
        "bind":{"gauge":"RPM","min":500,"max":8000}}"#;
    let r = ruler_of(&go(&pair("", bar)).unwrap(), "marks");
    assert_eq!(r.stops, [(500.0, 0.0), (8000.0, 1.0)]);
    assert!(r.track.unwrap().vertical);
}

#[test]
fn following_something_that_is_not_a_bar_or_is_not_there_stops_the_build() {
    let bad = BuildError::BadField { field: "follows" };
    let label = r#"{"type":"label","name":"revs","rect":[0,0,70,20],"text":"x"}"#;
    assert_eq!(go(&pair("", label)).unwrap_err(), bad);
    let other = r#"{"type":"segbar","name":"speed","rect":[0,0,70,20]}"#;
    assert_eq!(go(&pair("", other)).unwrap_err(), bad);
}

#[test]
fn marks_carry_their_value_text_colour_and_length() {
    let t = go(&doc(
        r##"{"type":"ruler","name":"r","rect":[0,0,50,10],"spine":true,"flip":true,"offset":3,
            "label_scale":2,"label_decimals":1,"font":"hack-16",
            "marks":[{"at":500,"text":"0.5"},{"at":6000,"color":"#ff0000ff","length":9}]}"##,
    ))
    .unwrap();
    let r = ruler_of(&t, "r");
    assert!(r.spine && r.flip && !r.is_plain());
    assert_eq!((r.offset, r.label_scale, r.label_decimals), (3, 2, 1));
    assert_ne!(r.font, 0, "a compiled-in face is found by name");
    assert_eq!(r.marks.len(), 2);
    assert_eq!((r.marks[0].value, r.marks[0].text.as_str()), (500.0, "0.5"));
    assert_eq!(r.marks[1].color, Some(Color::rgb(255, 0, 0)));
    assert_eq!(r.marks[1].length, Some(9));
}

#[test]
fn a_malformed_mark_or_scale_names_its_field() {
    let build = |extra: &str| {
        go(&doc(&alloc::format!(
            r##"{{"type":"ruler","rect":[0,0,50,10]{extra}}}"##
        )))
        .unwrap_err()
    };
    let marks = BuildError::BadField { field: "marks" };
    assert_eq!(build(r#","marks":[{"text":"no place"}]"#), marks);
    assert_eq!(build(r#","marks":[{"at":1,"length":-4}]"#), marks);
    assert_eq!(
        build(r#","marks":[{"at":1,"color":"red"}]"#),
        BuildError::BadColor { field: "marks" }
    );
    assert_eq!(
        build(r#","font":"no-such-face""#),
        BuildError::UnknownFont("no-such-face".into())
    );
}

#[test]
fn a_lamp_reads_its_legend_its_border_its_outline_style_and_its_shape() {
    let t = go(&doc(
        r##"{"type":"led","rect":[0,0,50,20],"legend":"SENSOR","font":"hack-16","scale":2,
            "symbol":"oil","symbol_style":"outline","stroke":4,"border":"#ff0000ff","radius":6,
            "border_gap":3}"##,
    ))
    .unwrap();
    let Kind::Led { ref print, .. } = top(&t).kind else {
        panic!("expected a lamp");
    };
    assert_eq!(
        (print.legend.as_str(), print.scale, print.stroke),
        ("SENSOR", 2, 4)
    );
    assert!(print.hollow && print.font != 0 && !print.is_plain());
    assert_eq!(print.border, Some(Color::rgb(255, 0, 0)));
    assert_eq!((print.shape.radius, print.gap), (6, 3));
}

#[test]
fn a_bare_lamp_prints_nothing_and_a_mistyped_one_names_its_field() {
    let t = go(&doc(r#"{"type":"led","rect":[0,0,50,20]}"#)).unwrap();
    let Kind::Led { ref print, .. } = top(&t).kind else {
        panic!("expected a lamp");
    };
    assert!(print.is_plain() && !print.hollow && print.gap == 0);
    let bad = |extra: &str| {
        go(&doc(&alloc::format!(
            r#"{{"type":"led","rect":[0,0,50,20]{extra}}}"#
        )))
        .unwrap_err()
    };
    assert_eq!(
        bad(r#","symbol_style":"dotted""#),
        BuildError::BadField {
            field: "symbol_style"
        }
    );
    assert_eq!(
        bad(r#","legend":7"#),
        BuildError::BadField { field: "legend" }
    );
    assert_eq!(
        bad(r#","points":[[0,0],[1,1]]"#),
        BuildError::BadField { field: "points" }
    );
    for points in [
        "[[[0,0],[1,0],[1,1]],[[0,0],[1,1]]]",
        "[[[0,0],[1,0],[1,1]],[[0,0],[1,0],[1]]]",
        "[[[0,0],[1,0],[1,1]],7]",
        r#"[[[0,0],[1,0],["a",1]]]"#,
    ] {
        assert_eq!(
            bad(&alloc::format!(r#","points":{points}"#)),
            BuildError::BadField { field: "points" },
            "{points}"
        );
    }
    assert_eq!(
        bad(r#","legend":"x","font":"nope""#),
        BuildError::UnknownFont("nope".into())
    );
}

#[test]
fn a_widget_reads_how_it_holds_its_children_and_how_far_it_may_lean() {
    let t = go(&doc(
        r#"{"type":"panel","rect":[0,0,50,20],"lean":60,"clip":true,"lean_contents":true}"#,
    ))
    .unwrap();
    let id = t.get(ROOT).unwrap().children[0];
    let hold = t.hold(id);
    assert!(hold.clip && hold.lean);
    assert_eq!(top(&t).lean, 60);
    let plain = go(&doc(r#"{"type":"panel","rect":[0,0,50,20]}"#)).unwrap();
    assert_eq!(plain.hold(id), Default::default());
    let bad = |extra: &str| {
        go(&doc(&alloc::format!(
            r#"{{"type":"panel","rect":[0,0,50,20],{extra}}}"#
        )))
        .unwrap_err()
    };
    assert_eq!(bad(r#""lean":61"#), BuildError::BadField { field: "lean" });
    assert_eq!(bad(r#""clip":1"#), BuildError::BadField { field: "clip" });
    assert_eq!(
        bad(r#""lean_contents":"yes""#),
        BuildError::BadField {
            field: "lean_contents"
        }
    );
}

#[test]
fn a_widget_reads_the_colour_and_core_of_its_haze_and_its_spill() {
    let t = go(&doc(
        r##"{"type":"led","rect":[0,0,50,20],"haze":8,"haze_color":"#00ff40ff","haze_core":1.0,
            "spill":90,"spill_strength":0.5,"spill_color":"#ff0000ff"}"##,
    ))
    .unwrap();
    let id = t.get(ROOT).unwrap().children[0];
    let d = t.depth(id);
    assert_eq!(d.glow_color, Some(Color::rgb(0, 255, 64)));
    assert_eq!((d.glow_core, d.spill, d.spill_strength), (255, 90, 127));
    assert_eq!(d.spill_color, Some(Color::rgb(255, 0, 0)));
    assert_eq!(d.reach(), 90);
    // A spill alone is light enough to keep, and one too wide is held in.
    let t = go(&doc(r#"{"type":"led","rect":[0,0,50,20],"spill":5000}"#)).unwrap();
    let d = t.depth(id);
    assert_eq!(
        (d.spill, d.glow_color),
        (crate::widget::shadow::MAX_SPREAD, None)
    );
    let bad = go(&doc(
        r#"{"type":"led","rect":[0,0,50,20],"haze_color":"green"}"#,
    ));
    assert_eq!(
        bad.unwrap_err(),
        BuildError::BadColor {
            field: "haze_color"
        }
    );
}

#[test]
fn a_ruler_follows_a_path_bar_and_takes_its_path_and_its_scale() {
    let sweep = r##"{"type":"sweep","name":"revs","rect":[2,3,70,20],"thickness":6,
        "points":[[0,1],[0.6,0],[1,0]],"upright":true,
        "zones":[{"at":0.8,"color":"#ff0000ff"}],"accent":"#00ff00ff",
        "bind":{"gauge":"RPM","max":8000}}"##;
    let t = go(&pair("", sweep)).unwrap();
    let r = ruler_of(&t, "marks");
    let track = r.track.as_ref().expect("the bar");
    assert_eq!(track.rect, Rect::new(7, 18, 70, 20));
    let path = track.path.as_ref().expect("the path");
    assert_eq!(path.points, [(0.0, 1.0), (0.6, 0.0), (1.0, 0.0)]);
    assert_eq!((path.thickness, path.upright), (6, true));
    // Only where the path runs: the bands and the accent stay the bar's.
    assert!(path.zones.is_empty() && path.accent.is_none());
    assert_eq!(r.fraction(4000.0), 0.5);
}

#[test]
fn a_marks_text_has_a_colour_a_side_and_a_shift_and_the_ruler_gives_the_defaults() {
    let t = go(&doc(
        r##"{"type":"ruler","name":"r","rect":[0,0,50,10],"text_side":"after","text_shift":[3,-2],
            "marks":[{"at":1},{"at":2,"text":"2","color":"#ff0000ff","text_color":"#00ff00ff",
                      "text_side":"before","text_shift":[-4,5]}]}"##,
    ))
    .unwrap();
    let r = ruler_of(&t, "r");
    assert_eq!((r.text_side, r.text_shift), (TextSide::After, (3, -2)));
    assert_eq!(
        (
            r.marks[0].text_color,
            r.marks[0].text_side,
            r.marks[0].text_shift
        ),
        (None, None, None)
    );
    let m = &r.marks[1];
    assert_eq!(m.color, Some(Color::rgb(255, 0, 0)));
    assert_eq!(m.text_color, Some(Color::rgb(0, 255, 0)));
    assert_eq!(
        (m.text_side, m.text_shift),
        (Some(TextSide::Before), Some((-4, 5)))
    );
}

#[test]
fn a_text_side_or_shift_that_makes_no_sense_stops_the_build() {
    for bad in [
        r#""text_side":"left""#,
        r#""text_shift":[1]"#,
        r#""text_shift":[1,2,3]"#,
        r#""text_shift":[1,"a"]"#,
        r#""text_shift":[1,99999999]"#,
        r#""text_shift":4"#,
        r#""marks":[{"at":1,"text_side":"up"}]"#,
        r#""marks":[{"at":1,"text_shift":[0.5,1]}]"#,
        r#""marks":[{"at":1,"text_color":"green"}]"#,
    ] {
        let source = alloc::format!(r#"{{"type":"ruler","name":"r","rect":[0,0,50,10],{bad}}}"#);
        assert!(go(&doc(&source)).is_err(), "{bad} built");
    }
}

#[test]
fn a_lamp_reads_several_outlines_and_joins_them_into_one_path() {
    let t = go(&doc(r#"{"type":"led","rect":[0,0,50,20],"radius":6,
            "points":[[[0,0],[0.4,0],[0.2,1]],[[0.5,0],[1,0],[1,1],[0.5,1]]]}"#))
    .unwrap();
    let Kind::Led { ref print, .. } = top(&t).kind else {
        panic!("expected a lamp");
    };
    assert_eq!(print.parts, [3, 4]);
    // Each outline and its first point again, and nothing rounded.
    assert_eq!(print.shape.points.len(), 3 + 1 + 4 + 1);
    assert!(!print.shape.is_cut() && !print.is_plain());
    let outlines: alloc::vec::Vec<&[(f32, f32)]> = print.outlines().collect();
    assert_eq!(outlines.len(), 2);
    assert_eq!(outlines[0], [(0.0, 0.0), (0.4, 0.0), (0.2, 1.0)]);
    assert_eq!(outlines[1][3], (0.5, 1.0));

    let one = go(&doc(
        r#"{"type":"led","rect":[0,0,50,20],"points":[[0,0],[1,0],[1,1]]}"#,
    ))
    .unwrap();
    let Kind::Led { ref print, .. } = top(&one).kind else {
        panic!("expected a lamp");
    };
    assert!(print.parts.is_empty());
    assert_eq!(print.outlines().count(), 1);
}
