// SPDX-License-Identifier: GPL-3.0-only
//! Ready-made widgets for a cluster that shows a phone: where its picture
//! goes, and the labels a firmware built with Android Auto fills in from
//! what the phone says. Each is an ordinary widget with the name such a
//! firmware looks for; the text here is only a sample to lay out against.

use std::fmt::Write;

/// The presets, as the kinds the add menu offers.
pub(crate) const KINDS: &[&str] = &[
    "phone:screen",
    "phone:map",
    "phone:guidance",
    "phone:arrows",
    "phone:turn",
    "phone:distance",
    "phone:road",
    "phone:eta",
    "phone:remaining",
    "phone:battery",
    "phone:song",
    "phone:artist",
];

/// Every turn a phone can name, and the way its arrow points: degrees
/// clockwise from straight ahead, or none for a page left empty.
const TURNS: &[(&str, Option<f32>)] = &[
    ("none", None),
    ("depart", Some(0.0)),
    ("straight", Some(0.0)),
    ("keep left", Some(-25.0)),
    ("keep right", Some(25.0)),
    ("slight left", Some(-45.0)),
    ("slight right", Some(45.0)),
    ("left", Some(-90.0)),
    ("right", Some(90.0)),
    ("sharp left", Some(-135.0)),
    ("sharp right", Some(135.0)),
    ("u-turn", Some(180.0)),
    ("exit left", Some(-45.0)),
    ("exit right", Some(45.0)),
    ("fork left", Some(-25.0)),
    ("fork right", Some(25.0)),
    ("merge", Some(0.0)),
    ("roundabout", Some(0.0)),
    ("ferry", Some(0.0)),
    ("arrive", None),
];

/// An arrow pointing up, in the unit square.
const ARROW: [(f32, f32); 7] = [
    (0.5, 0.0),
    (0.95, 0.45),
    (0.66, 0.45),
    (0.66, 1.0),
    (0.34, 1.0),
    (0.34, 0.45),
    (0.05, 0.45),
];
/// A diamond, for having arrived.
const DIAMOND: [(f32, f32); 4] = [(0.5, 0.05), (0.95, 0.5), (0.5, 0.95), (0.05, 0.5)];

/// A polygon's points, turned about the square's centre and kept inside it.
fn points(shape: &[(f32, f32)], degrees: f32) -> String {
    let (sin, cos) = degrees.to_radians().sin_cos();
    // A square turned 45 degrees overhangs its own corners.
    let shrink = 1.0 / (sin.abs() + cos.abs()).max(1.0);
    let mut out = String::new();
    for (index, (x, y)) in shape.iter().enumerate() {
        let (dx, dy) = ((x - 0.5) * shrink, (y - 0.5) * shrink);
        let (x, y) = (0.5 + dx * cos - dy * sin, 0.5 + dx * sin + dy * cos);
        let comma = if index == 0 { "" } else { ", " };
        let _ = write!(out, "{comma}[{x:.3}, {y:.3}]");
    }
    out
}

/// One page of the arrows pager.
fn page(name: &str, turn: Option<f32>) -> String {
    let shape = match (name, turn) {
        ("arrive", _) => points(&DIAMOND, 0.0),
        (_, Some(degrees)) => points(&ARROW, degrees),
        _ => {
            return format!(r#"{{ "type": "panel", "rect": [0, 0, 96, 96], "name": "{name}" }}"#);
        }
    };
    format!(
        r##"{{ "type": "panel", "rect": [0, 0, 96, 96], "name": "{name}", "children": [
          {{ "type": "polygon", "rect": [8, 8, 80, 80], "points": [{shape}], "color": "#58a6ff" }}] }}"##
    )
}

fn label(name: &str, sample: &str, color: &str, rect: &str) -> String {
    format!(
        r##"{{ "type": "label", "rect": {rect}, "name": "{name}", "text": "{sample}", "scale": 2, "color": "{color}" }}"##
    )
}

/// Where a picture from the phone goes, with something to see until one is.
fn picture(name: &str, title: &str, note: &str) -> String {
    format!(
        r##"{{ "type": "panel", "rect": [8, 8, 400, 240], "name": "{name}", "background": "#0f1a26", "children": [
          {{ "type": "grid", "rect": [0, 0, 400, 240], "pitch_x": 40, "pitch_y": 40, "width": 1, "color": "#16283a" }},
          {{ "type": "label", "rect": [0, 100, 400, 16], "text": "{title}", "scale": 2, "color": "#58a6ff", "align": "center" }},
          {{ "type": "label", "rect": [0, 124, 400, 8], "text": "{note}", "color": "#8b949e", "align": "center" }}] }}"##
    )
}

/// The scene source for a preset, or `None` if `kind` is not one.
pub(crate) fn widget(kind: &str) -> Option<String> {
    Some(match kind {
        "phone:screen" => picture(
            "phone",
            "PHONE SCREEN",
            "the whole interface of the phone, with touch",
        ),
        "phone:map" => picture("map", "PHONE MAP", "only the map from the phone"),
        "phone:arrows" => {
            let pages: Vec<String> = TURNS.iter().map(|(name, turn)| page(name, *turn)).collect();
            format!(
                r#"{{ "type": "pager", "rect": [8, 8, 96, 96], "name": "nav turn", "axis": "horizontal",
        "page": 8, "swipe": false, "children": [
        {}] }}"#,
                pages.join(",\n        ")
            )
        }
        "phone:guidance" => format!(
            r#"{{ "type": "panel", "rect": [8, 8, 320, 76], "name": "nav", "children": [
          {}, {}, {}] }}"#,
            label("nav turn", "right", "#58a6ff", "[0, 0, 320, 16]"),
            label("nav distance", "0.3 mi", "#f0f6fc", "[0, 24, 320, 16]"),
            label("nav road", "SW Maple St", "#8b949e", "[0, 52, 320, 16]"),
        ),
        "phone:turn" => label("nav turn", "right", "#58a6ff", "[8, 8, 200, 16]"),
        "phone:distance" => label("nav distance", "0.3 mi", "#f0f6fc", "[8, 8, 120, 16]"),
        "phone:road" => label("nav road", "SW Maple St", "#8b949e", "[8, 8, 240, 16]"),
        "phone:eta" => label("nav eta", "11:21", "#f0f6fc", "[8, 8, 120, 16]"),
        "phone:remaining" => label("nav remaining", "68 mi", "#8b949e", "[8, 8, 120, 16]"),
        "phone:battery" => label("phone battery", "87%", "#3fb950", "[8, 8, 80, 16]"),
        "phone:song" => label("media song", "Song title", "#f0f6fc", "[8, 8, 240, 16]"),
        "phone:artist" => label("media artist", "Artist", "#8b949e", "[8, 8, 240, 16]"),
        _ => return None,
    })
}

pub(crate) fn title(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "phone:screen" => "Phone screen",
        "phone:map" => "Phone map",
        "phone:guidance" => "Next turn, in words",
        "phone:arrows" => "Next turn, as an arrow",
        "phone:turn" => "Turn name",
        "phone:distance" => "Distance to the turn",
        "phone:road" => "Road to turn onto",
        "phone:eta" => "Arrival time",
        "phone:remaining" => "Distance remaining",
        "phone:battery" => "Phone battery",
        "phone:song" => "Song playing",
        "phone:artist" => "Artist playing",
        _ => return None,
    })
}

pub(crate) fn hint(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "phone:screen" => {
            "Android Auto's whole interface goes here and takes touches. At most 800x480; it fades into whatever is beside it."
        }
        "phone:map" => {
            "Only the phone's map goes here, with no buttons, as on an instrument cluster. At most 800x480."
        }
        "phone:guidance" => {
            "Turn, distance and road as three labels in a group that is drawn only while a route is being guided."
        }
        "phone:arrows" => {
            "A page per kind of turn, each with an arrow to redraw as you like; the page for the next turn is shown."
        }
        "phone:turn" => "The next turn in words, such as \"slight left\".",
        "phone:distance" => "How far the next turn is, as the phone words it.",
        "phone:road" => "The road the next turn leads onto.",
        "phone:eta" => "When the phone expects to arrive. Not every phone says.",
        "phone:remaining" => "How far the destination is. Not every phone says.",
        "phone:battery" => "The phone's charge. Not every phone says.",
        "phone:song" => "The title of what the phone is playing.",
        "phone:artist" => "Who it is by.",
        _ => return None,
    })
}
