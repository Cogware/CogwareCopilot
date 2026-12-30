// SPDX-License-Identifier: GPL-3.0-only
//! Every property the inspector offers is one the parser accepts.

use super::*;

/// Every kind the editor offers, by the name the scene format uses.
const KINDS: &[&str] = &[
    "menu",
    "fps",
    "panel",
    "pager",
    "roundrect",
    "frame",
    "label",
    "bar",
    "led",
    "arc",
    "needle",
    "scale",
    "line",
    "chart",
    "image",
    "anim",
    "sevenseg",
    "gradient",
    "polygon",
    "ruler",
    "segbar",
    "grid",
    "bezel",
    "dial",
    "odometer",
    "metal",
    "sweep",
    "reflection",
];

/// A minimal document holding one widget of `kind`, with `set` overriding
/// or adding one field.
///
/// The required fields are supplied only when the override does not
/// already carry them: a key written twice is read once, and the test
/// would be measuring the parser's choice of duplicate rather than
/// whether the inspector's name was understood.
fn doc(kind: &str, set: Option<(&str, String)>) -> String {
    let required: &[(&str, &str)] = match kind {
        "menu" => &[("menu", "\"display\"")],
        "label" | "sevenseg" => &[("text", "\"x\"")],
        "image" => &[("image", "0")],
        "anim" => &[("anim", "0")],
        "sweep" => &[("points", "[[0,1],[1,0]]")],
        _ => &[],
    };
    let mut body = String::new();
    for (k, v) in required {
        if set.as_ref().is_some_and(|(n, _)| n == k) {
            continue;
        }
        body.push_str(&format!(r#","{k}":{v}"#));
    }
    if let Some((k, v)) = &set {
        body.push_str(&format!(r#","{k}":{v}"#));
    }
    format!(
        r#"{{"width":100,"height":100,"root":{{"type":"panel","rect":[0,0,100,100],
           "children":[{{"type":"{kind}","rect":[0,0,50,50]{body}}}]}}}}"#
    )
}

/// The kind of the single child, built from source.
fn kind_of(src: &str) -> Kind {
    let parsed = copilot::scene::parse(src).expect("test document must parse");
    let tree = copilot::scene::build(&parsed).expect("test document must build");
    let root = tree.get(copilot::widget::ROOT).expect("a root");
    let outer = tree.get(root.children[0]).expect("the document's root");
    tree.get(outer.children[0])
        .expect("the widget")
        .kind
        .clone()
}

/// A value of the same shape but a different content, so that writing it
/// and reading it back proves the field name was understood.
fn distinct(v: &Value) -> Value {
    match v {
        Value::Color(c) => Value::Color(if c.r == 0x11 {
            Color::rgba(0x22, 0x33, 0x44, 0x55)
        } else {
            Color::rgba(0x11, 0x22, 0x33, 0x44)
        }),
        Value::Text(t) => Value::Text(if t == "zz" { "yy".into() } else { "zz".into() }),
        Value::Frac(f) => Value::Frac(if (*f - 0.75).abs() < 1e-6 { 0.25 } else { 0.75 }),
        Value::Ratio(f) => Value::Ratio(if (*f - 0.75).abs() < 1e-6 { 0.25 } else { 0.75 }),
        Value::Count(n) => Value::Count(if *n == 7 { 9 } else { 7 }),
        Value::Whole(n) => Value::Whole(if *n == -37 { 41 } else { -37 }),
        Value::Flag(b) => Value::Flag(!*b),
        Value::Choice(w, all) => {
            let other = all.iter().find(|o| *o != w).expect("two choices");
            Value::Choice(other, all)
        }
        Value::Lengths(t) => Value::Lengths(if t == "75 25" { "50 50" } else { "75 25" }.into()),
    }
}

#[test]
fn every_kind_the_palette_offers_has_properties() {
    for offered in crate::menu::kinds() {
        assert!(
            KINDS.contains(&offered),
            "{offered} is offered and untested"
        );
    }
    for k in KINDS {
        // `frame` has one and `panel` has one; none should have none, or
        // selecting it shows an empty inspector and looks broken.
        assert!(
            !fields(&kind_of(&doc(k, None))).is_empty(),
            "{k} exposes nothing to edit"
        );
    }
}

#[test]
fn every_property_the_inspector_offers_is_one_the_parser_accepts() {
    // The failure this catches is a typo in a field name: the inspector
    // writes it, the parser ignores it, and the value silently does not
    // change. Writing a *different* value and reading it back is what
    // makes that visible.
    for k in KINDS {
        for (name, before) in fields(&kind_of(&doc(k, None))) {
            let want = distinct(&before);
            let src = doc(k, Some((name, want.to_scene())));
            let parsed = copilot::scene::parse(&src)
                .unwrap_or_else(|e| panic!("{k}.{name} did not parse: {e:?}"));
            let tree = copilot::scene::build(&parsed)
                .unwrap_or_else(|e| panic!("{k}.{name} did not build: {e:?}"));
            let root = tree.get(copilot::widget::ROOT).expect("a root");
            let outer = tree.get(root.children[0]).expect("the document's root");
            let after = &tree.get(outer.children[0]).expect("the widget").kind;

            let got = fields(after)
                .into_iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v)
                .unwrap_or_else(|| panic!("{k}.{name} vanished after a round trip"));
            assert_eq!(
                got.to_scene(),
                want.to_scene(),
                "{k}.{name} did not take: wrote {}, read {}",
                want.to_scene(),
                got.to_scene()
            );
        }
    }
}

#[test]
fn a_colour_is_written_with_its_alpha() {
    // Without it a half-transparent track reads back opaque, and the
    // widget changes the moment anyone touches an unrelated field.
    let v = Value::Color(Color::rgba(0x12, 0x34, 0x56, 0x78));
    assert_eq!(v.to_scene(), "\"#12345678\"");
}

#[test]
fn a_quote_in_a_label_does_not_end_the_string() {
    let v = Value::Text(String::from("say \"hi\"\\ now"));
    let src = format!(
        r#"{{"width":10,"height":10,"root":{{"type":"label",
                          "rect":[0,0,10,10],"text":{}}}}}"#,
        v.to_scene()
    );
    let parsed = copilot::scene::parse(&src).expect("an escaped quote must survive");
    let tree = copilot::scene::build(&parsed).expect("and must build");
    let root = tree.get(copilot::widget::ROOT).expect("a root");
    let Kind::Label { text, .. } = &tree.get(root.children[0]).expect("the label").kind else {
        panic!("expected a label");
    };
    assert_eq!(text, "say \"hi\"\\ now");
}

#[test]
fn a_newline_in_a_label_survives_the_round_trip() {
    let v = Value::Text(String::from("a\nb\tc"));
    assert_eq!(v.to_scene(), "\"a\\nb\\tc\"");
    let kind = kind_of(&doc("label", Some(("text", v.to_scene()))));
    let Kind::Label { text, .. } = kind else {
        panic!("expected a label");
    };
    assert_eq!(text, "a\nb\tc");
}

#[test]
fn playback_speed_is_not_a_fraction() {
    for speed in [-2.0, 0.0, 0.5, 3.0] {
        let kind = kind_of(&doc("anim", Some(("speed", speed.to_string()))));
        assert!(fields(&kind).contains(&("speed", Value::Ratio(speed))));
    }
}

#[test]
fn every_offered_field_has_a_label_of_its_own() {
    for k in KINDS {
        let kind = kind_of(&doc(k, None));
        for (name, _) in fields(&kind) {
            let (label, ..) = presentation::field(&kind, name);
            assert!(!label.is_empty() && !label.contains('_'), "{k}.{name}");
            assert_ne!(label, "Other", "{k}.{name}");
        }
    }
}

#[test]
fn a_typed_fraction_keeps_its_precision() {
    assert_eq!(Value::Frac(0.123_456_79).to_scene(), "0.12345679");
    assert_eq!(Value::Frac(1.0).to_scene(), "1");
}
