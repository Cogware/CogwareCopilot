// SPDX-License-Identifier: GPL-3.0-only
//! Tests for labels, the plotted kinds and the dial kinds.

use super::*;

#[test]
fn a_label_takes_its_alignment() {
    for (word, want) in [
        ("left", Align::Left),
        ("center", Align::Center),
        ("right", Align::Right),
    ] {
        let src =
            alloc::format!(r#"{{"type":"label","rect":[0,0,50,20],"text":"x","align":"{word}"}}"#);
        let t = go(&doc(&src)).unwrap();
        let Kind::Label { align, .. } = &top(&t).kind else {
            panic!("expected a label");
        };
        assert_eq!(*align, want);
    }
}

#[test]
fn a_label_defaults_to_the_left() {
    let t = go(&doc(r#"{"type":"label","rect":[0,0,50,20],"text":"x"}"#)).unwrap();
    let Kind::Label { align, .. } = &top(&t).kind else {
        panic!("expected a label");
    };
    assert_eq!(*align, Align::Left);
}

#[test]
fn an_unknown_alignment_is_rejected() {
    // Not silently defaulted: "centre" is the spelling half the world
    // reaches for, and a label that quietly stayed left would be blamed
    // on the renderer.
    for bad in [r#""align":"centre""#, r#""align":"middle""#, r#""align":3"#] {
        let src = alloc::format!(r#"{{"type":"label","rect":[0,0,50,20],"text":"x",{bad}}}"#);
        assert!(
            matches!(go(&doc(&src)), Err(BuildError::BadField { field: "align" })),
            "{bad} should have been rejected"
        );
    }
}

#[test]
fn a_label_takes_its_vertical_alignment() {
    for (word, want) in [
        ("top", VAlign::Top),
        ("middle", VAlign::Middle),
        ("bottom", VAlign::Bottom),
    ] {
        let src =
            alloc::format!(r#"{{"type":"label","rect":[0,0,50,20],"text":"x","valign":"{word}"}}"#);
        let t = go(&doc(&src)).unwrap();
        let Kind::Label { valign, .. } = &top(&t).kind else {
            panic!("expected a label");
        };
        assert_eq!(*valign, want);
    }
}

#[test]
fn an_unknown_vertical_alignment_is_rejected() {
    // "centre" is rejected on the other axis for the same reason: a label
    // that quietly stayed put would be blamed on the renderer.
    for bad in [
        r#""valign":"center""#,
        r#""valign":"centre""#,
        r#""valign":2"#,
    ] {
        let src = alloc::format!(r#"{{"type":"label","rect":[0,0,50,20],"text":"x",{bad}}}"#);
        assert!(
            matches!(
                go(&doc(&src)),
                Err(BuildError::BadField { field: "valign" })
            ),
            "{bad} should have been rejected"
        );
    }
}

#[test]
fn a_line_takes_its_points_in_order() {
    let t = go(&doc(r#"{"type":"line","rect":[0,0,50,50],
                "points":[[0.0,1.0],[0.5,0.0],[1.0,1.0]],"width":3,"closed":true}"#))
    .unwrap();
    let Kind::Line {
        points,
        width,
        closed,
        ..
    } = &top(&t).kind
    else {
        panic!("expected a line");
    };
    assert_eq!(points.len(), 3);
    assert!((points[1].0 - 0.5).abs() < 1e-6 && points[1].1.abs() < 1e-6);
    assert_eq!(*width, 3);
    assert!(*closed);
}

#[test]
fn a_line_without_points_is_empty_rather_than_an_error() {
    // An author sketching a layout should get an empty node, not a
    // rejected file, until they fill the curve in.
    let t = go(&doc(r#"{"type":"line","rect":[0,0,50,50]}"#)).unwrap();
    let Kind::Line { points, closed, .. } = &top(&t).kind else {
        panic!("expected a line");
    };
    assert!(points.is_empty());
    assert!(!*closed);
}

#[test]
fn a_malformed_point_is_rejected() {
    for bad in [
        r#""points":[[0.0]]"#,
        r#""points":[[0.0,1.0,2.0]]"#,
        r#""points":[0.5]"#,
        r#""points":"nope""#,
    ] {
        let src = alloc::format!(r#"{{"type":"line","rect":[0,0,50,50],{bad}}}"#);
        assert!(
            matches!(
                go(&doc(&src)),
                Err(BuildError::BadField { field: "points" })
            ),
            "{bad} should have been rejected"
        );
    }
}

#[test]
fn a_chart_clamps_its_values() {
    let t = go(&doc(
        r#"{"type":"chart","rect":[0,0,50,50],"values":[-2.0,0.5,7.0]}"#,
    ))
    .unwrap();
    let Kind::Chart { values, .. } = &top(&t).kind else {
        panic!("expected a chart");
    };
    assert_eq!(values.len(), 3);
    assert!(values[0].abs() < 1e-6);
    assert!((values[1] - 0.5).abs() < 1e-6);
    assert!((values[2] - 1.0).abs() < 1e-6);
}

#[test]
fn a_chart_defaults_to_no_fill() {
    let t = go(&doc(
        r#"{"type":"chart","rect":[0,0,50,50],"values":[0.5]}"#,
    ))
    .unwrap();
    let Kind::Chart { fill, stroke, .. } = &top(&t).kind else {
        panic!("expected a chart");
    };
    assert!(fill.is_transparent(), "a bare trace unless asked otherwise");
    assert!(!stroke.is_transparent());
}

#[test]
fn a_needle_takes_its_fields() {
    let t = go(&doc(
        r##"{"type":"needle","rect":[0,0,50,50],"start":-30,"end":210,
                "value":0.75,"width":4,"color":"#ff0000ff","hub":9}"##,
    ))
    .unwrap();
    let Kind::Needle {
        start,
        end,
        value,
        width,
        color,
        hub,
        ..
    } = &top(&t).kind
    else {
        panic!("expected a needle");
    };
    assert_eq!((*start, *end), (-30, 210));
    assert!((*value - 0.75).abs() < 1e-6);
    assert_eq!((*width, *hub), (4, 9));
    assert_eq!(*color, Color::rgb(0xff, 0x00, 0x00));
}

#[test]
fn a_needle_defaults_to_a_seven_to_five_sweep() {
    let t = go(&doc(r#"{"type":"needle","rect":[0,0,50,50]}"#)).unwrap();
    let Kind::Needle { start, end, .. } = &top(&t).kind else {
        panic!("expected a needle");
    };
    assert_eq!((*start, *end), (225, 495));
}

#[test]
fn a_scale_takes_its_fields() {
    let t = go(&doc(
        r#"{"type":"scale","rect":[0,0,50,50],"ticks":21,"major_every":5,
                "length":10,"width":3}"#,
    ))
    .unwrap();
    let Kind::Scale {
        ticks,
        major_every,
        length,
        width,
        ..
    } = &top(&t).kind
    else {
        panic!("expected a scale");
    };
    assert_eq!((*ticks, *major_every, *length, *width), (21, 5, 10, 3));
}

#[test]
fn a_negative_tick_count_becomes_none() {
    // Clamped rather than rejected: it is a slip, and the rest of the
    // cluster is worth more than the missing scale.
    let t = go(&doc(r#"{"type":"scale","rect":[0,0,50,50],"ticks":-4}"#)).unwrap();
    let Kind::Scale { ticks, .. } = &top(&t).kind else {
        panic!("expected a scale");
    };
    assert_eq!(*ticks, 0);
}

#[test]
fn a_needle_value_out_of_range_is_clamped() {
    let t = go(&doc(r#"{"type":"needle","rect":[0,0,50,50],"value":4.0}"#)).unwrap();
    let Kind::Needle { value, .. } = &top(&t).kind else {
        panic!("expected a needle");
    };
    assert!((*value - 1.0).abs() < 1e-6);
}

#[test]
fn an_explicit_null_means_the_same_as_leaving_a_name_out() {
    // Every named option reads null as absent, so an editor that writes one
    // to clear a setting gets the default whichever field it was.
    let label = r#"{"type":"label","rect":[0,0,40,10],"text":"x","align":null,"valign":null}"#;
    let t = go(&doc(label)).unwrap();
    match &top(&t).kind {
        Kind::Label { align, valign, .. } => {
            assert_eq!((*align, *valign), (Align::Left, VAlign::Top));
        }
        other => panic!("not a label: {other:?}"),
    }
    let bar = r#"{"type":"bar","rect":[0,0,40,10],"name":"b","animate":
        {"property":"value","from":0,"to":1,"easing":null,"repeat":null}}"#;
    go(&doc(bar)).expect("null easing and repeat take their defaults");
    let bad = r#"{"type":"label","rect":[0,0,40,10],"text":"x","align":"centre"}"#;
    assert_eq!(
        go(&doc(bad)).unwrap_err(),
        BuildError::BadField { field: "align" }
    );
}

#[test]
fn a_needle_takes_its_shape_from_what_it_was_given() {
    let shape_of = |fields: &str| {
        let src = alloc::format!(r##"{{"type":"needle","rect":[0,0,50,50]{fields}}}"##);
        match &top(&go(&doc(&src)).unwrap()).kind {
            Kind::Needle { shape, .. } => *shape,
            other => panic!("not a needle: {other:?}"),
        }
    };
    assert_eq!(shape_of(""), NeedleShape::Bar);
    assert_eq!(shape_of(r#","shape":"taper","tip":2"#), NeedleShape::Taper);
    assert_eq!(
        shape_of(r#","points":[[1,0],[0,0.1],[0,-0.1]]"#),
        NeedleShape::Points
    );
    assert_eq!(shape_of(r#","image":0"#), NeedleShape::Image);
    // Said outright, it wins over what the other fields imply.
    assert_eq!(
        shape_of(r#","shape":"bar","points":[[1,0],[0,0.1],[0,-0.1]]"#),
        NeedleShape::Bar
    );
}

#[test]
fn a_needle_reads_every_part_of_its_look() {
    let t = go(&doc(
        r##"{"type":"needle","rect":[0,0,200,200],"shape":"taper","width":14,"tip":3,
            "tail":25,"length":80,"color":"#ff0000","hub":12,"hub_color":"#202020",
            "cap":4,"cap_color":"#c0c0c0"}"##,
    ))
    .unwrap();
    let Kind::Needle {
        width,
        tip,
        tail,
        inset,
        length,
        hub,
        hub_color,
        cap,
        cap_color,
        ..
    } = &top(&t).kind
    else {
        panic!("expected a needle");
    };
    assert_eq!((*width, *tip, *tail, *inset, *length), (14, 3, 25, 0, 80));
    assert_eq!((*hub, *cap), (12, 4));
    assert_eq!(*hub_color, Color::rgb(0x20, 0x20, 0x20));
    assert_eq!(*cap_color, Color::rgb(0xc0, 0xc0, 0xc0));
}

#[test]
fn a_hub_is_the_needle_s_colour_until_it_is_given_its_own() {
    let t = go(&doc(
        r##"{"type":"needle","rect":[0,0,50,50],"color":"#ff8800"}"##,
    ))
    .unwrap();
    let Kind::Needle { hub_color, .. } = &top(&t).kind else {
        panic!("expected a needle");
    };
    assert_eq!(*hub_color, Color::rgb(0xff, 0x88, 0x00));
}

#[test]
fn a_needle_that_names_a_shape_must_supply_it() {
    let bad = |fields: &str| {
        let src = alloc::format!(r##"{{"type":"needle","rect":[0,0,50,50],{fields}}}"##);
        go(&doc(&src)).unwrap_err()
    };
    assert_eq!(
        bad(r#""shape":"points""#),
        BuildError::BadField { field: "points" }
    );
    assert_eq!(
        bad(r#""shape":"points","points":[[0,0],[1,0]]"#),
        BuildError::BadField { field: "points" }
    );
    assert_eq!(
        bad(r#""shape":"image""#),
        BuildError::Missing { field: "image" }
    );
    assert_eq!(
        bad(r#""shape":"sword""#),
        BuildError::BadField { field: "shape" }
    );
}

#[test]
fn a_scale_prints_no_numbers_until_it_is_given_a_size_for_them() {
    let scale = |fields: &str| {
        let src = alloc::format!(r##"{{"type":"scale","rect":[0,0,50,50]{fields}}}"##);
        go(&doc(&src)).unwrap()
    };
    let plain = scale("");
    let Kind::Scale { label_scale, .. } = &top(&plain).kind else {
        panic!("expected a scale");
    };
    assert_eq!(*label_scale, 0);

    let numbered = scale(
        r##","label_scale":2,"label_from":0,"label_to":8,"label_decimals":1,
            "label_inset":6,"label_color":"#ffcc00""##,
    );
    let Kind::Scale {
        label_scale,
        label_from,
        label_to,
        label_inset,
        label_color,
        label_decimals,
        ..
    } = &top(&numbered).kind
    else {
        panic!("expected a scale");
    };
    assert_eq!((*label_scale, *label_inset, *label_decimals), (2, 6, 1));
    assert_eq!((*label_from, *label_to), (0.0, 8.0));
    assert_eq!(*label_color, Color::rgb(0xff, 0xcc, 0x00));
}

#[test]
fn a_needle_s_pivot_is_two_fractions_of_its_picture() {
    let pivot_of = |fields: &str| {
        let src = alloc::format!(r##"{{"type":"needle","rect":[0,0,50,50],"image":0{fields}}}"##);
        go(&doc(&src)).map(|t| match &top(&t).kind {
            Kind::Needle { pivot, .. } => *pivot,
            other => panic!("not a needle: {other:?}"),
        })
    };
    assert_eq!(pivot_of(""), Ok(None));
    assert_eq!(pivot_of(r#","pivot":null"#), Ok(None));
    assert_eq!(pivot_of(r#","pivot":[0.5,0.75]"#), Ok(Some((0.5, 0.75))));
    for bad in [
        r#","pivot":0.5"#,
        r#","pivot":[0.5]"#,
        r#","pivot":[0.5,1.5]"#,
        r#","pivot":[-0.1,0.5]"#,
        r#","pivot":["a","b"]"#,
    ] {
        assert_eq!(
            pivot_of(bad),
            Err(BuildError::BadField { field: "pivot" }),
            "{bad}"
        );
    }
}
