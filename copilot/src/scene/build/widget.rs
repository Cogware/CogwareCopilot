// SPDX-License-Identifier: GPL-3.0-only
//! Reading one widget out of its scene object: the fields every node has, and
//! the ones its `type` adds.

use alloc::string::ToString;
use alloc::vec::Vec;

use crate::Rect;
use crate::input::Axis;
use crate::widget::{Align, Kind, Lights, NeedleShape, Newest, Node, Symbol, TrackShape, VAlign};

use super::super::value::Value;
use super::BuildError;
use super::fields::{
    CAUTION, DANGER, MAX_EXTENT, NO_BAND, accent, at_least, colour, count, degrees, flag, fraction,
    fractions, keyword, optional_colour, outline, pairs, pixels, points, string, unbounded,
    unsigned, zones,
};

/// The most digits a dial's numbers print after the point: as many as an
/// `f32` can hold at all.
const MAX_DECIMALS: u8 = 9;

/// A dial sweeps from seven o'clock to five unless it says otherwise, which
/// is what most gauges look like.
const SWEEP_START: i32 = 225;
/// Where that default sweep ends.
const SWEEP_END: i32 = 495;

/// Read the fields common to every node, without touching its children.
///
/// `default_antialias` is what the node draws with if it names no setting of
/// its own.
pub(super) fn node(val: &Value, default_antialias: Option<bool>) -> Result<Node, BuildError> {
    let type_str = val
        .get("type")
        .and_then(Value::as_str)
        .ok_or(BuildError::Missing { field: "type" })?;
    let rect = rect(val)?;
    let name = match val.get("name") {
        Some(v) => Some(
            v.as_str()
                .ok_or(BuildError::BadField { field: "name" })?
                .to_string(),
        ),
        None => None,
    };
    let visible = flag(val, "visible", true)?;
    let antialias = match val.get("antialias") {
        Some(v) => Some(
            v.as_bool()
                .ok_or(BuildError::BadField { field: "antialias" })?,
        ),
        None => default_antialias,
    };
    let max = i64::from(crate::render::lean::MAX_LEAN);
    let lean = match val.get("lean") {
        None | Some(Value::Null) => 0,
        Some(v) => v
            .as_i64()
            .filter(|d| (-max..=max).contains(d))
            .ok_or(BuildError::BadField { field: "lean" })? as i8,
    };

    Ok(Node {
        rect,
        kind: kind(type_str, val)?,
        visible,
        antialias,
        lean,
        name,
        children: Vec::new(),
        parent: None,
    })
}

fn rect(val: &Value) -> Result<Rect, BuildError> {
    let field = "rect";
    let arr = val
        .get(field)
        .and_then(Value::as_array)
        .ok_or(BuildError::Missing { field })?;
    let [x, y, w, h] = arr else {
        return Err(BuildError::BadField { field });
    };
    let bad = BuildError::BadField { field };
    let within = |v: &Value, lowest: i64| match v.as_i64() {
        Some(n) if (lowest..=MAX_EXTENT).contains(&n) => Ok(n),
        _ => Err(bad.clone()),
    };
    Ok(Rect::new(
        within(x, -MAX_EXTENT)? as i32,
        within(y, -MAX_EXTENT)? as i32,
        within(w, 0)? as u32,
        within(h, 0)? as u32,
    ))
}

/// Read a text widget's `scale`, which is never less than one.
/// The longest a page may take to slide in: past this a driver is waiting
/// for the screen, not watching it.
const MAX_SLIDE_MS: u32 = 2_000;

fn scale(val: &Value) -> Result<u8, BuildError> {
    let field = "scale";
    u8::try_from(at_least(val, field, 1, 1)?).map_err(|_| BuildError::BadField { field })
}

/// Read `align`. A name it does not know is refused rather than defaulted: a
/// label that quietly stayed left would be blamed on the renderer.
fn align(val: &Value) -> Result<Align, BuildError> {
    let parse = |name: &str| match name {
        "left" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" => Some(Align::Right),
        _ => None,
    };
    keyword(val, "align", parse, Align::Left)
}

fn valign(val: &Value) -> Result<VAlign, BuildError> {
    let parse = |name: &str| match name {
        "top" => Some(VAlign::Top),
        "middle" => Some(VAlign::Middle),
        "bottom" => Some(VAlign::Bottom),
        _ => None,
    };
    keyword(val, "valign", parse, VAlign::Top)
}

/// Read a required index into one of the scene's asset tables.
fn index(val: &Value, field: &'static str) -> Result<u32, BuildError> {
    let n = val
        .get(field)
        .and_then(Value::as_i64)
        .ok_or(BuildError::Missing { field })?;
    u32::try_from(n).map_err(|_| BuildError::BadField { field })
}

/// Read a lamp's `symbol`. `"none"` is no symbol, so a picker has a word for
/// taking one off again.
fn symbol(val: &Value) -> Result<Option<Symbol>, BuildError> {
    let field = "symbol";
    match val.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_str() {
            Some("none") => Ok(None),
            Some(name) => Symbol::parse(name)
                .map(Some)
                .ok_or(BuildError::BadField { field }),
            None => Err(BuildError::BadField { field }),
        },
    }
}

/// Read the fields the widget's `type` adds.
fn kind(type_str: &str, val: &Value) -> Result<Kind, BuildError> {
    Ok(match type_str {
        // A panel given a shape is a `roundrect` under its plain name, so
        // the square one keeps its single span per row.
        "panel" if val.get("radius").is_some() || val.get("points").is_some() => Kind::RoundRect {
            background: colour(val, "background", "#00000000")?,
            outline: outline(val, 0, true)?,
        },
        "panel" => Kind::Panel {
            background: colour(val, "background", "#00000000")?,
        },
        "pager" => Kind::Pager {
            // Out of range is settled once the children are in, which is
            // where their count is known.
            page: count(val, "page", 0)?,
            axis: keyword(val, "axis", Axis::parse, Axis::Horizontal)?,
            wrap: flag(val, "wrap", false)?,
            swipe: flag(val, "swipe", true)?,
            slide: count(val, "slide", 0)?.min(MAX_SLIDE_MS),
        },
        "menu" => Kind::Menu {
            menu: string(val, "menu")?,
            color: colour(val, "color", "#b0b8c0ff")?,
            selected: colour(val, "selected", "#ffffffff")?,
            editing: colour(val, "editing", "#ffb000ff")?,
            scale: scale(val)?,
            row: pixels(val, "row", 0, 0)?,
            steppers: flag(val, "steppers", false)?,
        },
        "frame" => Kind::Frame {
            color: colour(val, "color", "#ffffffff")?,
            width: pixels(val, "width", 1, 1)?,
            radius: pixels(val, "radius", 0, 0)?,
        },
        "label" => Kind::Label {
            text: string(val, "text")?,
            color: colour(val, "color", "#ffffffff")?,
            scale: scale(val)?,
            align: align(val)?,
            valign: valign(val)?,
            // Resolved against the scene's own list once the node is in.
            font: 0,
        },
        "fps" => Kind::Fps {
            // No "text" is required, unlike a label: the first measurement
            // replaces whatever is here.
            text: val
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("--")
                .to_string(),
            color: colour(val, "color", "#ffffffff")?,
            scale: scale(val)?,
            align: align(val)?,
            valign: valign(val)?,
            suffix: val
                .get("suffix")
                .and_then(Value::as_str)
                .unwrap_or(" fps")
                .to_string(),
        },
        "image" => Kind::Image {
            image: index(val, "image")?,
        },
        "anim" => Kind::Anim {
            anim: index(val, "anim")?,
            frame: unsigned(val, "frame", 0)?,
            playing: flag(val, "playing", true)?,
            speed: unbounded(val, "speed", 1.0)?,
            elapsed_us: 0,
        },
        "arc" => Kind::Arc {
            start: degrees(val, "start", SWEEP_START)?,
            end: degrees(val, "end", SWEEP_END)?,
            value: fraction(val, "value", 0.0)?,
            thickness: pixels(val, "thickness", 1, 12)?,
            fill: colour(val, "fill", "#ffffffff")?,
            track: colour(val, "track", "#00000000")?,
            zones: zones(val)?,
            segments: count(val, "segments", 0)?,
            gap: pixels(val, "gap", 0, 2)?,
            cursor: optional_colour(val, "cursor")?,
            cursor_size: count(val, "cursor_size", 0)?,
            lights: keyword(val, "lights", Lights::parse, Lights::Bar)?,
        },
        "needle" => needle(val)?,
        "scale" => Kind::Scale {
            start: degrees(val, "start", SWEEP_START)?,
            end: degrees(val, "end", SWEEP_END)?,
            ticks: count(val, "ticks", 11)?,
            major_every: count(val, "major_every", 0)?,
            length: pixels(val, "length", 0, 8)?,
            width: pixels(val, "width", 0, 2)?,
            color: colour(val, "color", "#ffffffff")?,
            // The minor colour, so a scale with `major_every` set but no
            // palette still reads by the length difference alone.
            major_color: colour(val, "major_color", "#ffffffff")?,
            label_scale: u8::try_from(count(val, "label_scale", 0)?).map_err(|_| {
                BuildError::BadField {
                    field: "label_scale",
                }
            })?,
            label_from: unbounded(val, "label_from", 0.0)?,
            label_to: unbounded(val, "label_to", 1.0)?,
            label_inset: pixels(val, "label_inset", 0, 4)?,
            label_color: colour(val, "label_color", "#ffffffff")?,
            // More places than a reading has digits to fill is a typo.
            label_decimals: u8::try_from(count(val, "label_decimals", 0)?)
                .ok()
                .filter(|places| *places <= MAX_DECIMALS)
                .ok_or(BuildError::BadField {
                    field: "label_decimals",
                })?,
        },
        "polygon" => Kind::Polygon {
            // Kept even with too few points to draw, so the editor can go
            // on adding to them.
            outline: outline(val, 0, false)?,
            color: colour(val, "color", "#ffffffff")?,
            rim: super::drawn::rim(val)?,
        },
        "line" => {
            let color = colour(val, "color", "#ffffffff")?;
            Kind::Line {
                points: points(val)?,
                width: pixels(val, "width", 0, 2)?,
                color,
                // The near end's colour by default, which makes the flat
                // stroke a ramp from a colour to itself.
                color_to: optional_colour(val, "color_to")?.unwrap_or(color),
                closed: flag(val, "closed", false)?,
                pen: super::drawn::pen(val)?,
            }
        }
        "chart" => chart(val)?,
        "sevenseg" => super::readout::sevenseg(val)?,
        "bezel" => Kind::Bezel(super::mech::bezel(val)?),
        "dial" => Kind::Dial(super::mech::dial(val)?),
        "odometer" => Kind::Odometer(super::mech::drum(val)?),
        "metal" => Kind::Metal(super::mech::metal(val)?),
        "reflection" => {
            Kind::Reflection(alloc::boxed::Box::new(super::reflection::reflection(val)?))
        }
        "sweep" => Kind::Sweep(super::mech::sweep(val)?),
        "gradient" => Kind::Gradient {
            from: colour(val, "from", "#00000000")?,
            to: colour(val, "to", "#00000000")?,
            vertical: flag(val, "vertical", true)?,
        },
        "ruler" => Kind::Ruler(alloc::boxed::Box::new(super::ruler::ruler(val)?)),
        "segbar" => {
            let fill = colour(val, "fill", "#3fb950ff")?;
            Kind::SegBar {
                value: fraction(val, "value", 0.0)?,
                segments: count(val, "segments", 10)?,
                gap: pixels(val, "gap", 0, 2)?,
                fill,
                fill_to: optional_colour(val, "fill_to")?.unwrap_or(fill),
                track: colour(val, "track", "#12161cff")?,
                track_shape: keyword(val, "track_shape", TrackShape::parse, TrackShape::Lit)?,
                zones: zones(val)?,
                // Absent rather than defaulted to `fill`: on a ramped bank
                // the leading cell's own colour is not `fill`.
                cursor: optional_colour(val, "cursor")?,
                cursor_size: count(val, "cursor_size", 0)?,
                lights: keyword(val, "lights", Lights::parse, Lights::Bar)?,
                vertical: flag(val, "vertical", false)?,
                profile: fractions(val, "profile")?,
                height: fraction(val, "height", 1.0)?,
                divisions: count(val, "divisions", 0)?,
                div_gap: pixels(val, "div_gap", 0, 1)?,
                accent: accent(val)?,
                edges: alloc::boxed::Box::new(crate::widget::bank::Edges {
                    near: pairs(val, "edge_near")?,
                    far: pairs(val, "edge_far")?,
                }),
                columns: alloc::boxed::Box::new(super::bank::columns(val)?),
            }
        }
        "grid" => {
            let width = pixels(val, "width", 0, 1)?;
            let color = colour(val, "color", "#ffffff14")?;
            Kind::Grid {
                pitch_x: pixels(val, "pitch_x", 0, 0)?,
                pitch_y: pixels(val, "pitch_y", 0, 0)?,
                columns: count(val, "columns", 0)?,
                rows: count(val, "rows", 0)?,
                width,
                color,
                major: super::drawn::major(val, width, color)?,
            }
        }
        "led" => {
            let color = colour(val, "color", "#ffffffff")?;
            let level = fraction(val, "level", 0.0)?;
            // A default glow rather than zero: an unlit telltale that draws
            // nothing is indistinguishable from one the author forgot.
            let glow = fraction(val, "glow", 0.12)?;
            Kind::Led {
                color,
                level,
                glow,
                // Resolved here so the renderer has one unlit colour to reach
                // for, whichever of the two spellings a scene used.
                off: optional_colour(val, "off")?
                    .unwrap_or_else(|| crate::widget::unlit(color, glow)),
                symbol: symbol(val)?,
                mask: optional_colour(val, "mask")?,
                print: alloc::boxed::Box::new(super::lamp::print(val)?),
            }
        }
        "roundrect" => Kind::RoundRect {
            background: colour(val, "background", "#00000000")?,
            outline: outline(val, 8, true)?,
        },
        "bar" => Kind::Bar {
            value: fraction(val, "value", 0.0)?,
            fill: colour(val, "fill", "#ffffffff")?,
            track: colour(val, "track", "#00000000")?,
            zones: zones(val)?,
            vertical: flag(val, "vertical", false)?,
        },
        _ => return Err(BuildError::UnknownType),
    })
}

fn chart(val: &Value) -> Result<Kind, BuildError> {
    let mut values = fractions(val, "values")?;
    let stroke = colour(val, "stroke", "#ffffffff")?;
    // No fill by default: a bare trace is the honest reading of "chart", and
    // an area nobody asked for hides what is behind it.
    let fill = colour(val, "fill", "#00000000")?;
    let history = count(val, "history", 0)?;
    // Room for the window and the sample that pushes the oldest out, taken
    // once here so that a reading arriving on a bare-metal target never
    // reallocates. A window too large to reserve is refused, not aborted on.
    if history > 0 {
        let room = usize::try_from(history)
            .ok()
            .and_then(|n| n.checked_add(1))
            .ok_or(BuildError::BadField { field: "history" })?;
        values
            .try_reserve(room)
            .map_err(|_| BuildError::BadField { field: "history" })?;
    }
    Ok(Kind::Chart {
        values,
        width: pixels(val, "width", 0, 2)?,
        stroke,
        fill,
        history,
        warn: unbounded(val, "warn", NO_BAND)?,
        warn_stroke: colour(val, "warn_stroke", CAUTION)?,
        // The bands leave the area alone unless told otherwise.
        warn_fill: optional_colour(val, "warn_fill")?.unwrap_or(fill),
        danger: unbounded(val, "danger", NO_BAND)?,
        danger_stroke: colour(val, "danger_stroke", DANGER)?,
        danger_fill: optional_colour(val, "danger_fill")?.unwrap_or(fill),
        fade_to: optional_colour(val, "fade_to")?,
        period_ms: count(val, "period_ms", 0)?,
        elapsed_us: 0,
        newest: keyword(val, "newest", Newest::parse, Newest::Right)?,
    })
}

/// Read a `needle`. The shape follows from what the scene gave it -- an
/// outline or a picture -- unless it says otherwise.
fn needle(val: &Value) -> Result<Kind, BuildError> {
    let color = colour(val, "color", "#ffffffff")?;
    let outline = points(val)?;
    let has_image = val.get("image").is_some_and(|v| !matches!(v, Value::Null));
    let implied = if has_image {
        NeedleShape::Image
    } else if outline.is_empty() {
        NeedleShape::Bar
    } else {
        NeedleShape::Points
    };
    let shape = keyword(val, "shape", NeedleShape::parse, implied)?;
    // Each of these names something the scene then has to supply.
    if shape == NeedleShape::Points && outline.len() < 3 {
        return Err(BuildError::BadField { field: "points" });
    }
    if shape == NeedleShape::Image && !has_image {
        return Err(BuildError::Missing { field: "image" });
    }
    Ok(Kind::Needle {
        start: degrees(val, "start", SWEEP_START)?,
        end: degrees(val, "end", SWEEP_END)?,
        value: fraction(val, "value", 0.0)?,
        width: pixels(val, "width", 0, 3)?,
        color,
        hub: pixels(val, "hub", 0, 5)?,
        shape,
        tip: pixels(val, "tip", 0, 0)?,
        tail: pixels(val, "tail", 0, 0)?,
        inset: pixels(val, "inset", 0, 0)?,
        length: pixels(val, "length", 0, 0)?,
        points: outline,
        image: if has_image { index(val, "image")? } else { 0 },
        pivot: pivot(val)?,
        hub_color: optional_colour(val, "hub_color")?.unwrap_or(color),
        cap: pixels(val, "cap", 0, 0)?,
        cap_color: colour(val, "cap_color", "#000000ff")?,
    })
}

/// Read a needle's `pivot`: two fractions of its picture, across and down.
fn pivot(val: &Value) -> Result<Option<(f32, f32)>, BuildError> {
    let bad = BuildError::BadField { field: "pivot" };
    let Some(v) = val.get("pivot").filter(|v| !matches!(v, Value::Null)) else {
        return Ok(None);
    };
    let Some([across, down]) = v.as_array() else {
        return Err(bad);
    };
    match (across.as_f64(), down.as_f64()) {
        (Some(across), Some(down))
            if (0.0..=1.0).contains(&across) && (0.0..=1.0).contains(&down) =>
        {
            Ok(Some((across as f32, down as f32)))
        }
        _ => Err(bad),
    }
}
