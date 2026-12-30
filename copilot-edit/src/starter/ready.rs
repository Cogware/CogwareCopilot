// SPDX-License-Identifier: GPL-3.0-only
//! Ready-made pieces: a whole round gauge, and the two sorts of symbol
//! lamp. Each is ordinary widgets, already lined up with one another, to be
//! restyled rather than assembled.

/// The ready-made pieces, as the kinds the add menu offers.
pub(crate) const KINDS: &[&str] = &[
    "gauge:round",
    "bar:scale",
    "bar:curved",
    "lamp:symbol",
    "lamp:backlit",
    "lamp:legend",
    "lamp:shape",
    "lamp:wash",
    "label:glowing",
    "plate:ruled",
    "group:leaning",
    "shine:shelf",
    "shine:glass",
];

/// Stands in a piece's text for the name of its bar, which the ruler beside
/// it follows: each piece added needs a name no other bar has.
pub(crate) const BAR_NAME: &str = "@bar";

/// The scene text of a ready-made piece, or `None` for any other kind.
pub(crate) fn widget(kind: &str) -> Option<String> {
    Some(match kind {
        "gauge:round" => ROUND.to_string(),
        "bar:scale" => SCALED.to_string(),
        "bar:curved" => CURVED.to_string(),
        "lamp:symbol" => {
            r##"{ "type": "led", "rect": [8, 8, 40, 40], "symbol": "warning", "color": "#ffb000", "level": 1.0, "glow": 0.12 }"##.to_string()
        }
        "lamp:backlit" => {
            r##"{ "type": "led", "rect": [8, 8, 56, 36], "symbol": "high_beam", "mask": "#000000", "color": "#34c759", "off": "#0b2411", "level": 1.0 }"##.to_string()
        }
        "lamp:legend" => {
            r##"{ "type": "led", "rect": [8, 8, 72, 18], "legend": "BRAKE", "mask": "#140a04", "color": "#ff3b30", "off": "#3a1210", "level": 1.0, "radius": 2 }"##.to_string()
        }
        "lamp:shape" => {
            r##"{ "type": "led", "rect": [8, 8, 56, 40], "color": "#34c759", "off": "#12301a", "level": 1.0, "border": "#d8d8d8", "stroke": 1,
  "points": [[0, 0.5], [0.45, 0], [0.45, 0.28], [1, 0.28], [1, 0.72], [0.45, 0.72], [0.45, 1]] }"##.to_string()
        }
        "lamp:wash" => {
            r##"{ "type": "led", "rect": [8, 8, 48, 32], "symbol": "turn_left", "color": "#34c759", "off": "#0c2412", "level": 1.0, "haze": 3, "spill": 30, "spill_strength": 0.35 }"##.to_string()
        }
        "label:glowing" => {
            r##"{ "type": "label", "rect": [8, 8, 96, 20], "text": "TRIP", "scale": 2, "color": "#e6fff0", "align": "center", "valign": "middle", "haze": 5, "haze_strength": 0.9, "haze_core": 0.7, "haze_color": "#00ff44" }"##.to_string()
        }
        "plate:ruled" => PLATE.to_string(),
        "group:leaning" => LEANING.to_string(),
        "shine:shelf" => {
            r##"{ "type": "reflection", "rect": [8, 8, 160, 40], "style": "mirror", "side": "above", "strength": 0.35, "fade": 1 }"##.to_string()
        }
        "shine:glass" => {
            r##"{ "type": "reflection", "rect": [8, 8, 160, 80], "style": "double", "offset_x": -2, "offset_y": -7, "strength": 0.4 }"##.to_string()
        }
        _ => return None,
    })
}

/// A plate with sloping shoulders that cuts the ruling inside it to its own
/// outline, so the ruling is one widget laid out square.
const PLATE: &str = r##"{ "type": "polygon", "rect": [8, 8, 220, 140], "color": "#06120c", "radius": 6, "clip": true,
  "points": [[0.12, 0], [0.88, 0], [1, 0.3], [1, 1], [0, 1], [0, 0.3]], "children": [
  { "type": "grid", "rect": [0, 0, 220, 140], "pitch_x": 10, "pitch_y": 10, "width": 1, "color": "#1c5a36" } ] }"##;

/// A bar gauge laid out upright in a box that leans all of it at once. The
/// box is wider than the gauge by the room the lean takes.
const LEANING: &str = r##"{ "type": "panel", "rect": [8, 8, 150, 180], "background": "#00000000", "lean": 10, "lean_contents": true, "children": [
  { "type": "frame", "rect": [0, 0, 112, 180], "color": "#34c759", "width": 1, "radius": 4 },
  { "type": "segbar", "rect": [12, 12, 30, 156], "name": "@bar", "vertical": true, "segments": 14, "gap": 2,
    "value": 0.6, "fill": "#e8ffe8", "track": "#1c5a36" },
  { "type": "ruler", "rect": [42, 6, 66, 168], "follows": "@bar", "offset": 3, "spine": true,
    "ticks": 5, "major_every": 2, "length": 5, "width": 1, "color": "#34c759", "major_color": "#34c759",
    "label_gap": 4, "label_color": "#34c759",
    "marks": [ { "at": 0, "text": "E" }, { "at": 0.5, "text": "1/2" }, { "at": 1, "text": "F" } ] } ] }"##;

/// A dial in a bright rim set in a dark one, with a numbered scale, a pointer and a caption.
/// Every ring shares the panel's centre, which is what lining one up by
/// hand keeps getting a pixel wrong.
const ROUND: &str = r##"{ "type": "panel", "rect": [8, 8, 240, 240], "background": "#00000000", "children": [
  { "type": "bezel", "rect": [0, 0, 240, 240], "thickness": 6, "light": "#3c3c3c", "dark": "#080808" },
  { "type": "bezel", "rect": [5, 5, 230, 230], "thickness": 5, "light": "#ffffff", "dark": "#5a5a5a" },
  { "type": "dial", "rect": [10, 10, 220, 220], "color": "#1b1b1b", "edge": "#0c0c0c", "recess": 10 },
  { "type": "scale", "rect": [22, 22, 196, 196], "start": -135, "end": 135, "ticks": 41, "major_every": 5,
    "length": 9, "width": 2, "color": "#a8a8a8", "major_color": "#f2f2f2",
    "label_scale": 1, "label_from": 0, "label_to": 8, "label_inset": 8, "label_color": "#f2f2f2" },
  { "type": "label", "rect": [70, 164, 100, 16], "text": "x1000 RPM", "color": "#d8d8d8", "align": "center", "valign": "middle" },
  { "type": "needle", "rect": [22, 22, 196, 196], "start": -135, "end": 135, "value": 0.3,
    "shape": "taper", "width": 6, "tip": 2, "tail": 16, "color": "#e8402a",
    "hub": 13, "hub_color": "#0e0e0e", "cap": 5, "cap_color": "#2a2a2a" } ] }"##;

/// A bank with a numbered scale beside it. The ruler names the bank, so its
/// marks are the bank's own scale and move, bend and renumber with it.
const SCALED: &str = r##"{ "type": "panel", "rect": [8, 8, 96, 200], "background": "#00000000", "children": [
  { "type": "segbar", "rect": [8, 10, 28, 180], "name": "@bar", "vertical": true, "segments": 20, "gap": 2,
    "value": 0.6, "fill": "#34c759", "track": "#12301a" },
  { "type": "ruler", "rect": [0, 0, 96, 200], "follows": "@bar", "offset": 4,
    "ticks": 11, "major_every": 5, "length": 6, "width": 1, "color": "#8a8a8a", "major_color": "#f2f2f2",
    "label_scale": 1, "label_from": 0, "label_to": 100, "label_gap": 4, "label_color": "#f2f2f2" } ] }"##;

/// A bank whose two sides follow curves, with marks standing on the outer
/// one. The curves are the bank's own, shaped from its properties.
const CURVED: &str = r##"{ "type": "panel", "rect": [8, 8, 200, 220], "background": "#00000000", "children": [
  { "type": "segbar", "rect": [50, 10, 130, 200], "name": "@bar", "vertical": true, "segments": 24, "gap": 2,
    "value": 0.6, "fill": "#34c759", "track": "#12301a",
    "edge_near": [[0.7, 0], [0.42, 0.33], [0.18, 0.66], [0, 1]],
    "edge_far": [[1, 0], [0.74, 0.33], [0.52, 0.66], [0.36, 1]] },
  { "type": "ruler", "rect": [0, 0, 200, 220], "follows": "@bar", "flip": true, "offset": 4,
    "ticks": 9, "major_every": 2, "length": 8, "width": 2, "color": "#34c759", "major_color": "#34c759",
    "label_scale": 1, "label_from": 0, "label_to": 80, "label_gap": 4, "label_color": "#f2f2f2" } ] }"##;

/// What the add menu calls a ready-made piece.
pub(crate) fn title(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "gauge:round" => "Round gauge",
        "bar:scale" => "Bar with a numbered scale",
        "bar:curved" => "Curved bar with marks",
        "lamp:symbol" => "Warning symbol",
        "lamp:backlit" => "Backlit symbol",
        "lamp:legend" => "Lamp with a legend",
        "lamp:shape" => "Lamp in its own shape",
        "lamp:wash" => "Lamp that lights its surround",
        "label:glowing" => "Fluorescent lettering",
        "plate:ruled" => "Ruled plate that clips",
        "group:leaning" => "Leaning bar gauge",
        "shine:shelf" => "Glossy shelf reflection",
        "shine:glass" => "Thick glass reflection",
        _ => return None,
    })
}

/// What the add menu says a ready-made piece is for.
pub(crate) fn hint(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "gauge:round" => {
            "A whole dial: rim, face, numbered scale, pointer and caption, already centred on one another. Select the pointer to choose what it shows; drag a corner of the gauge with Alt held to resize all of it."
        }
        "bar:scale" => {
            "A bank of cells with ticks and numbers beside it. The ruler follows the bank, so its marks stay on the bank's own scale: give the bank a data source and the numbers become its range."
        }
        "bar:curved" => {
            "A bank whose sides follow curves, with marks standing on its outer edge. Select the bank and use Edit near edge and Edit far edge to reshape it; the marks follow."
        }
        "lamp:symbol" => {
            "A tell-tale whose symbol is what lights. Pick the symbol in its properties."
        }
        "lamp:backlit" => {
            "A tell-tale whose whole box lights, with the symbol dark on it, as an eighties digital dash has."
        }
        "lamp:legend" => {
            "A tell-tale that lights behind a word. Type the word as its Legend; pick a font and size beside it."
        }
        "lamp:shape" => {
            "A tell-tale cut to an outline of your own, with a printed border that stays when it is out. Edit outline in its properties reshapes it."
        }
        "lamp:wash" => {
            "A tell-tale with a wide wash of light round it that comes and goes with the lamp. Light spill, in Light and depth, sets how far and how strong."
        }
        "label:glowing" => {
            "Pale lettering with a pure-coloured glow gathered close round it, as a vacuum fluorescent display looks behind its glass. Haze colour and Haze core set the look."
        }
        "plate:ruled" => {
            "A shaped plate with ruled glass. Clip contents is on, so anything dropped inside it is cut to its outline; Edit outline reshapes the plate and the ruling follows."
        }
        "group:leaning" => {
            "A bar, its scale and its frame laid out upright in a box that leans them together. Change the box's Lean to tilt the whole gauge; turn Lean contents off to stand it up again."
        }
        "shine:shelf" => {
            "A shiny surface that mirrors whatever is above it, live. Select a widget first and the shelf goes under it. Strength, Fade and Softness set how polished it is."
        }
        "shine:glass" => {
            "Thick glass that shows a faint second image of whatever is behind it, live. Select a widget first and the glass goes over it. Move image sets how far off the second image is."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ready_made_piece_builds_and_is_named() {
        for kind in KINDS {
            let mut a = crate::tests::app(
                r#"{"width":2400,"height":900,"root":{"type":"panel","rect":[0,0,2400,900],"name":"root"}}"#,
                "root",
            );
            a.add_child(kind);
            assert!(a.preview.error.is_none(), "{kind}: {:?}", a.preview.error);
            assert!(a.selected.is_some(), "{kind} was not selected");
            assert!(title(kind).is_some() && hint(kind).is_some(), "{kind}");
        }
    }

    #[test]
    fn each_bar_added_with_a_scale_gets_a_name_of_its_own_for_its_ruler_to_follow() {
        let mut a = crate::tests::app(
            r#"{"width":480,"height":480,"root":{"type":"panel","rect":[0,0,480,480],"name":"root"}}"#,
            "root",
        );
        for _ in 0..2 {
            a.selected = a.doc_root();
            a.add_child("bar:scale");
            assert!(a.preview.error.is_none(), "{:?}", a.preview.error);
        }
        assert!(!a.text.contains(BAR_NAME), "{}", a.text);
        let tree = a.preview.tree.as_ref().unwrap();
        let followed: Vec<String> = (1..tree.len() as u32)
            .filter_map(|i| match &tree.get(copilot::widget::NodeId(i))?.kind {
                copilot::widget::Kind::Ruler(r) => r.follows.clone(),
                _ => None,
            })
            .collect();
        assert_eq!(followed, ["bar", "bar 2"]);
        for name in &followed {
            assert!(tree.find(name).is_some(), "no bar called {name}");
        }
    }

    #[test]
    fn a_gauge_added_to_a_large_scene_grows_whole() {
        let mut a = crate::tests::app(
            r#"{"width":2400,"height":900,"root":{"type":"panel","rect":[0,0,2400,900],"name":"root"}}"#,
            "root",
        );
        a.add_child("gauge:round");
        let tree = a.preview.tree.as_ref().unwrap();
        let gauge = tree.get(a.selected.unwrap()).unwrap();
        // Three times the bench size, and its rim still fills it.
        assert_eq!((gauge.rect.size.w, gauge.rect.size.h), (720, 720));
        let rim = tree.get(gauge.children[0]).unwrap();
        assert_eq!(rim.rect, copilot::Rect::new(0, 0, 720, 720));
        assert!(a.text.contains(r#""thickness": 18"#), "{}", a.text);
    }
}
