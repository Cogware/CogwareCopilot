// SPDX-License-Identifier: GPL-3.0-only
//! The fields of a lamp and of a bank's accent cells, and what the pane calls
//! them.

use copilot::Color;
use copilot::widget::{Accent, Kind};

use super::Value;

/// The words a lamp's `symbol` may take: none, then every symbol the
/// library draws, in its own order.
pub(crate) const SYMBOLS: &[&str] = &[
    "none",
    "turn_left",
    "turn_right",
    "hazard",
    "warning",
    "high_beam",
    "low_beam",
    "brake",
    "parking_brake",
    "battery",
    "oil",
    "engine",
    "coolant",
    "fuel",
    "seatbelt",
    "door",
    "washer",
    "bulb",
    "fog",
    "rear_fog",
    "cruise",
    "abs",
];

/// How a symbol's solid parts may be drawn.
pub(crate) const SYMBOL_STYLES: &[&str] = &["solid", "outline"];

/// What of a symbol lamp lights: the symbol, or the box behind a dark one.
pub(crate) const LIT_PARTS: &[&str] = &["symbol", "background"];

/// The symbol colour a lamp starts with when its background is made the
/// part that lights.
pub(crate) const PRINTED: &str = "\"#000000ff\"";

/// Whether a lamp's unlit colour is its own, rather than the lit one dimmed
/// by `glow` as a scene naming no `off` gets.
pub(crate) fn has_own_unlit(kind: &Kind) -> bool {
    matches!(kind, Kind::Led { color, glow, off, .. } if *off != copilot::widget::unlit(*color, *glow))
}

/// A lamp's fields, or `None` for any other kind.
pub(super) fn fields(kind: &Kind) -> Option<Vec<(&'static str, Value)>> {
    let Kind::Led {
        color,
        level,
        glow,
        off,
        symbol,
        mask,
        print,
    } = kind
    else {
        return None;
    };
    let word = symbol.map_or("none", |s| s.name());
    let mut fields = vec![
        ("level", Value::Frac(*level)),
        ("symbol", Value::Choice(word, SYMBOLS)),
        ("color", Value::Color(*color)),
        ("off", Value::Color(*off)),
    ];
    // The dimming factor means nothing once the unlit colour is picked
    // outright, and a box that changes nothing is worse than no box.
    if !has_own_unlit(kind) {
        fields.push(("glow", Value::Frac(*glow)));
    }
    // A lamp that is its symbol has no second colour, so the row for one
    // appears only once the background is what lights.
    if symbol.is_some() {
        let part = if mask.is_some() {
            "background"
        } else {
            "symbol"
        };
        fields.insert(2, ("lit_part", Value::Choice(part, LIT_PARTS)));
        if let Some(mask) = mask {
            fields.push(("mask", Value::Color(*mask)));
        }
        let style = if print.hollow { "outline" } else { "solid" };
        fields.push(("symbol_style", Value::Choice(style, SYMBOL_STYLES)));
        let scale = if print.symbol_scale > 0.0 {
            print.symbol_scale
        } else {
            1.0
        };
        fields.push(("symbol_scale", Value::Frac(scale)));
    }
    // A lamp in a shape of its own is its own symbol, and is outlined as
    // one is.
    if symbol.is_none() && print.legend.is_empty() && !print.fills_box() {
        let style = if print.hollow { "outline" } else { "solid" };
        fields.push(("symbol_style", Value::Choice(style, SYMBOL_STYLES)));
    }
    fields.push(("legend", Value::Text(print.legend.clone())));
    if !print.legend.is_empty() {
        fields.push(("scale", Value::Count(u32::from(print.scale.max(1)))));
        // Words alone are the lamp until the background is made to light.
        if symbol.is_none() {
            let part = if mask.is_some() {
                "background"
            } else {
                "symbol"
            };
            fields.push(("lit_part", Value::Choice(part, LIT_PARTS)));
            if let Some(mask) = mask {
                fields.push(("mask", Value::Color(*mask)));
            }
        }
    }
    // The row is there before any border is, showing the lit colour,
    // because picking a colour is how one is added.
    fields.push(("border", Value::Color(print.border.unwrap_or(*color))));
    if print.hollow || print.border.is_some() {
        fields.push(("stroke", Value::Count(print.stroke)));
    }
    // A gap is between a border and the body, and needs both.
    if print.border.is_some() && (mask.is_some() || (symbol.is_none() && print.legend.is_empty())) {
        fields.push(("border_gap", Value::Count(print.gap)));
    }
    // The body has corners only while it is the body that is drawn, and
    // only as one outline.
    if print.parts.is_empty() && (mask.is_some() || (symbol.is_none() && print.legend.is_empty())) {
        fields.push(("radius", Value::Count(print.shape.radius)));
    }
    Some(fields)
}

/// The rows for a bank's accent cells. The colour row is there before any
/// accent is, showing the body's colour, because picking one is how an
/// accent is added.
pub(super) fn accent_fields(
    accent: Option<Accent>,
    fill: Color,
    track: Color,
) -> Vec<(&'static str, Value)> {
    match accent {
        None => vec![("accent", Value::Color(fill))],
        Some(a) => vec![
            ("accent", Value::Color(a.color)),
            ("accent_every", Value::Count(a.every)),
            ("accent_from", Value::Count(a.from)),
            ("accent_track", Value::Color(a.track.unwrap_or(track))),
        ],
    }
}

/// A field's visible name, explanation and numeric suffix, for the fields
/// described here.
pub(super) fn field(kind: &Kind, key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let lamp = matches!(kind, Kind::Led { .. });
    Some(match key {
        "color" if lamp => ("Lit colour", "", ""),
        "off" => ("Unlit colour", "Unset, it is the lit colour dimmed.", ""),
        "glow" => (
            "Unlit brightness",
            "How much of the lit colour shows when off.",
            "",
        ),
        "level" => (
            "Value",
            "Shown when no data is arriving. 0 is off and 1 is on.",
            "",
        ),
        "symbol" => ("Symbol", "", ""),
        "lit_part" => (
            "Lights up",
            "The symbol alone, or the whole box with the symbol dark on it.",
            "",
        ),
        "mask" => (
            "Print colour",
            "The symbol and the words, over the lit background.",
            "",
        ),
        "legend" if lamp => (
            "Legend",
            "Words printed on the lamp, under its symbol if it has one.",
            "",
        ),
        "symbol_style" => (
            "Symbol style",
            "Filled, or drawn as a thin outline the way a printed plate has it. A lamp in a shape of its own is outlined the same way.",
            "",
        ),
        "symbol_scale" => (
            "Symbol size",
            "Against the lamp: 1 is as large as fits, 0.5 is half that, in the middle of it.",
            "",
        ),
        "border" if lamp => (
            "Border colour",
            "An outline printed round the symbol or the lamp's shape. It stays as it is whether the lamp is lit or not.",
            "",
        ),
        "stroke" if lamp => ("Outline width", "", " px"),
        "border_gap" => (
            "Border gap",
            "Dark space between the border and the lit body inside it.",
            " px",
        ),
        "accent" => (
            "Accent colour",
            "Every Nth cell in a second colour, like a printed scale.",
            "",
        ),
        "accent_every" => ("Accent every", "", " cells"),
        "accent_from" => ("First accent", "Counted from 0.", ""),
        "accent_track" => ("Unlit accent", "", ""),
        _ => return None,
    })
}

/// How a symbol's name is shown in the picker.
pub(super) fn choice(word: &str) -> Option<&'static str> {
    Some(match word {
        "none" => "None (plain rectangle)",
        "symbol" => "The symbol or the words",
        "solid" => "Filled",
        "outline" => "Outline",
        "seatbelt" => "Seat belt",
        "door" => "Door open",
        "washer" => "Washer fluid",
        "bulb" => "Lamp failure",
        "fog" => "Front fog",
        "rear_fog" => "Rear fog",
        "cruise" => "Cruise control",
        "abs" => "ABS",
        "background" => "The background (print stays dark)",
        "turn_left" => "Turn left",
        "turn_right" => "Turn right",
        "hazard" => "Hazard",
        "warning" => "Warning",
        "high_beam" => "High beam",
        "low_beam" => "Low beam",
        "brake" => "Brake",
        "parking_brake" => "Parking brake",
        "battery" => "Battery",
        "oil" => "Oil pressure",
        "engine" => "Check engine",
        "coolant" => "Coolant temperature",
        "fuel" => "Fuel",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use copilot::widget::Symbol;

    fn lamp(extra: &str) -> Kind {
        let source = format!(
            r##"{{"width":10,"height":10,"root":{{"type":"led","rect":[0,0,10,10],"color":"#ff0000ff"{extra}}}}}"##
        );
        let tree = copilot::scene::build(&copilot::scene::parse(&source).unwrap()).unwrap();
        let id = tree.get(copilot::widget::ROOT).unwrap().children[0];
        tree.get(id).unwrap().kind.clone()
    }

    fn keys(kind: &Kind) -> Vec<&'static str> {
        fields(kind).unwrap().into_iter().map(|(k, _)| k).collect()
    }

    #[test]
    fn the_picker_lists_every_symbol_the_library_draws() {
        let drawn: Vec<&str> = Symbol::ALL.iter().map(|s| s.name()).collect();
        assert_eq!(&SYMBOLS[1..], drawn);
        for word in SYMBOLS.iter().chain(LIT_PARTS).chain(SYMBOL_STYLES) {
            assert!(choice(word).is_some(), "{word}");
        }
    }

    #[test]
    fn the_dimming_factor_is_offered_only_while_it_decides_the_unlit_colour() {
        assert!(keys(&lamp("")).contains(&"glow"));
        assert!(keys(&lamp(r#","glow":0.4"#)).contains(&"glow"));
        let own = lamp(r##","off":"#303030ff""##);
        assert!(has_own_unlit(&own));
        assert!(!keys(&own).contains(&"glow"));
    }

    #[test]
    fn which_part_lights_is_asked_of_a_symbol_lamp_and_its_colour_of_a_backlit_one() {
        assert!(!keys(&lamp("")).contains(&"lit_part"));
        let symbol = keys(&lamp(r#","symbol":"oil""#));
        assert!(symbol.contains(&"lit_part") && !symbol.contains(&"mask"));
        let backlit = lamp(r##","symbol":"oil","mask":"#000000ff""##);
        assert!(keys(&backlit).contains(&"mask"));
        let part = fields(&backlit)
            .unwrap()
            .into_iter()
            .find(|(k, _)| *k == "lit_part");
        assert_eq!(
            part,
            Some(("lit_part", Value::Choice("background", LIT_PARTS)))
        );
    }

    #[test]
    fn what_is_printed_on_a_lamp_brings_only_the_rows_that_apply_to_it() {
        let bare = keys(&lamp(""));
        assert!(bare.contains(&"legend") && bare.contains(&"border") && bare.contains(&"radius"));
        assert!(!bare.contains(&"stroke") && !bare.contains(&"scale"));
        let worded = keys(&lamp(r#","legend":"OIL""#));
        assert!(worded.contains(&"scale") && worded.contains(&"lit_part"));
        assert!(
            !worded.contains(&"radius"),
            "words alone have no body to round"
        );
        let symbol = keys(&lamp(r#","symbol":"oil","symbol_style":"outline""#));
        assert!(symbol.contains(&"symbol_style") && symbol.contains(&"stroke"));
        let shaped = keys(&lamp(
            r#","points":[[0.5,0],[1,1],[0,1]],"symbol_style":"outline""#,
        ));
        assert!(shaped.contains(&"symbol_style") && shaped.contains(&"stroke"));
        assert!(!keys(&lamp("")).contains(&"symbol_style"));
        let edged = lamp(r##","border":"#ffffffff""##);
        assert!(keys(&edged).contains(&"stroke"));
        assert_eq!(field(&edged, "stroke").unwrap().0, "Outline width");
        assert!(keys(&edged).contains(&"border_gap") && !bare.contains(&"border_gap"));
    }

    #[test]
    fn an_accent_shows_its_other_rows_only_once_it_exists() {
        let (fill, track) = (Color::WHITE, Color::BLACK);
        assert_eq!(accent_fields(None, fill, track).len(), 1);
        let some = Accent {
            color: fill,
            track: None,
            every: 5,
            from: 0,
        };
        assert_eq!(accent_fields(Some(some), fill, track).len(), 4);
    }
}
