// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the mechanical parts: bezel, dial, odometer and a needle's shadow.

use super::*;
use crate::widget::BindTarget;
use crate::widget::mech::{Bezel, Dial, Drum};

#[test]
fn a_bezel_and_a_dial_take_their_fields_and_their_defaults() {
    let t = go(&doc(
        r##"{"type":"bezel","rect":[0,0,90,90],"thickness":7,"light":"#ffffff","dark":"#101010"}"##,
    ))
    .unwrap();
    assert_eq!(
        top(&t).kind,
        Kind::Bezel(Bezel {
            thickness: 7,
            light: Color::WHITE,
            dark: Color::rgb(16, 16, 16),
            from: 315,
        })
    );

    let t = go(&doc(
        r##"{"type":"dial","rect":[0,0,90,90],"color":"#203040"}"##,
    ))
    .unwrap();
    let Kind::Dial(Dial {
        color,
        edge,
        recess,
        ..
    }) = top(&t).kind
    else {
        panic!("expected a dial");
    };
    assert_eq!(color, Color::rgb(0x20, 0x30, 0x40));
    assert_eq!(edge, color, "a face naming no edge is one colour across");
    assert_eq!(recess, 0);
}

#[test]
fn an_odometer_swaps_its_colours_after_the_point_unless_told() {
    let src = r##"{"type":"odometer","rect":[0,0,90,20],"digits":5,"decimals":1,
                   "color":"#ffffff","drum":"#000000"}"##;
    let t = go(&doc(src)).unwrap();
    let Kind::Odometer(Drum {
        ref text,
        digits,
        decimals,
        decimal_color,
        decimal_drum,
        scale,
        ..
    }) = top(&t).kind
    else {
        panic!("expected an odometer");
    };
    assert_eq!((text.as_str(), digits, decimals, scale), ("0", 5, 1, 0));
    assert_eq!((decimal_color, decimal_drum), (Color::BLACK, Color::WHITE));

    let src = r##"{"type":"odometer","rect":[0,0,90,20],"decimal_drum":"#ff0000"}"##;
    let Kind::Odometer(Drum { decimal_drum, .. }) = top(&go(&doc(src)).unwrap()).kind else {
        panic!("expected an odometer");
    };
    assert_eq!(decimal_drum, Color::rgb(255, 0, 0));
}

#[test]
fn an_odometer_takes_a_reading_as_text() {
    let kind = top(&go(&doc(r#"{"type":"odometer","rect":[0,0,90,20]}"#)).unwrap())
        .kind
        .clone();
    assert_eq!(kind.bind_target(), Some(BindTarget::Text));
    assert!(kind.accepts(BindTarget::Text) && !kind.accepts(BindTarget::Reading));
    assert_eq!(kind.with_text("123.4").unwrap().text(), Some("123.4"));
    let bound = r#"{"type":"odometer","rect":[0,0,90,20],
                    "bind":{"gauge":"ODOMETER","decimals":1}}"#;
    assert!(go(&doc(bound)).is_ok());
}

#[test]
fn an_odometer_with_no_wheels_or_too_many_is_refused() {
    for bad in [
        r#""digits":0"#,
        r#""digits":12,"decimals":5"#,
        r#""text":7"#,
        r#""scale":300"#,
    ] {
        let src = alloc::format!(r#"{{"type":"odometer","rect":[0,0,90,20],{bad}}}"#);
        assert!(go(&doc(&src)).is_err(), "{bad} was accepted");
    }
}

#[test]
fn any_widget_casts_a_shadow_once_it_is_given_a_distance() {
    use crate::widget::shadow::Shadow;
    let shadow_of = |extra: &str| {
        let src = alloc::format!(r#"{{"type":"label","rect":[0,0,50,50],"text":"x"{extra}}}"#);
        let t = go(&doc(&src)).unwrap();
        let id = crate::widget::NodeId(1);
        (t.shadow(id), t.shadow_offset(id))
    };
    assert_eq!(shadow_of(""), (None, None));
    assert_eq!(shadow_of(r##","shadow_color":"#000000""##).0, None);
    let half = Color::rgba(0, 0, 0, 0x80);
    assert_eq!(
        shadow_of(r#","shadow":10"#),
        (
            Some(Shadow {
                distance: 10,
                color: half
            }),
            Some((7, 7))
        )
    );
}

#[test]
fn the_scene_says_where_the_light_is_and_the_faces_and_shadows_follow() {
    let src = r#"{"width":100,"height":100,"light_from":90,"root":
        {"type":"panel","rect":[0,0,100,100],"children":[
          {"type":"bezel","rect":[0,0,90,90],"shadow":8},
          {"type":"dial","rect":[0,0,90,90],"recess":4}]}}"#;
    let t = build(&parse(src).unwrap()).unwrap();
    assert_eq!(t.light(), 90);
    let (rim, face) = (crate::widget::NodeId(2), crate::widget::NodeId(3));
    assert!(matches!(
        t.get(rim).unwrap().kind,
        Kind::Bezel(Bezel { from: 90, .. })
    ));
    assert!(matches!(
        t.get(face).unwrap().kind,
        Kind::Dial(Dial {
            from: 90,
            recess: 4,
            ..
        })
    ));
    // Lit from the right, so the shadow falls to the left.
    assert_eq!(t.shadow_offset(rim), Some((-8, 0)));

    let plain = r#"{"width":9,"height":9,"root":{"type":"panel","rect":[0,0,9,9]}}"#;
    assert_eq!(build(&parse(plain).unwrap()).unwrap().light(), 315);
}

#[test]
fn a_filled_piece_takes_a_radius_and_an_outline() {
    let pts = r#""points":[[0,0],[1,0],[1,1]]"#;
    let t = go(&doc(&alloc::format!(
        r#"{{"type":"metal","rect":[0,0,50,50],"radius":6,{pts}}}"#
    )))
    .unwrap();
    let Kind::Metal(m) = &top(&t).kind else {
        panic!("expected metal");
    };
    assert_eq!((m.outline.radius, m.outline.points.len()), (6, 3));

    let t = go(&doc(&alloc::format!(
        r#"{{"type":"polygon","rect":[0,0,50,50],"radius":4,{pts}}}"#
    )))
    .unwrap();
    let Kind::Polygon { outline, .. } = &top(&t).kind else {
        panic!("expected a polygon");
    };
    assert_eq!(outline.radius, 4);

    let t = go(&doc(&alloc::format!(
        r#"{{"type":"roundrect","rect":[0,0,50,50],{pts}}}"#
    )))
    .unwrap();
    let Kind::RoundRect { outline, .. } = &top(&t).kind else {
        panic!("expected a roundrect");
    };
    assert_eq!((outline.radius, outline.points.len()), (8, 3));
}

#[test]
fn a_panel_given_a_shape_is_built_as_a_rounded_one() {
    let plain = go(&doc(r#"{"type":"panel","rect":[0,0,50,50]}"#)).unwrap();
    assert!(matches!(top(&plain).kind, Kind::Panel { .. }));

    let round = go(&doc(
        r##"{"type":"panel","rect":[0,0,50,50],"background":"#102030","radius":5}"##,
    ))
    .unwrap();
    let Kind::RoundRect {
        background,
        outline,
    } = &top(&round).kind
    else {
        panic!("expected a roundrect");
    };
    assert_eq!(*background, Color::rgb(0x10, 0x20, 0x30));
    assert_eq!((outline.radius, outline.is_box()), (5, true));

    let cut = go(&doc(
        r#"{"type":"panel","rect":[0,0,50,50],"points":[[0,0],[1,0],[0,1]]}"#,
    ))
    .unwrap();
    let Kind::RoundRect { outline, .. } = &top(&cut).kind else {
        panic!("expected a roundrect");
    };
    assert_eq!(outline.radius, 0);
}

#[test]
fn an_outline_of_one_or_two_points_is_refused_on_every_filled_piece() {
    for kind in ["metal", "roundrect", "panel"] {
        let src =
            alloc::format!(r#"{{"type":"{kind}","rect":[0,0,50,50],"points":[[0,0],[1,1]]}}"#);
        assert_eq!(
            go(&doc(&src)).unwrap_err(),
            BuildError::BadField { field: "points" },
            "{kind}"
        );
    }
}

#[test]
fn a_point_can_carry_a_fillet_or_a_chamfer_of_its_own() {
    use crate::widget::outline::Corner;
    let t = go(&doc(
        r#"{"type":"panel","rect":[0,0,50,50],"radius":4,"points":[
            [0,0], {"at":[1,0],"fillet":12}, {"at":[1,1],"chamfer":6},
            {"at":[0.5,1],"fillet":0}, [0,1]]}"#,
    ))
    .unwrap();
    let Kind::RoundRect { outline, .. } = &top(&t).kind else {
        panic!("expected a roundrect");
    };
    assert_eq!(outline.points[2], (1.0, 1.0));
    assert_eq!(
        outline.corners,
        [
            Corner::Fillet(4),
            Corner::Fillet(12),
            Corner::Chamfer(6),
            Corner::Sharp,
            Corner::Fillet(4)
        ]
    );

    // Plain pairs say nothing of their own, so the radius stays in charge.
    let plain = go(&doc(
        r#"{"type":"metal","rect":[0,0,50,50],"radius":4,"points":[[0,0],[1,0],[1,1]]}"#,
    ))
    .unwrap();
    let Kind::Metal(m) = &top(&plain).kind else {
        panic!("expected metal");
    };
    assert!(m.outline.corners.is_empty());
    assert_eq!(m.outline.corner(1), Corner::Fillet(4));

    for bad in [
        r#"[[0,0],[1,0],{"at":[1,1],"fillet":2,"chamfer":2}]"#,
        r#"[[0,0],[1,0],{"at":[1,1],"chamfer":-1}]"#,
        r#"[[0,0],[1,0],{"at":[1],"fillet":2}]"#,
        r#"[[0,0],[1,0],{"fillet":2}]"#,
    ] {
        let src = alloc::format!(r#"{{"type":"metal","rect":[0,0,50,50],"points":{bad}}}"#);
        assert_eq!(
            go(&doc(&src)).unwrap_err(),
            BuildError::BadField { field: "points" },
            "{bad}"
        );
    }
}

#[test]
fn an_odometer_takes_a_font_by_name_as_a_label_does() {
    let src = r##"{"width":100,"height":50,"fonts":["x/din-28.cpfn"],"root":
        {"type":"odometer","rect":[0,0,90,20],"text":"12","digits":2,"font":"hack-24"}}"##;
    let tree = build(&parse(src).unwrap()).unwrap();
    let Kind::Odometer(Drum { font, .. }) = top(&tree).kind else {
        panic!("not an odometer");
    };
    assert_ne!(font, 0, "the named font was not taken");
    let unknown = src.replace("hack-24", "no-such-font");
    assert!(build(&parse(&unknown).unwrap()).is_err());
}
