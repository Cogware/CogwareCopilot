// SPDX-License-Identifier: GPL-3.0-only
//! The mechanical parts in the inspector: a bezel, a dial and an odometer.

use copilot::widget::Kind;
use copilot::widget::mech::{Bezel, Dial, Drum, Metal};
use copilot::widget::sweep::Sweep;

use super::Value;

/// The editable properties of a mechanical part, or `None` for any other kind.
pub(super) fn fields(kind: &Kind) -> Option<Vec<(&'static str, Value)>> {
    Some(match kind {
        Kind::Bezel(Bezel {
            thickness,
            light,
            dark,
            // Where the light is belongs to the scene, not to one rim.
            from: _,
        }) => vec![
            ("thickness", Value::Count(*thickness)),
            ("light", Value::Color(*light)),
            ("dark", Value::Color(*dark)),
        ],
        Kind::Dial(Dial {
            color,
            edge,
            recess,
            recess_color,
            from: _,
        }) => vec![
            ("color", Value::Color(*color)),
            ("edge", Value::Color(*edge)),
            ("recess", Value::Count(*recess)),
            ("recess_color", Value::Color(*recess_color)),
        ],
        Kind::Odometer(Drum {
            text,
            digits,
            decimals,
            color,
            drum,
            decimal_color,
            decimal_drum,
            gap,
            scale,
            shade,
            bulb,
            font: _,
        }) => vec![
            ("text", Value::Text(text.clone())),
            ("digits", Value::Count(*digits)),
            ("decimals", Value::Count(*decimals)),
            ("color", Value::Color(*color)),
            ("drum", Value::Color(*drum)),
            ("decimal_color", Value::Color(*decimal_color)),
            ("decimal_drum", Value::Color(*decimal_drum)),
            ("gap", Value::Count(*gap)),
            ("scale", Value::Count(u32::from(*scale))),
            ("shade", Value::Frac(*shade)),
            ("bulb", Value::Color(*bulb)),
        ],
        // An outline and a path are lists of points, moved on the canvas.
        Kind::Metal(Metal {
            outline,
            color,
            grain,
            sheen,
            vertical,
        }) => vec![
            ("color", Value::Color(*color)),
            ("radius", Value::Count(outline.radius)),
            ("grain", Value::Frac(*grain)),
            ("sheen", Value::Frac(*sheen)),
            ("vertical", Value::Flag(*vertical)),
        ],
        Kind::Sweep(Sweep {
            points: _,
            value,
            segments,
            gap,
            thickness,
            upright,
            fill,
            track,
            zones: _,
            accent,
        }) => {
            let mut fields = vec![
                ("value", Value::Frac(*value)),
                ("segments", Value::Count(*segments)),
                ("gap", Value::Count(*gap)),
                ("thickness", Value::Count(*thickness)),
                ("upright", Value::Flag(*upright)),
                ("fill", Value::Color(*fill)),
                ("track", Value::Color(*track)),
            ];
            fields.extend(super::lamp::accent_fields(*accent, *fill, *track));
            fields
        }
        _ => return None,
    })
}

/// A field's visible name, explanation and numeric suffix, for the fields
/// only these parts have.
pub(super) fn field(kind: &Kind, key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let odometer = matches!(kind, Kind::Odometer(_));
    Some(match key {
        "light" => ("Highlight", "The side facing the light.", ""),
        "dark" => ("Shade", "The side facing away.", ""),
        "edge" => ("Edge colour", "The face shades to this at its rim.", ""),
        "recess" => ("Rim shadow", "0 hides it.", " px"),
        "recess_color" => ("Rim shadow colour", "", ""),
        "drum" => ("Wheel colour", "", ""),
        "decimals" => ("Decimal wheels", "", ""),
        "decimal_color" => ("Decimal figure colour", "", ""),
        "decimal_drum" => ("Decimal wheel colour", "", ""),
        "grain" => ("Grain", "How strongly the brush marks show.", ""),
        "sheen" => ("Sheen", "How bright the band of light across it is.", ""),
        "vertical" if matches!(kind, Kind::Metal(_)) => ("Vertical grain", "", ""),
        "upright" => (
            "Upright cells",
            "Cut the cells vertically, not square to the path.",
            "",
        ),
        "thickness" if matches!(kind, Kind::Sweep(_)) => {
            ("Band width", "Width of the band of cells.", " px")
        }
        "bulb" => ("Lamp colour", "White shows the wheels as painted.", ""),
        "shade" => ("Wheel shading", "", ""),
        "digits" if odometer => ("Wheels", "", ""),
        "gap" if odometer => ("Wheel gap", "", " px"),
        "scale" if odometer => ("Figure size", "0 fits the wheel.", "×"),
        _ => return None,
    })
}
