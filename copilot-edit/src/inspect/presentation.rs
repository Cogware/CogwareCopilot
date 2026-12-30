// SPDX-License-Identifier: GPL-3.0-only
//! Display names, units and guidance for scene fields.

use copilot::widget::Kind;

/// A field's visible name, explanation and numeric suffix.
pub(crate) fn field(kind: &Kind, key: &str) -> (&'static str, &'static str, &'static str) {
    if let Some(found) = super::mech::field(kind, key)
        .or_else(|| super::lamp::field(kind, key))
        .or_else(|| super::rule::field(kind, key))
        .or_else(|| super::drawn::field(kind, key))
        .or_else(|| super::shine::field(kind, key))
    {
        return found;
    }
    match key {
        "background" => ("Fill colour", "", ""),
        "color" if matches!(kind, Kind::SevenSeg { .. }) => ("Lit colour", "", ""),
        "color" => ("Colour", "", ""),
        "selected" => ("Selected item", "", ""),
        "editing" => ("Item being edited", "", ""),
        "slide" => ("Slide time", "0 cuts straight to the page.", "ms"),
        "row" => ("Row height", "0 fits the text.", "px"),
        "steppers" => ("Stepper buttons", "Show − and + beside each value.", ""),
        "menu" => ("Menu", "A menu defined in the rig, by name.", ""),
        "text" => ("Text", "Replaced by live data when a source is set.", ""),
        "suffix" => ("Suffix", "", ""),
        "scale" => ("Text size", "Whole multiples of the font's own size.", "×"),
        "align" => ("Align", "", ""),
        "valign" => ("Vertical align", "", ""),
        "image" => ("Image", "Its place in the scene's images list, from 0.", ""),
        "anim" => (
            "Animation",
            "Its place in the scene's animations list, from 0.",
            "",
        ),
        "frame" => ("Frame", "", ""),
        "playing" => ("Playing", "", ""),
        "speed" => ("Speed", "Negative plays backwards.", "×"),
        "value" => (
            "Value",
            "Shown when no data is arriving. 0 is the bottom of the scale and 1 the top.",
            "",
        ),
        "fill" => ("Lit colour", "", ""),
        "fill_to" => (
            "Lit colour at full scale",
            "The lit cells shade towards this.",
            "",
        ),
        "track" => ("Unlit colour", "", ""),
        "vertical" => ("Vertical", "", ""),
        "start" => ("Start angle", "Degrees clockwise from twelve o'clock.", "°"),
        "end" => ("End angle", "Less than the start runs anticlockwise.", "°"),
        "thickness" if matches!(kind, Kind::SevenSeg { .. }) => ("Segment thickness", "", " px"),
        "thickness" => ("Width", "", " px"),
        "ghosts" => (
            "Show unlit segments",
            "The faint 8 behind every digit, and in a blank cell.",
            "",
        ),
        "backing" => (
            "Digit block colour",
            "A block behind each digit. Remove digit blocks takes it off again.",
            "",
        ),
        "backing_gap" => ("Gap between blocks", "", " px"),
        "backing_radius" => ("Block corner radius", "0 keeps the blocks square.", " px"),
        "pad" => (
            "Digit inset",
            "How far inside its cell, or its block, each digit is drawn.",
            " px",
        ),
        "digit_width" => (
            "Digit width",
            "0 fits each digit to its cell, and a slant then narrows it. A width of its own is kept when the digit slants.",
            " px",
        ),
        "segment_gap" => (
            "Segment gap",
            "How far apart the ends of two segments that meet are drawn.",
            " px",
        ),
        "slant" => (
            "Digit slant",
            "Tips the digits inside their cells, up to 60 either way. Lean, under Layout, tips the whole readout.",
            "°",
        ),
        "width" => ("Line width", "", " px"),
        "hub" => ("Hub radius", "0 hides it.", " px"),
        "segments" => ("Cells", "On an arc, 0 is a continuous ring.", ""),
        "gap" if matches!(kind, Kind::Arc { .. }) => ("Cell gap", "", "°"),
        "gap" => ("Cell gap", "", " px"),
        "group" => (
            "Cells in a group",
            "Stands the cells in groups with a wider gap between them. 0 spaces them all alike.",
            "",
        ),
        "group_gap" => ("Gap between groups", "In place of the cell gap.", " px"),
        "cursor" => ("Marker colour", "A mark at the current value.", ""),
        "cursor_size" if matches!(kind, Kind::Arc { .. }) => {
            ("Marker width", "0 sizes it to the ring.", "°")
        }
        "cursor_size" => ("Marker cells", "Counted back from the value.", " cells"),
        "lights" => ("Lighting", "", ""),
        "ticks" => ("Ticks", "Counting both ends.", ""),
        "major_every" => ("Major every", "0 draws none.", ""),
        "length" if matches!(kind, Kind::Needle { .. }) => ("Length", "0 reaches the rim.", " px"),
        "length" => ("Tick length", "", " px"),
        "shape" if matches!(kind, Kind::Needle { .. }) => ("Shape", "", ""),
        "label_scale" => ("Number size", "0 prints none.", "×"),
        "label_from" => ("First number", "", ""),
        "label_to" => ("Last number", "", ""),
        "label_decimals" => ("Decimal places", "", ""),
        "label_inset" => ("Number gap", "", " px"),
        "label_color" => ("Number colour", "", ""),
        "tip" => ("Tip width", "0 comes to a point.", " px"),
        "tail" => ("Tail length", "", " px"),
        "inset" => (
            "Inner gap",
            "Where the needle starts, out from the pivot.",
            " px",
        ),
        "hub_color" => ("Hub colour", "", ""),
        "cap" => ("Cap radius", "0 hides it.", " px"),
        "cap_color" => ("Cap colour", "", ""),
        "major_color" => ("Major tick colour", "", ""),
        "ghost" => ("Unlit colour", "", ""),
        "digits" => ("Digit cells", "0 fits the text.", ""),
        "from" => ("Start colour", "", ""),
        "to" => ("End colour", "", ""),
        "track_shape" => ("Unlit cell shape", "", ""),
        "height" => ("Cell height", "Fraction of the profile.", ""),
        "height_min" => (
            "Least cell height",
            "A lit cell stands at least this tall, however low the cell height goes.",
            " px",
        ),
        "dashes" => (
            "Dash lengths",
            "Uneven pieces in place of even divisions: lengths from the base, in any one unit. A / starts the next cell's own list, and the lists repeat along the bank.",
            "",
        ),
        "divisions" => (
            "Cell divisions",
            "Split each cell into pieces across its other axis. 0 keeps a solid cell.",
            "",
        ),
        "div_gap" => ("Division gap", "", " px"),
        "pitch_x" => ("Horizontal spacing", "", " px"),
        "pitch_y" => ("Vertical spacing", "", " px"),
        "columns" => (
            "Columns",
            "Rule the box into this many equal columns, at any size. 0 uses the horizontal spacing.",
            "",
        ),
        "rows" => (
            "Rows",
            "Rule the box into this many equal rows, at any size. 0 uses the vertical spacing.",
            "",
        ),
        "radius" => ("Corner radius", "", " px"),
        "closed" => ("Closed", "Join the last point to the first.", ""),
        "stroke" => ("Line colour", "", ""),
        "color_to" => ("End colour", "The line shades towards this.", ""),
        "history" => (
            "History",
            "Samples kept. 0 plots the values in the scene.",
            " samples",
        ),
        "period_ms" => ("Sample interval", "0 takes one per update.", " ms"),
        "warn" => ("Warning from", "Fraction of the scale; above 1 is off.", ""),
        "warn_stroke" => ("Warning line", "", ""),
        "warn_fill" => ("Warning fill", "", ""),
        "danger" => ("Danger from", "Fraction of the scale; above 1 is off.", ""),
        "danger_stroke" => ("Danger line", "", ""),
        "danger_fill" => ("Danger fill", "", ""),
        "fade_to" => ("Fade to", "Older samples shade towards this.", ""),
        "newest" => ("Newest at", "", ""),
        "page" => ("First page", "From 0, in the order of its children.", ""),
        "axis" => ("Direction", "", ""),
        "wrap" => ("Wrap around", "", ""),
        "swipe" => ("Swipe", "", ""),
        _ => ("Other", "", ""),
    }
}

/// A coherent section for a field; the scene's field order is not changed.
pub(crate) fn group(key: &str) -> &'static str {
    match key {
        "start" | "end" | "thickness" | "width" | "hub" | "segments" | "gap" | "cursor_size"
        | "tip" | "tail" | "inset" | "cap" | "ticks" | "major_every" | "length" | "vertical"
        | "height" | "height_min" | "dashes" | "divisions" | "div_gap" | "accent_every"
        | "accent_from" | "pitch_x" | "pitch_y" | "columns" | "rows" | "radius" | "closed"
        | "recess" | "upright" | "track_shape" | "spine" | "mark_shape" | "length_at"
        | "marks_on" | "flip" | "offset" | "backing_gap" | "backing_radius" | "digit_width"
        | "pad" | "segment_gap" | "slant" | "border_gap" | "group" | "group_gap" | "smooth"
        | "dash" | "dash_gap" | "major_width" | "symbol_scale" => "Shape",
        "background" | "color" | "fill" | "fill_to" | "track" | "cursor" | "hub_color"
        | "cap_color" | "major_color" | "ghost" | "from" | "to" | "glow" | "off" | "mask"
        | "accent" | "accent_track" | "stroke" | "color_to" | "fade_to" | "selected"
        | "editing" | "light" | "dark" | "edge" | "recess_color" | "bulb" | "grain" | "sheen"
        | "drum" | "decimal_color" | "decimal_drum" | "shade" | "label_color" | "border"
        | "ghosts" | "backing" | "strength" | "fade" | "blur" | "tint" => "Appearance",
        "warn" | "warn_stroke" | "warn_fill" | "danger" | "danger_stroke" | "danger_fill" => {
            "Thresholds"
        }
        _ => "Content",
    }
}

/// A displayed choice; serialisation still uses the original word.
pub(crate) fn choice(word: &str) -> &str {
    if let Some(found) = super::lamp::choice(word).or_else(|| super::shine::choice(word)) {
        return found;
    }
    match word {
        "center" => "Centre",
        "left" => "Left",
        "right" => "Right",
        "top" => "Top",
        "middle" => "Middle",
        "bottom" => "Bottom",
        "horizontal" => "Horizontal",
        "vertical" => "Vertical",
        "lit" => "Match the lit cell",
        "envelope" => "Full cell profile",
        "box" => "Full rectangle",
        "bar" => "Bar",
        "all" => "All",
        "one" => "Single cell",
        "cut" => "Cut to the bar's edge",
        "square" => "Square",
        "round" => "Round",
        "side" => "Its shorter side",
        "readings" => "The value's own place",
        "cells" => "The cell that lights",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_units_match_the_kind_instead_of_looking_like_pixels() {
        let source = r#"{"width":10,"height":10,"root":{"type":"segbar","rect":[0,0,10,10]}}"#;
        let tree = copilot::scene::build(&copilot::scene::parse(source).unwrap()).unwrap();
        let node = tree.get(copilot::widget::ROOT).unwrap().children[0];
        let kind = &tree.get(node).unwrap().kind;
        assert_eq!(field(kind, "cursor_size").2, " cells");
        assert!(field(kind, "divisions").1.contains("other axis"));
    }
}
