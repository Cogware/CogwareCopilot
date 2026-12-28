// SPDX-License-Identifier: GPL-3.0-only
//! The fields of a ruler, and what the pane calls them.

use copilot::widget::Kind;
use copilot::widget::ruler::MarkShape;

use super::Value;

/// What a ruler's marks may be drawn as.
const MARK_SHAPES: &[&str] = &["cut", "square", "round"];

/// Where the length of a mark cut to a slope is measured.
const LENGTH_AT: &[&str] = &["side", "middle"];

/// What a mark beside a bar of cells stands on.
const MARKS_ON: &[&str] = &["readings", "cells"];

/// A ruler's fields, or `None` for any other kind.
///
/// Its font, the bar it graduates and its own marks are absent: each is a
/// choice from the scene or a list, and the pane gives them rows of their
/// own.
pub(super) fn fields(kind: &Kind) -> Option<Vec<(&'static str, Value)>> {
    let Kind::Ruler(r) = kind else {
        return None;
    };
    let mut fields = vec![
        ("ticks", Value::Count(r.ticks)),
        ("major_every", Value::Count(r.major_every)),
        ("length", Value::Count(r.length)),
        ("width", Value::Count(r.width)),
        ("color", Value::Color(r.color)),
        ("major_color", Value::Color(r.major_color)),
        ("spine", Value::Flag(r.spine)),
        ("flip", Value::Flag(r.flip)),
        ("mark_shape", Value::Choice(r.shape.name(), MARK_SHAPES)),
    ];
    // A ruler beside a bar lies the way the bar does and stands clear of
    // it; one on its own has an orientation and nothing to stand clear of.
    if let Some(track) = &r.track {
        fields.push(("offset", Value::Count(r.offset)));
        // Only a mark cut to a sloping edge has two lengths to choose from,
        // and only a bar of cells has cells to stand on.
        if r.shape == MarkShape::Cut && !track.edges.is_empty() {
            let at = if r.length_at_middle { "middle" } else { "side" };
            fields.push(("length_at", Value::Choice(at, LENGTH_AT)));
        }
        if track.cells.0 > 0 {
            let on = if r.on_cells { "cells" } else { "readings" };
            fields.push(("marks_on", Value::Choice(on, MARKS_ON)));
        }
    } else if r.follows.is_some() {
        fields.push(("offset", Value::Count(r.offset)));
    } else {
        fields.push(("vertical", Value::Flag(r.vertical)));
    }
    fields.push(("label_scale", Value::Count(u32::from(r.label_scale))));
    if r.label_scale > 0 || !r.marks.is_empty() {
        let (from, to) = match (r.stops.first(), r.stops.last()) {
            (Some(first), Some(last)) => (first.0, last.0),
            _ => (0.0, 1.0),
        };
        // A bent scale has more than two ends to type, and is written in
        // the source or taken from the bar.
        if r.stops.len() <= 2 {
            fields.push(("label_from", Value::Ratio(from)));
            fields.push(("label_to", Value::Ratio(to)));
        }
        fields.extend([
            ("label_decimals", Value::Count(u32::from(r.label_decimals))),
            ("label_gap", Value::Count(r.label_gap)),
            ("label_color", Value::Color(r.label_color)),
        ]);
    }
    Some(fields)
}

/// A field's visible name, explanation and numeric suffix, for the fields
/// only a ruler has.
pub(super) fn field(kind: &Kind, key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    if !matches!(kind, Kind::Ruler(_)) {
        return None;
    }
    Some(match key {
        "spine" => ("Spine", "A line along the edge the marks stand on.", ""),
        "flip" => (
            "Other side",
            "Marks reach up or left, rather than down or right.",
            "",
        ),
        "offset" => ("Clear of the bar", "", " px"),
        "mark_shape" => (
            "Mark shape",
            "Cut follows the edge of the bar the mark stands on. Round makes a dot of a mark as long as it is thick.",
            "",
        ),
        "length_at" => (
            "Measure length at",
            "A mark cut to a sloping edge is longer on one side than the other.",
            "",
        ),
        "marks_on" => (
            "Marks stand on",
            "The place of the value itself, which is the line between two cells, or the middle of the cell that lights at that value.",
            "",
        ),
        "label_scale" => (
            "Number size",
            "Numbers the major ticks, or every tick when none is major. 0 prints none.",
            "×",
        ),
        "label_from" => ("First number", "The value at the start of the scale.", ""),
        "label_to" => ("Last number", "The value at the end of the scale.", ""),
        "label_gap" => ("Text gap", "Between a mark and its number or text.", " px"),
        "label_color" => (
            "Text colour",
            "The numbers, and a mark's text unless the mark or its text has a colour of its own.",
            "",
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ruler(extra: &str) -> Kind {
        let source = format!(
            r##"{{"width":90,"height":90,"root":{{"type":"panel","rect":[0,0,90,90],"children":[
                {{"type":"bar","name":"fuel","rect":[0,0,10,80],"vertical":true}},
                {{"type":"ruler","name":"r","rect":[0,0,90,90]{extra}}}]}}}}"##
        );
        let tree = copilot::scene::build(&copilot::scene::parse(&source).unwrap()).unwrap();
        tree.get(tree.find("r").unwrap()).unwrap().kind.clone()
    }

    fn keys(kind: &Kind) -> Vec<&'static str> {
        fields(kind).unwrap().into_iter().map(|(k, _)| k).collect()
    }

    #[test]
    fn the_number_rows_appear_once_there_is_something_to_number() {
        let plain = keys(&ruler(""));
        assert!(plain.contains(&"label_scale") && !plain.contains(&"label_from"));
        let numbered = keys(&ruler(r#","label_scale":1"#));
        assert!(numbered.contains(&"label_from") && numbered.contains(&"label_color"));
        let marked = keys(&ruler(r#","marks":[{"at":0.5,"text":"1/2"}]"#));
        assert!(marked.contains(&"label_gap"));
    }

    #[test]
    fn a_ruler_beside_a_bar_has_a_clearance_and_no_orientation_of_its_own() {
        let alone = keys(&ruler(""));
        assert!(alone.contains(&"vertical") && !alone.contains(&"offset"));
        let beside = keys(&ruler(r#","follows":"fuel""#));
        assert!(beside.contains(&"offset") && !beside.contains(&"vertical"));
    }

    #[test]
    fn the_rows_for_a_slope_and_for_cells_appear_beside_a_bar_that_has_them() {
        let bank = |bar: &str, extra: &str| {
            let source = format!(
                r##"{{"width":90,"height":90,"root":{{"type":"panel","rect":[0,0,90,90],"children":[
                    {{"type":"segbar","name":"revs","rect":[0,0,80,20]{bar}}},
                    {{"type":"ruler","name":"r","rect":[0,0,90,90],"follows":"revs"{extra}}}]}}}}"##
            );
            let tree = copilot::scene::build(&copilot::scene::parse(&source).unwrap()).unwrap();
            tree.get(tree.find("r").unwrap()).unwrap().kind.clone()
        };
        assert!(keys(&ruler("")).contains(&"mark_shape"));
        assert!(!keys(&ruler("")).contains(&"marks_on"));
        let level = keys(&bank("", ""));
        assert!(level.contains(&"marks_on") && !level.contains(&"length_at"));
        let sloped = bank(r#","edge_far":[[0,0.5],[1,0]]"#, r#","marks_on":"cells""#);
        assert!(keys(&sloped).contains(&"length_at"));
        let all = fields(&sloped).unwrap();
        assert!(
            all.iter()
                .any(|(k, v)| *k == "marks_on" && matches!(v, Value::Choice("cells", _)))
        );
        let round = bank(r#","edge_far":[[0,0.5],[1,0]]"#, r#","mark_shape":"round""#);
        assert!(!keys(&round).contains(&"length_at"));
        assert_eq!(field(&round, "marks_on").unwrap().0, "Marks stand on");
    }

    #[test]
    fn the_ends_of_the_scale_show_what_the_ruler_counts_between() {
        let kind = ruler(r#","label_scale":1,"label_from":0,"label_to":80"#);
        let all = fields(&kind).unwrap();
        assert!(all.contains(&("label_to", Value::Ratio(80.0))));
        assert_eq!(field(&kind, "label_to").unwrap().0, "Last number");
        assert!(field(&kind, "ticks").is_none());
    }
}
