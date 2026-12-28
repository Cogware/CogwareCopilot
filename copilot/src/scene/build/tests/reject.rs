// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the documents the builder refuses.

use super::*;

#[test]
fn missing_top_level_fields_are_reported_by_name() {
    assert_eq!(
        build(&parse(r#"{"height":1,"root":{"type":"panel","rect":[0,0,1,1]}}"#).unwrap())
            .unwrap_err(),
        BuildError::Missing { field: "width" }
    );
    assert_eq!(
        build(&parse(r#"{"width":1,"root":{"type":"panel","rect":[0,0,1,1]}}"#).unwrap())
            .unwrap_err(),
        BuildError::Missing { field: "height" }
    );
    assert_eq!(
        build(&parse(r#"{"width":1,"height":1}"#).unwrap()).unwrap_err(),
        BuildError::Missing { field: "root" }
    );
}

#[test]
fn a_non_positive_dimension_is_rejected() {
    for src in [
        r#"{"width":0,"height":1,"root":{"type":"panel","rect":[0,0,1,1]}}"#,
        r#"{"width":1,"height":0,"root":{"type":"panel","rect":[0,0,1,1]}}"#,
        r#"{"width":-4,"height":1,"root":{"type":"panel","rect":[0,0,1,1]}}"#,
    ] {
        assert!(
            matches!(
                build(&parse(src).unwrap()),
                Err(BuildError::BadField { .. })
            ),
            "{src} should be rejected"
        );
    }
}

#[test]
fn a_missing_type_is_reported() {
    assert_eq!(
        go(&doc(r#"{"rect":[0,0,1,1]}"#)).unwrap_err(),
        BuildError::Missing { field: "type" }
    );
}

#[test]
fn an_unknown_type_is_reported() {
    assert_eq!(
        go(&doc(r#"{"type":"hologram","rect":[0,0,1,1]}"#)).unwrap_err(),
        BuildError::UnknownType
    );
}

#[test]
fn a_malformed_rect_is_rejected() {
    for r in ["[0,0,1]", "[0,0,1,1,1]", "[]", r#""0,0,1,1""#, "[0,0,-1,1]"] {
        let src = alloc::format!(r#"{{"type":"panel","rect":{r}}}"#);
        assert!(
            matches!(
                go(&doc(&src)),
                Err(BuildError::BadField { field: "rect" } | BuildError::Missing { field: "rect" })
            ),
            "rect {r} should be rejected"
        );
    }
}

#[test]
fn a_missing_rect_is_reported() {
    assert_eq!(
        go(&doc(r#"{"type":"panel"}"#)).unwrap_err(),
        BuildError::Missing { field: "rect" }
    );
}

#[test]
fn a_label_without_text_is_rejected() {
    assert_eq!(
        go(&doc(r#"{"type":"label","rect":[0,0,1,1]}"#)).unwrap_err(),
        BuildError::Missing { field: "text" }
    );
}

#[test]
fn an_image_without_an_index_is_rejected() {
    assert_eq!(
        go(&doc(r#"{"type":"image","rect":[0,0,1,1]}"#)).unwrap_err(),
        BuildError::Missing { field: "image" }
    );
}

#[test]
fn a_negative_image_index_is_rejected() {
    assert_eq!(
        go(&doc(r#"{"type":"image","rect":[0,0,1,1],"image":-1}"#)).unwrap_err(),
        BuildError::BadField { field: "image" }
    );
}

#[test]
fn a_bad_colour_names_the_field_that_held_it() {
    assert_eq!(
        go(&doc(
            r#"{"type":"panel","rect":[0,0,1,1],"background":"nonsense"}"#
        ))
        .unwrap_err(),
        BuildError::BadColor {
            field: "background"
        }
    );
    assert_eq!(
        go(&doc(
            r##"{"type":"frame","rect":[0,0,1,1],"color":"#12345"}"##
        ))
        .unwrap_err(),
        BuildError::BadColor { field: "color" }
    );
}

#[test]
fn deep_nesting_is_rejected_rather_than_overflowing_the_stack() {
    // Same reasoning as the parser: on bare metal a stack overflow is a
    // silent walk past the guard page, not a panic.
    // The parser caps nesting at the same depth, so a deep *document*
    // is refused before the builder sees it. `build` is public and takes a
    // Value, so the cap here is reached by handing it one directly -- which
    // is exactly how a caller with its own document source would hit it.
    fn node(children: Value) -> Value {
        Value::Object(alloc::vec![
            ("type".into(), Value::Str("panel".into())),
            (
                "rect".into(),
                Value::Array(alloc::vec![
                    Value::Int(0),
                    Value::Int(0),
                    Value::Int(1),
                    Value::Int(1)
                ])
            ),
            ("children".into(), children),
        ])
    }
    let mut root = node(Value::Array(alloc::vec![]));
    for _ in 0..(MAX_DEPTH + 5) {
        root = node(Value::Array(alloc::vec![root]));
    }
    let doc = Value::Object(alloc::vec![
        ("width".into(), Value::Int(100)),
        ("height".into(), Value::Int(50)),
        ("root".into(), root),
    ]);
    assert_eq!(build(&doc).unwrap_err(), BuildError::TooDeep);
}

#[test]
fn a_document_that_is_not_an_object_is_rejected() {
    for src in ["[]", "42", r#""hello""#, "null", "true"] {
        assert!(build(&parse(src).unwrap()).is_err(), "{src}");
    }
}

#[test]
fn a_child_that_is_not_an_object_is_rejected() {
    assert!(go(&doc(r#"{"type":"panel","rect":[0,0,1,1],"children":[42]}"#)).is_err());
}

#[test]
fn an_oversized_dimension_is_rejected_not_truncated() {
    // 5_000_000_000 passes `> 0` and then wraps to 705032704 under `as
    // u32`. A scene that asked for an impossible size must be refused, not
    // silently given a different one.
    let src = r#"{"width":5000000000,"height":10,
                      "root":{"type":"panel","rect":[0,0,1,1]}}"#;
    assert_eq!(
        build(&parse(src).unwrap()).unwrap_err(),
        BuildError::BadField { field: "width" }
    );
}

#[test]
fn an_oversized_rect_is_rejected_not_truncated() {
    let src = r#"{"width":10,"height":10,
                      "root":{"type":"panel","rect":[0,0,5000000000,1]}}"#;
    assert_eq!(
        build(&parse(src).unwrap()).unwrap_err(),
        BuildError::BadField { field: "rect" }
    );
}

#[test]
fn an_out_of_range_coordinate_is_rejected_not_truncated() {
    // x and y go through `as i32`, which wraps just as silently.
    let src = r#"{"width":10,"height":10,
                      "root":{"type":"panel","rect":[5000000000,0,1,1]}}"#;
    assert_eq!(
        build(&parse(src).unwrap()).unwrap_err(),
        BuildError::BadField { field: "rect" }
    );
}

#[test]
fn an_out_of_range_angle_is_rejected_rather_than_wrapped() {
    let src = r#"{"width":10,"height":10,
                      "root":{"type":"needle","rect":[0,0,10,10],"start":5000000000}}"#;
    assert_eq!(
        build(&parse(src).unwrap()).unwrap_err(),
        BuildError::BadField { field: "start" }
    );
}

#[test]
fn an_out_of_range_tick_count_is_rejected_rather_than_wrapped() {
    let src = r#"{"width":10,"height":10,
                      "root":{"type":"scale","rect":[0,0,10,10],"ticks":5000000000}}"#;
    assert_eq!(
        build(&parse(src).unwrap()).unwrap_err(),
        BuildError::BadField { field: "ticks" }
    );
}

#[test]
fn geometry_past_what_the_rasteriser_can_multiply_is_refused() {
    // Each of these once reached the first reading and overflowed there.
    for (root, field) in [
        (
            r#"{"type":"arc","rect":[0,0,64,64],"start":2147483647,"end":-2147483648}"#,
            "start",
        ),
        (r#"{"type":"arc","rect":[0,0,64,64],"end":3601}"#, "end"),
        (
            r#"{"type":"arc","rect":[0,0,64,64],"thickness":2147483648}"#,
            "thickness",
        ),
        (
            r#"{"type":"needle","rect":[0,0,64,64],"width":2147483648}"#,
            "width",
        ),
        (
            r#"{"type":"needle","rect":[0,0,64,64],"hub":2147483647}"#,
            "hub",
        ),
        (r#"{"type":"needle","rect":[2147483000,0,64,64]}"#, "rect"),
        (r#"{"type":"panel","rect":[0,-16385,64,64]}"#, "rect"),
        (r#"{"type":"panel","rect":[0,0,16385,64]}"#, "rect"),
        (
            r#"{"type":"roundrect","rect":[0,0,64,64],"radius":16385}"#,
            "radius",
        ),
    ] {
        assert_eq!(
            go(&doc(root)).unwrap_err(),
            BuildError::BadField { field },
            "{root}"
        );
    }
    let wide = r#"{"width":16385,"height":1,"root":{"type":"panel","rect":[0,0,1,1]}}"#;
    assert_eq!(
        go(wide).unwrap_err(),
        BuildError::BadField { field: "width" }
    );
}

#[test]
fn geometry_at_the_limit_builds() {
    let root = r#"{"type":"arc","rect":[-16384,16384,16384,16384],
                   "start":-3600,"end":3600,"thickness":16384}"#;
    go(&doc(root)).expect("the largest geometry the format admits");
}
