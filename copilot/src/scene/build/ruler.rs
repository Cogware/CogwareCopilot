// SPDX-License-Identifier: GPL-3.0-only
//! Reading a `ruler`, and tying one to the bar it graduates.
//!
//! The tie is made once every widget is in the tree, because a ruler may
//! name a bar written after it, and it copies what it needs: a scene is
//! rebuilt when it is edited, so the copy cannot go stale on the desk.

use alloc::string::ToString;
use alloc::vec::Vec;

use crate::asset::Scene;
use crate::color::parse_hex;
use crate::scene::bind::{number, stops};
use crate::widget::ruler::{Mark, MarkShape, Ruler, TextSide, Track};
use crate::widget::sweep::Sweep;
use crate::widget::{BindTarget, Kind, NodeId};

use super::super::value::Value;
use super::BuildError;
use super::fields::{MAX_EXTENT, colour, count, flag, keyword, optional_colour, pixels};

/// The most digits a number prints after the point: as many as an `f32`
/// can hold at all.
const MAX_DECIMALS: u8 = 9;

/// Read a `ruler`. Its `font` and the bar it `follows` are settled later,
/// when the scene's fonts and its other widgets are known.
pub(super) fn ruler(val: &Value) -> Result<Ruler, BuildError> {
    let small = |field: &'static str, most: u8| {
        u8::try_from(count(val, field, 0)?)
            .ok()
            .filter(|n| *n <= most)
            .ok_or(BuildError::BadField { field })
    };
    let own = stops(val)?;
    let (from, to) = (number(val, "label_from")?, number(val, "label_to")?);
    // An end the scene left out is not a number yet: it is the bar's own
    // end if the ruler turns out to follow one.
    let stops = if !own.is_empty() {
        own
    } else if from.is_some() || to.is_some() {
        alloc::vec![
            (from.unwrap_or(f32::NAN), 0.0),
            (to.unwrap_or(f32::NAN), 1.0)
        ]
    } else {
        Vec::new()
    };
    let follows = match val.get("follows") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_str()
                .ok_or(BuildError::BadField { field: "follows" })?
                .to_string(),
        ),
    };
    let major_color = colour(val, "major_color", "#ffffffff")?;
    let at_middle = |name: &str| match name {
        "side" => Some(false),
        "middle" => Some(true),
        _ => None,
    };
    let on_cells = |name: &str| match name {
        "readings" => Some(false),
        "cells" => Some(true),
        _ => None,
    };
    Ok(Ruler {
        ticks: count(val, "ticks", 11)?,
        major_every: count(val, "major_every", 0)?,
        length: pixels(val, "length", 0, 8)?,
        width: pixels(val, "width", 0, 2)?,
        // One colour given for the major ticks is the ruler's colour.
        color: optional_colour(val, "color")?.unwrap_or(major_color),
        major_color,
        vertical: flag(val, "vertical", false)?,
        spine: flag(val, "spine", false)?,
        flip: flag(val, "flip", false)?,
        offset: pixels(val, "offset", 0, 0)?,
        shape: keyword(val, "mark_shape", MarkShape::parse, MarkShape::Cut)?,
        length_at_middle: keyword(val, "length_at", at_middle, false)?,
        on_cells: keyword(val, "marks_on", on_cells, false)?,
        marks: marks(val)?,
        label_scale: small("label_scale", u8::MAX)?,
        label_decimals: small("label_decimals", MAX_DECIMALS)?,
        label_gap: pixels(val, "label_gap", 0, 4)?,
        label_color: colour(val, "label_color", "#ffffffff")?,
        text_side: keyword(val, "text_side", TextSide::parse, TextSide::End)?,
        text_shift: shift(val, "text_shift")?.unwrap_or((0, 0)),
        font: 0,
        stops,
        follows,
        track: None,
    })
}

/// Read a `text_shift`: two whole numbers of pixels, along the scale and
/// outwards from it, or `None` when `val` has none.
fn shift(val: &Value, field: &'static str) -> Result<Option<(i32, i32)>, BuildError> {
    let bad = BuildError::BadField { field };
    let pixels = |v: &Value| {
        v.as_i64()
            .filter(|n| (-MAX_EXTENT..=MAX_EXTENT).contains(n))
            .map(|n| n as i32)
    };
    match val.get("text_shift") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_array() {
            Some([along, out]) => Ok(Some((
                pixels(along).ok_or(bad.clone())?,
                pixels(out).ok_or(bad)?,
            ))),
            _ => Err(bad),
        },
    }
}

/// Read a ruler's `marks`: each a value `at`, with a `text`, a `color`, a
/// `length` and a place and colour for its text if it has them.
fn marks(val: &Value) -> Result<Vec<Mark>, BuildError> {
    let field = "marks";
    let bad = BuildError::BadField { field };
    let Some(list) = val.get(field).filter(|v| !matches!(v, Value::Null)) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for entry in list.as_array().ok_or(bad.clone())? {
        let value = entry
            .get("at")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .ok_or(bad.clone())? as f32;
        let text = match entry.get("text") {
            None | Some(Value::Null) => "",
            Some(v) => v.as_str().ok_or(bad.clone())?,
        };
        let own_colour = |key: &str| match entry.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v
                .as_str()
                .and_then(parse_hex)
                .map(Some)
                .ok_or(BuildError::BadColor { field }),
        };
        let text_side = match entry.get("text_side") {
            None | Some(Value::Null) => None,
            Some(v) => Some(v.as_str().and_then(TextSide::parse).ok_or(bad.clone())?),
        };
        let length = match entry.get("length") {
            None | Some(Value::Null) => None,
            Some(v) => Some(
                v.as_i64()
                    .filter(|n| (0..=MAX_EXTENT).contains(n))
                    .ok_or(bad.clone())? as u32,
            ),
        };
        out.push(Mark {
            value,
            text: text.to_string(),
            color: own_colour("color")?,
            length,
            text_color: own_colour("text_color")?,
            text_side,
            text_shift: shift(entry, field)?,
        });
    }
    Ok(out)
}

/// Fill in the ends a ruler's own scale left out: from `bar`, the ends of
/// the scale it follows, or else from 0 to 1. The two are never left equal,
/// which would be a scale with no length.
fn settle(stops: &mut [(f32, f32)], bar: Option<(f32, f32)>) {
    let [first, last] = stops else { return };
    let (lo, hi) = bar.unwrap_or((0.0, 1.0));
    if first.0.is_nan() {
        first.0 = lo;
    }
    if last.0.is_nan() {
        last.0 = if hi > first.0 { hi } else { first.0 + 1.0 };
    }
    if last.0 == first.0 {
        last.0 += 1.0;
    }
}

/// Give every ruler that `follows` a bar that bar's box, its edges or its
/// path and, unless the ruler states its own, its scale. A name that is not a bar in the
/// scene stops it building.
pub(super) fn follow(scene: &mut Scene) -> Result<(), BuildError> {
    let bad = BuildError::BadField { field: "follows" };
    for index in 0..scene.tree.len() {
        let id = NodeId(index as u32);
        let Some(Kind::Ruler(ruler)) = scene.tree.get(id).map(|n| &n.kind) else {
            continue;
        };
        let mut ruler = (**ruler).clone();
        let Some(name) = ruler.follows.as_deref() else {
            settle(&mut ruler.stops, None);
            scene
                .tree
                .set_kind(id, Kind::Ruler(alloc::boxed::Box::new(ruler)));
            continue;
        };
        let bar = scene.tree.find(name).ok_or(bad.clone())?;
        let mut groups = (0, 0);
        let (vertical, edges, path, cells) = match scene.tree.get(bar).map(|n| &n.kind) {
            Some(Kind::SegBar {
                vertical,
                edges,
                segments,
                gap,
                columns,
                ..
            }) => {
                groups = (columns.group, columns.group_gap);
                let cells = (*segments).min(crate::widget::MAX_SEGMENTS);
                (*vertical, (**edges).clone(), None, (cells, *gap))
            }
            Some(Kind::Bar { vertical, .. }) => (*vertical, Default::default(), None, (0, 0)),
            // Its bands and its accent are the bar's business: the ruler
            // reads only where the path runs.
            Some(Kind::Sweep(look)) => {
                let path = Sweep {
                    zones: Vec::new(),
                    accent: None,
                    ..look.clone()
                };
                let cells = (look.cells().0, look.gap);
                (false, Default::default(), Some(path), cells)
            }
            _ => return Err(bad),
        };
        let (Some(own), Some(theirs)) =
            (scene.tree.absolute_rect(id), scene.tree.absolute_rect(bar))
        else {
            return Err(bad);
        };
        ruler.track = Some(Track {
            rect: theirs.translate(-own.left(), -own.top()),
            vertical,
            edges,
            path,
            cells,
            groups,
        });
        let bound = scene
            .bindings
            .iter()
            .find(|b| b.node == bar && b.target == BindTarget::Reading && b.switch.is_none());
        match bound {
            Some(bound) if ruler.stops.is_empty() && !bound.stops.is_empty() => {
                ruler.stops = bound.stops.clone();
            }
            Some(bound) if ruler.stops.is_empty() && bound.max != bound.min => {
                ruler.stops = alloc::vec![(bound.min, 0.0), (bound.max, 1.0)];
            }
            Some(bound) => settle(&mut ruler.stops, Some((bound.min, bound.max))),
            None => settle(&mut ruler.stops, None),
        }
        scene
            .tree
            .set_kind(id, Kind::Ruler(alloc::boxed::Box::new(ruler)));
    }
    Ok(())
}
