// SPDX-License-Identifier: GPL-3.0-only
//! Reading what a lamp carries besides a built-in symbol.

use alloc::string::ToString;
use alloc::vec::Vec;

use crate::widget::outline::{Outline, joined};
use crate::widget::symbol::{Print, Stroke};

use super::super::value::Value;
use super::BuildError;
use super::fields::{at_least, fraction, optional_colour, outline, pixels};

/// One outline's points, as fractions of the lamp's box.
type Points = Vec<(f32, f32)>;

/// The outlines and the lines a lamp's shape is made of.
type Pieces = (Vec<Points>, Vec<Stroke>);

/// Read a lamp's `legend`, `symbol_style`, `symbol_scale`, `stroke`, `border`, `border_gap`,
/// `points` and `radius`. Its `font` is settled once the scene's fonts are known.
pub(super) fn print(val: &Value) -> Result<Print, BuildError> {
    let legend = match val.get("legend") {
        None | Some(Value::Null) => "",
        Some(v) => v.as_str().ok_or(BuildError::BadField { field: "legend" })?,
    };
    let hollow = match val.get("symbol_style") {
        None | Some(Value::Null) => false,
        Some(v) => match v.as_str() {
            Some("solid") => false,
            Some("outline") => true,
            _ => {
                return Err(BuildError::BadField {
                    field: "symbol_style",
                });
            }
        },
    };
    let stroke = pixels(val, "stroke", 1, 3)?;
    let (shape, parts, strokes) = match several(val, stroke)? {
        // Corners are cut where two edges of one outline meet, and the
        // joined path has corners that are not that.
        Some((parts, strokes)) => (
            Outline {
                points: joined(&parts),
                ..Outline::default()
            },
            parts.iter().map(Vec::len).collect(),
            strokes,
        ),
        // One or two points enclose nothing, and a lamp is always something.
        None => (outline(val, 0, true)?, Vec::new(), Vec::new()),
    };
    let field = "scale";
    Ok(Print {
        legend: legend.to_string(),
        font: 0,
        scale: u8::try_from(at_least(val, field, 1, 1)?)
            .map_err(|_| BuildError::BadField { field })?,
        hollow,
        symbol_scale: fraction(val, "symbol_scale", 1.0)?,
        stroke,
        border: optional_colour(val, "border")?,
        gap: pixels(val, "border_gap", 0, 0)?,
        shape,
        parts,
        strokes,
    })
}

/// The most lines and outlines together one lamp's shape is made of.
const MOST_PIECES: usize = 256;

/// Read `points` written as a list of pieces, or `None` when it is one
/// outline or absent. A piece is an outline, given as its points, or a line
/// given as `{"line": points, "width": pixels}`, as wide as `usual` when it
/// does not say.
fn several(val: &Value, usual: u32) -> Result<Option<Pieces>, BuildError> {
    let bad = BuildError::BadField { field: "points" };
    let Some(list) = val.get("points").and_then(Value::as_array) else {
        return Ok(None);
    };
    // A point is two numbers, and an outline's first entry is a point.
    let piece = |v: &Value| {
        v.get("line").is_some()
            || matches!(v.as_array(), Some([first, ..]) if first.as_array().is_some())
    };
    if !list.first().is_some_and(piece) {
        return Ok(None);
    }
    if list.len() > MOST_PIECES {
        return Err(bad);
    }
    let points = |list: &Value, least: usize| {
        let mut points = Vec::new();
        for pair in list.as_array().ok_or(bad.clone())? {
            let xy = match pair.as_array() {
                Some([x, y]) => x.as_f64().zip(y.as_f64()),
                _ => None,
            };
            let (x, y) = xy.ok_or(bad.clone())?;
            points.push((x as f32, y as f32));
        }
        // An outline has to enclose something, and a line to go somewhere.
        if points.len() < least {
            return Err(bad.clone());
        }
        Ok(points)
    };
    let (mut parts, mut strokes) = (Vec::new(), Vec::new());
    for entry in list {
        match entry.get("line") {
            Some(line) => strokes.push(Stroke {
                points: points(line, 2)?,
                width: pixels(entry, "width", 1, usual)?,
            }),
            None => parts.push(points(entry, 3)?),
        }
    }
    Ok(Some((parts, strokes)))
}
