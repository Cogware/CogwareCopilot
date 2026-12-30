// SPDX-License-Identifier: GPL-3.0-only
//! The fields of a reflection, and what the pane calls them.

use copilot::widget::Kind;
use copilot::widget::reflection::Style;

use super::Value;

/// How a surface may throw an image back.
const STYLES: &[&str] = &["mirror", "double"];

/// Where what it throws back may be.
const SIDES: &[&str] = &["above", "below", "left", "right"];

/// A reflection's fields, or `None` for any other kind.
///
/// The widget it is of is absent: it is a choice from the scene, and the
/// pane gives it a row of its own.
pub(super) fn fields(kind: &Kind) -> Option<Vec<(&'static str, Value)>> {
    let Kind::Reflection(look) = kind else {
        return None;
    };
    Some(vec![
        ("style", Value::Choice(look.style.name(), STYLES)),
        ("side", Value::Choice(look.side.name(), SIDES)),
        ("offset_x", Value::Whole(look.offset.0)),
        ("offset_y", Value::Whole(look.offset.1)),
        ("strength", Value::Frac(look.strength)),
        ("fade", Value::Frac(look.fade)),
        ("blur", Value::Count(look.blur)),
        ("tint", Value::Color(look.tint)),
    ])
}

/// A field's visible name, explanation and numeric suffix, for the fields
/// only a reflection has.
pub(super) fn field(kind: &Kind, key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let Kind::Reflection(look) = kind else {
        return None;
    };
    Some(match key {
        "style" => (
            "Type",
            "Mirror turns the image over at the edge, as a glossy shelf does. Second image keeps it the right way up and moves it, as thick glass does.",
            "",
        ),
        "side" if look.style == Style::Double => (
            "Brightest at",
            "The edge the second image is strongest at, when it fades.",
            "",
        ),
        "side" => (
            "Reflects what is",
            "Which side of this box the reflected widgets are on.",
            "",
        ),
        "offset_x" => ("Move image across", "Negative moves it left.", " px"),
        "offset_y" => ("Move image down", "Negative moves it up.", " px"),
        "strength" => (
            "Strength",
            "How much of the light comes back. 0 is a dull surface and 1 a perfect mirror.",
            "",
        ),
        "fade" => (
            "Fade",
            "How much of it is gone by the far edge. 0 is even all the way across.",
            "",
        ),
        "blur" => ("Softness", "0 is polished. Up to 32.", " px"),
        "tint" => (
            "Tint",
            "The colour of the surface itself. White adds none.",
            "",
        ),
        _ => return None,
    })
}

/// A displayed choice, for the words only a reflection uses.
pub(super) fn choice(word: &str) -> Option<&'static str> {
    Some(match word {
        "mirror" => "Mirror",
        "double" => "Second image",
        "above" => "Above",
        "below" => "Below",
        _ => return None,
    })
}
