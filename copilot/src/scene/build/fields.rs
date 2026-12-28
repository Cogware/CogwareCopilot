// SPDX-License-Identifier: GPL-3.0-only
//! Reading one typed field out of a scene object.
//!
//! Every reader names the field in the error it returns, and none of them
//! casts with `as`: a number outside its type is refused, because a wrapped
//! one lands a widget somewhere it was never asked to be.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::Color;
use crate::color::parse_hex;
use crate::widget::outline::{Corner, Outline};
use crate::widget::{Accent, Zone};

use super::super::value::Value;
use super::BuildError;

/// The colour a caution band takes when the scene does not name one.
pub(super) const CAUTION: &str = "#d29922ff";
/// The colour a danger band takes when the scene does not name one.
pub(super) const DANGER: &str = "#f85149ff";

/// A threshold that sits above the top of the scale, and so switches its band
/// off: the default, so a gauge that never asked for a redline gets none.
pub(super) const NO_BAND: f32 = 2.0;

/// The largest coordinate or pixel size a scene may name. No panel is a
/// quarter this size, and it keeps every product the rasteriser forms from a
/// coordinate and a fixed-point fraction inside an `i32`.
pub(super) const MAX_EXTENT: i64 = 16_384;

/// The widest sweep angle a scene may name, either way: ten full turns.
const MAX_DEGREES: i64 = 3_600;

/// Read a required string field.
pub(super) fn string(val: &Value, field: &'static str) -> Result<String, BuildError> {
    val.get(field)
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or(BuildError::Missing { field })
}

/// Read an optional colour field.
pub(super) fn optional_colour(
    val: &Value,
    field: &'static str,
) -> Result<Option<Color>, BuildError> {
    val.get(field)
        .map(|v| {
            let s = v.as_str().ok_or(BuildError::BadField { field })?;
            parse_hex(s).ok_or(BuildError::BadColor { field })
        })
        .transpose()
}

/// Read an optional colour field, or parse `default` when it is absent.
pub(super) fn colour(val: &Value, field: &'static str, default: &str) -> Result<Color, BuildError> {
    match optional_colour(val, field)? {
        Some(color) => Ok(color),
        // The defaults are literals in this module's callers and are all
        // valid, so this only fails on a typo in the source.
        None => parse_hex(default).ok_or(BuildError::BadColor { field }),
    }
}

/// Read an optional name through `parse`, taking `default` when it is absent
/// or null.
pub(super) fn keyword<T>(
    val: &Value,
    field: &'static str,
    parse: impl Fn(&str) -> Option<T>,
    default: T,
) -> Result<T, BuildError> {
    match val.get(field) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_str()
            .and_then(parse)
            .ok_or(BuildError::BadField { field }),
    }
}

/// Read a flag, defaulting rather than rejecting a missing one.
pub(super) fn flag(val: &Value, field: &'static str, default: bool) -> Result<bool, BuildError> {
    match val.get(field) {
        Some(v) => v.as_bool().ok_or(BuildError::BadField { field }),
        None => Ok(default),
    }
}

/// Read a turn in whole degrees, up to a full turn either way; a missing
/// one is none.
pub(super) fn turn(val: &Value, field: &'static str) -> Result<i16, BuildError> {
    let turn = int(val, field, 0)?;
    if !(-360..=360).contains(&turn) {
        return Err(BuildError::BadField { field });
    }
    Ok(turn as i16)
}

/// Read an optional signed integer field.
pub(super) fn int(val: &Value, field: &'static str, default: i32) -> Result<i32, BuildError> {
    match val.get(field) {
        Some(v) => {
            let n = v.as_i64().ok_or(BuildError::BadField { field })?;
            i32::try_from(n).map_err(|_| BuildError::BadField { field })
        }
        None => Ok(default),
    }
}

/// Read an optional unsigned integer field, refusing a negative.
pub(super) fn unsigned(val: &Value, field: &'static str, default: u32) -> Result<u32, BuildError> {
    match val.get(field) {
        Some(v) => {
            let n = v.as_i64().ok_or(BuildError::BadField { field })?;
            u32::try_from(n).map_err(|_| BuildError::BadField { field })
        }
        None => Ok(default),
    }
}

/// Read an optional unsigned integer field, raising anything below `floor`
/// to it rather than refusing it.
pub(super) fn at_least(
    val: &Value,
    field: &'static str,
    floor: u32,
    default: u32,
) -> Result<u32, BuildError> {
    match val.get(field) {
        Some(v) => {
            let n = v.as_i64().ok_or(BuildError::BadField { field })?;
            u32::try_from(n.max(i64::from(floor))).map_err(|_| BuildError::BadField { field })
        }
        None => Ok(default),
    }
}

/// Read an optional pixel measurement, raising anything below `floor` to it
/// and refusing one past [`MAX_EXTENT`].
pub(super) fn pixels(
    val: &Value,
    field: &'static str,
    floor: u32,
    default: u32,
) -> Result<u32, BuildError> {
    let n = at_least(val, field, floor, default)?;
    if i64::from(n) > MAX_EXTENT {
        return Err(BuildError::BadField { field });
    }
    Ok(n)
}

/// Read an optional angle in whole degrees, refusing one past ten turns.
pub(super) fn degrees(val: &Value, field: &'static str, default: i32) -> Result<i32, BuildError> {
    let n = int(val, field, default)?;
    if i64::from(n).abs() > MAX_DEGREES {
        return Err(BuildError::BadField { field });
    }
    Ok(n)
}

/// Read an optional unsigned integer field, treating a negative as zero.
pub(super) fn count(val: &Value, field: &'static str, default: u32) -> Result<u32, BuildError> {
    at_least(val, field, 0, default)
}

fn clamp01(f: f32) -> f32 {
    if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) }
}

/// Read an optional 0.0..=1.0 field, clamping rather than rejecting.
pub(super) fn fraction(val: &Value, field: &'static str, default: f32) -> Result<f32, BuildError> {
    match val.get(field) {
        Some(v) => Ok(clamp01(
            v.as_f64().ok_or(BuildError::BadField { field })? as f32
        )),
        None => Ok(default),
    }
}

/// Read an optional number that is a fraction but may sit outside 0..=1.
pub(super) fn unbounded(val: &Value, field: &'static str, default: f32) -> Result<f32, BuildError> {
    match val.get(field) {
        Some(v) => {
            let f = v.as_f64().ok_or(BuildError::BadField { field })? as f32;
            Ok(if f.is_nan() { default } else { f })
        }
        None => Ok(default),
    }
}

/// Read an optional array of 0.0..=1.0 fractions, clamping each.
pub(super) fn fractions(val: &Value, field: &'static str) -> Result<Vec<f32>, BuildError> {
    let Some(v) = val.get(field) else {
        return Ok(Vec::new());
    };
    v.as_array()
        .ok_or(BuildError::BadField { field })?
        .iter()
        .map(|n| {
            n.as_f64()
                .map(|f| clamp01(f as f32))
                .ok_or(BuildError::BadField { field })
        })
        .collect()
}

/// Read a `points` array of `[x, y]` pairs. Absent is an empty shape.
pub(super) fn points(val: &Value) -> Result<Vec<(f32, f32)>, BuildError> {
    pairs(val, "points")
}

/// Read `field` as an array of `[x, y]` pairs. Absent is an empty one.
pub(super) fn pairs(val: &Value, field: &'static str) -> Result<Vec<(f32, f32)>, BuildError> {
    let bad = BuildError::BadField { field };
    let Some(v) = val.get(field) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for pair in v.as_array().ok_or(bad.clone())? {
        let Some([x, y]) = pair.as_array() else {
            return Err(bad);
        };
        let (Some(x), Some(y)) = (x.as_f64(), y.as_f64()) else {
            return Err(bad);
        };
        out.push((x as f32, y as f32));
    }
    Ok(out)
}

/// Read the outline of a filled piece: its `points`, whether it is
/// `smooth`, and the `radius` every
/// corner gets unless its point says otherwise.
///
/// A point is `[x, y]`, or `{"at": [x, y], "fillet": n}` or `"chamfer"` in
/// place of `"fillet"` for a corner cut its own way. No points at all is the
/// whole box. One or two enclose nothing, and are refused where `whole` says
/// the piece must always be something.
pub(super) fn outline(val: &Value, radius: u32, whole: bool) -> Result<Outline, BuildError> {
    let field = "points";
    let bad = BuildError::BadField { field };
    let radius = pixels(val, "radius", 0, radius)?;
    let usual = if radius > 0 {
        Corner::Fillet(radius)
    } else {
        Corner::Sharp
    };
    let pair = |v: &Value| match v.as_array() {
        Some([x, y]) => x
            .as_f64()
            .zip(y.as_f64())
            .map(|(x, y)| (x as f32, y as f32))
            .ok_or(bad.clone()),
        _ => Err(bad.clone()),
    };
    let size = |v: &Value| {
        v.as_f64()
            .filter(|n| (0.0..=MAX_EXTENT as f64).contains(n))
            .map(|n| n as u32)
            .ok_or(bad.clone())
    };
    let (mut points, mut corners, mut cut) = (Vec::new(), Vec::new(), false);
    if let Some(list) = val.get(field) {
        for entry in list.as_array().ok_or(bad.clone())? {
            let Some(at) = entry.get("at") else {
                points.push(pair(entry)?);
                corners.push(usual);
                continue;
            };
            points.push(pair(at)?);
            cut = true;
            corners.push(match (entry.get("fillet"), entry.get("chamfer")) {
                (Some(r), None) => match size(r)? {
                    0 => Corner::Sharp,
                    r => Corner::Fillet(r),
                },
                (None, Some(back)) => Corner::Chamfer(size(back)?),
                (None, None) => usual,
                _ => return Err(bad),
            });
        }
    }
    if whole && matches!(points.len(), 1 | 2) {
        return Err(bad);
    }
    // Spelled out only when some corner differs: an outline with nothing of
    // its own to say keeps taking the radius, whatever that is changed to.
    if !cut {
        corners.clear();
    }
    Ok(Outline {
        points,
        radius,
        corners,
        smooth: flag(val, "smooth", false)?,
    })
}

/// Read a `zones` list, or build one from the `warn`/`danger` shorthand.
///
/// Sorted ascending, so a renderer can walk the bands up the scale and stop
/// at the first one the reading has not reached.
pub(super) fn zones(val: &Value) -> Result<Vec<Zone>, BuildError> {
    let field = "zones";
    let mut out = Vec::new();
    if let Some(v) = val.get(field) {
        for z in v.as_array().ok_or(BuildError::BadField { field })? {
            let at = z
                .get("at")
                .and_then(Value::as_f64)
                .ok_or(BuildError::BadField { field })? as f32;
            let hex = z
                .get("color")
                .and_then(Value::as_str)
                .ok_or(BuildError::BadField { field })?;
            let shade = |key: &str| match z.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v
                    .as_str()
                    .and_then(parse_hex)
                    .map(Some)
                    .ok_or(BuildError::BadColor { field }),
            };
            out.push(Zone {
                at: if at.is_nan() { 0.0 } else { at },
                color: parse_hex(hex).ok_or(BuildError::BadColor { field })?,
                cursor: shade("cursor")?,
                track: shade("track")?,
            });
        }
    } else {
        for (threshold, fill, default) in [
            ("warn", "warn_fill", CAUTION),
            ("danger", "danger_fill", DANGER),
        ] {
            let at = unbounded(val, threshold, NO_BAND)?;
            if at <= 1.0 {
                out.push(Zone {
                    at,
                    color: colour(val, fill, default)?,
                    cursor: None,
                    track: None,
                });
            }
        }
    }
    // `total_cmp` needs no unwrap; a NaN is already gone above.
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(out)
}

/// Read a bank's `accent`: the colour, with `accent_every`, `accent_from` and
/// `accent_track` beside it. No colour is no accent, whatever else is there.
pub(super) fn accent(val: &Value) -> Result<Option<Accent>, BuildError> {
    let Some(color) = optional_colour(val, "accent")? else {
        return Ok(None);
    };
    // Every fifth by default, which is how a printed scale counts.
    let every = unsigned(val, "accent_every", 5)?;
    if every == 0 {
        return Err(BuildError::BadField {
            field: "accent_every",
        });
    }
    Ok(Some(Accent {
        color,
        track: optional_colour(val, "accent_track")?,
        every,
        from: count(val, "accent_from", 0)?,
    }))
}
