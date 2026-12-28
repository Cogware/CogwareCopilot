// SPDX-License-Identifier: GPL-3.0-only
//! A seven-segment readout in the inspector.

use copilot::widget::Kind;

use super::Value;

/// The editable properties of a readout, or `None` for any other kind.
pub(super) fn fields(kind: &Kind) -> Option<Vec<(&'static str, Value)>> {
    let Kind::SevenSeg {
        text,
        color,
        ghost,
        thickness,
        digits,
        style,
    } = kind
    else {
        return None;
    };
    let mut fields = vec![
        ("text", Value::Text(text.clone())),
        ("digits", Value::Count(*digits)),
        ("color", Value::Color(*color)),
        ("ghosts", Value::Flag(style.ghosts)),
    ];
    // Only what is drawn: a colour for segments that are switched off, or
    // a gap between blocks that are not there, changes nothing on the canvas.
    if style.ghosts {
        fields.push(("ghost", Value::Color(*ghost)));
    }
    fields.push(("backing", Value::Color(style.backing)));
    if !style.backing.is_transparent() {
        fields.push(("backing_gap", Value::Count(style.backing_gap)));
        fields.push(("backing_radius", Value::Count(style.radius)));
    }
    fields.extend([
        ("pad", Value::Count(style.pad)),
        ("digit_width", Value::Count(style.width)),
        ("thickness", Value::Count(*thickness)),
        ("segment_gap", Value::Count(style.gap)),
        ("slant", Value::Whole(i32::from(style.slant))),
    ]);
    Some(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readout(extra: &str) -> Kind {
        let source = format!(
            r#"{{"width":10,"height":10,"root":{{"type":"sevenseg","rect":[0,0,10,10],"text":"8"{extra}}}}}"#
        );
        let tree = copilot::scene::build(&copilot::scene::parse(&source).unwrap()).unwrap();
        let id = tree.get(copilot::widget::ROOT).unwrap().children[0];
        tree.get(id).unwrap().kind.clone()
    }

    fn names(kind: &Kind) -> Vec<&'static str> {
        fields(kind).unwrap().into_iter().map(|(n, _)| n).collect()
    }

    #[test]
    fn a_readout_offers_only_the_fields_that_draw_something() {
        let plain = names(&readout(""));
        assert!(plain.contains(&"ghost") && !plain.contains(&"backing_gap"));
        assert!(plain.contains(&"digit_width") && !plain.contains(&"backing_radius"));
        for field in ["ghosts", "backing", "pad", "segment_gap", "slant"] {
            assert!(plain.contains(&field), "{field}");
        }
        let cut = names(&readout(r##","ghosts":false,"backing":"#101010ff""##));
        assert!(!cut.contains(&"ghost") && cut.contains(&"backing_gap"));
        assert!(cut.contains(&"backing_radius"));
    }

    #[test]
    fn its_fields_read_plainly() {
        let kind = readout("");
        for (field, label) in [
            ("ghosts", "Show unlit segments"),
            ("backing", "Digit block colour"),
            ("thickness", "Segment thickness"),
            ("slant", "Digit slant"),
            ("backing_radius", "Block corner radius"),
            ("digit_width", "Digit width"),
        ] {
            assert_eq!(super::super::presentation::field(&kind, field).0, label);
        }
    }
}
