// SPDX-License-Identifier: GPL-3.0-only
//! The fields of a line, a filled shape and a ruled grid, and what the pane
//! calls those only they have.

use copilot::widget::Kind;

use super::Value;

/// The fields of a line, a polygon or a grid, or `None` for any other kind.
///
/// The points are absent: a curve is dozens of numbers, and a row of drag
/// boxes is a worse way to edit it than the preview.
pub(super) fn fields(kind: &Kind) -> Option<Vec<(&'static str, Value)>> {
    Some(match kind {
        Kind::Line {
            width,
            color,
            color_to,
            closed,
            pen,
            ..
        } => {
            let mut fields = vec![
                ("width", Value::Count(*width)),
                ("color", Value::Color(*color)),
                ("color_to", Value::Color(*color_to)),
                ("closed", Value::Flag(*closed)),
                ("smooth", Value::Flag(pen.smooth)),
                ("dash", Value::Count(pen.dash)),
            ];
            if pen.dash > 0 {
                fields.push(("dash_gap", Value::Count(pen.gap)));
            }
            fields
        }
        Kind::Polygon {
            color,
            outline,
            rim,
        } => {
            let mut fields = vec![
                ("color", Value::Color(*color)),
                ("smooth", Value::Flag(outline.smooth)),
            ];
            // A curve has no corners to round.
            if !outline.smooth {
                fields.push(("radius", Value::Count(outline.radius)));
            }
            // The row is there before any line is, showing the fill colour,
            // because picking a colour is how one is added.
            fields.push(("stroke", Value::Color(rim.color.unwrap_or(*color))));
            if rim.color.is_some() {
                fields.push(("width", Value::Count(rim.width)));
            }
            fields
        }
        Kind::Grid {
            pitch_x,
            pitch_y,
            columns,
            rows,
            width,
            color,
            major,
        } => {
            let mut fields = vec![
                ("pitch_x", Value::Count(*pitch_x)),
                ("pitch_y", Value::Count(*pitch_y)),
                ("columns", Value::Count(*columns)),
                ("rows", Value::Count(*rows)),
                ("width", Value::Count(*width)),
                ("color", Value::Color(*color)),
                ("major_every", Value::Count(major.every)),
            ];
            if major.every > 0 {
                fields.extend([
                    ("major_width", Value::Count(major.width)),
                    ("major_color", Value::Color(major.color)),
                ]);
            }
            fields
        }
        _ => return None,
    })
}

/// A field's visible name, explanation and numeric suffix, for the fields
/// described here.
pub(super) fn field(kind: &Kind, key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let grid = matches!(kind, Kind::Grid { .. });
    Some(match key {
        "smooth" => (
            "Smooth curve",
            "Curves through the points instead of turning at each one.",
            "",
        ),
        "dash" => (
            "Dash length",
            "Breaks the line into dashes this long. 0 keeps it unbroken.",
            " px",
        ),
        "dash_gap" => ("Gap between dashes", "", " px"),
        "stroke" if matches!(kind, Kind::Polygon { .. }) => (
            "Outline colour",
            "A line round the shape in a colour of its own. Remove outline takes it off again.",
            "",
        ),
        "width" if matches!(kind, Kind::Polygon { .. }) => ("Outline width", "", " px"),
        "major_every" if grid => (
            "Heavy line every",
            "Every how many lines one is drawn heavier, counted from the top left. 0 draws them all alike.",
            " lines",
        ),
        "major_width" => ("Heavy line width", "", " px"),
        "major_color" if grid => ("Heavy line colour", "", ""),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(widget: &str) -> Vec<&'static str> {
        let source = format!(r#"{{"width":10,"height":10,"root":{widget}}}"#);
        let tree = copilot::scene::build(&copilot::scene::parse(&source).unwrap()).unwrap();
        let id = tree.get(copilot::widget::ROOT).unwrap().children[0];
        let kind = &tree.get(id).unwrap().kind;
        let fields = fields(kind).unwrap();
        for (key, _) in &fields {
            let (name, ..) = super::super::presentation::field(kind, key);
            assert_ne!(name, "Other", "{key} has no name");
        }
        fields.into_iter().map(|(k, _)| k).collect()
    }

    #[test]
    fn what_goes_with_a_setting_is_offered_once_it_is_on() {
        let line = keys(r#"{"type":"line","rect":[0,0,9,9]}"#);
        assert!(line.contains(&"dash") && !line.contains(&"dash_gap"));
        assert!(keys(r#"{"type":"line","rect":[0,0,9,9],"dash":4}"#).contains(&"dash_gap"));
        let plate = keys(r#"{"type":"polygon","rect":[0,0,9,9]}"#);
        assert!(plate.contains(&"stroke") && !plate.contains(&"width"));
        let edged = r##"{"type":"polygon","rect":[0,0,9,9],"stroke":"#ffffffff","smooth":true}"##;
        assert!(keys(edged).contains(&"width") && !keys(edged).contains(&"radius"));
        let grid = keys(r#"{"type":"grid","rect":[0,0,9,9]}"#);
        assert!(grid.contains(&"major_every") && !grid.contains(&"major_width"));
        let heavy = keys(r#"{"type":"grid","rect":[0,0,9,9],"major_every":5}"#);
        assert!(heavy.contains(&"major_width") && heavy.contains(&"major_color"));
    }
}
