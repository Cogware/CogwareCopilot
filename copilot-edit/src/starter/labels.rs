// SPDX-License-Identifier: GPL-3.0-only
//! Display names stay separate from the stable scene-format vocabulary.

/// A readable widget name; unknown future types retain their original spelling.
pub(crate) fn widget_title(kind: &str) -> &str {
    if let Some(title) = super::phone::title(kind).or_else(|| super::ready::title(kind)) {
        return title;
    }
    match kind {
        "panel" => "Panel",
        "pager" => "Swipeable pages",
        "menu" => "Settings menu",
        "frame" => "Outline",
        "label" => "Text",
        "image" => "Image",
        "anim" => "Animated image",
        "bar" => "Bar",
        "segbar" => "Segmented bar",
        "led" => "Lamp",
        "roundrect" => "Rounded rectangle",
        "arc" => "Arc gauge",
        "needle" => "Gauge needle",
        "scale" => "Dial tick marks",
        "ruler" => "Straight tick marks",
        "line" => "Line",
        "chart" => "Chart",
        "sevenseg" => "Digital readout",
        "gradient" => "Colour gradient",
        "bezel" => "Metal bezel",
        "dial" => "Dial face",
        "odometer" => "Mechanical odometer",
        "metal" => "Brushed metal",
        "sweep" => "Path bar",
        "polygon" => "Shape",
        "grid" => "Grid lines",
        "fps" => "Frame-rate readout",
        "reflection" => "Reflection",
        _ => kind,
    }
}

/// Explain the purpose of a widget without requiring scene-format knowledge.
pub(crate) fn widget_hint(kind: &str) -> &str {
    if let Some(hint) = super::phone::hint(kind).or_else(|| super::ready::hint(kind)) {
        return hint;
    }
    match kind {
        "panel" => "Group widgets and optionally paint a background behind them.",
        "pager" => "Hold several pages and show one at a time, with swipes or touch buttons.",
        "menu" => "Display a settings menu defined in the rig.",
        "frame" => "Draw the outline of a rectangle, square or rounded.",
        "label" => "Show fixed text or a formatted gauge reading.",
        "image" => "Display a QOI image loaded by the scene.",
        "anim" => "Play a GIF animation loaded by the scene.",
        "bar" => "Show a reading as a continuous horizontal or vertical fill.",
        "segbar" => "Show a reading using separate illuminated cells.",
        "led" => "Show an indicator's on/off state, with an optional dim unlit colour.",
        "roundrect" => "Draw a background panel with rounded corners.",
        "arc" => "Show a reading as a filled or segmented ring.",
        "needle" => "Show a reading as a rotating pointer.",
        "scale" => "Place tick marks around a dial.",
        "ruler" => "Place tick marks along a straight edge.",
        "line" => "Draw a line whose points you can edit on the canvas.",
        "chart" => "Draw a series of values or a live gauge history.",
        "sevenseg" => "Show digits using the segments of a digital display.",
        "gradient" => "Fill an area with a blend between two colours.",
        "bezel" => "Draw a shaded metal ring round a dial.",
        "dial" => "Draw a round face shaded to its edge, with the rim's shadow.",
        "odometer" => "Show a number on rolling, shaded counter wheels.",
        "metal" => "Fill a box or an outline you can edit with brushed metal.",
        "sweep" => "Show a reading as cells along a path you can edit.",
        "polygon" => "Draw a filled shape whose corner points you can edit.",
        "grid" => "Draw evenly spaced horizontal and vertical lines.",
        "reflection" => "Throw back what is beside it, as a shiny surface does.",
        "fps" => "Show the renderer's measured frame rate.",
        _ => "Edit this widget's properties or its scene source.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_add_menu_entry_has_a_human_name_and_an_explanation() {
        let presets = crate::starter::phone::KINDS;
        for kind in crate::menu::kinds().chain(presets.iter().copied()) {
            assert_ne!(widget_title(kind), kind, "{kind}");
            assert!(!widget_hint(kind).is_empty(), "{kind}");
            let source = format!(
                "{{\"width\":320,\"height\":200,\"root\":{}}}",
                crate::starter::starter_widget(kind),
            );
            let document = copilot::scene::parse(&source).expect("template parses");
            copilot::scene::build_scene(&document).expect("template builds");
        }
    }
}
