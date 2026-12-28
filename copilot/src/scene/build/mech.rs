// SPDX-License-Identifier: GPL-3.0-only
//! Reading the mechanical parts: a `bezel`, a `dial`, an `odometer`, a piece
//! of `metal` and a `sweep`.

use alloc::string::ToString;

use crate::widget::mech::{Bezel, Dial, Drum, MAX_WHEELS, Metal};
use crate::widget::shadow::DEFAULT_LIGHT;
use crate::widget::sweep::{MAX_CELLS, Sweep};

use super::super::value::Value;
use super::BuildError;
use super::fields::{
    accent, colour, count, flag, fraction, optional_colour, outline, pixels, points, zones,
};

/// Read a `bezel`. Where the light is comes from the scene afterwards.
pub(super) fn bezel(val: &Value) -> Result<Bezel, BuildError> {
    Ok(Bezel {
        thickness: pixels(val, "thickness", 1, 12)?,
        light: colour(val, "light", "#f0f3f6ff")?,
        dark: colour(val, "dark", "#30363dff")?,
        from: DEFAULT_LIGHT,
    })
}

/// Read a `dial`. A face that names no `edge` is one colour right across.
pub(super) fn dial(val: &Value) -> Result<Dial, BuildError> {
    let color = colour(val, "color", "#161b22ff")?;
    Ok(Dial {
        color,
        edge: optional_colour(val, "edge")?.unwrap_or(color),
        recess: pixels(val, "recess", 0, 0)?,
        recess_color: colour(val, "recess_color", "#000000b0")?,
        from: DEFAULT_LIGHT,
    })
}

/// Read an `odometer`. The wheels after the point take the whole-unit wheels'
/// colours the other way round unless the scene names their own.
pub(super) fn drum(val: &Value) -> Result<Drum, BuildError> {
    let text = match val.get("text") {
        Some(v) => v
            .as_str()
            .ok_or(BuildError::BadField { field: "text" })?
            .to_string(),
        None => "0".to_string(),
    };
    let digits = count(val, "digits", 6)?;
    let decimals = count(val, "decimals", 0)?;
    if digits as usize + decimals as usize > MAX_WHEELS || digits + decimals == 0 {
        return Err(BuildError::BadField { field: "digits" });
    }
    let color = colour(val, "color", "#f0f6fcff")?;
    let drum = colour(val, "drum", "#0d1117ff")?;
    let scale = count(val, "scale", 0)?;
    Ok(Drum {
        text,
        digits,
        decimals,
        color,
        drum,
        decimal_color: optional_colour(val, "decimal_color")?.unwrap_or(drum),
        decimal_drum: optional_colour(val, "decimal_drum")?.unwrap_or(color),
        gap: pixels(val, "gap", 0, 2)?,
        scale: u8::try_from(scale).map_err(|_| BuildError::BadField { field: "scale" })?,
        font: 0,
        shade: fraction(val, "shade", 0.7)?,
        bulb: colour(val, "bulb", "#ffffffff")?,
    })
}

/// Read a piece of `metal`. An outline needs three points to enclose
/// anything; none at all is the whole box.
pub(super) fn metal(val: &Value) -> Result<Metal, BuildError> {
    Ok(Metal {
        outline: outline(val, 0, true)?,
        color: colour(val, "color", "#b4b8bcff")?,
        grain: fraction(val, "grain", 0.5)?,
        sheen: fraction(val, "sheen", 0.4)?,
        vertical: flag(val, "vertical", false)?,
    })
}

/// Read a `sweep`. Its path needs two points to have a length.
pub(super) fn sweep(val: &Value) -> Result<Sweep, BuildError> {
    let points = points(val)?;
    if points.len() < 2 {
        return Err(BuildError::BadField { field: "points" });
    }
    Ok(Sweep {
        points,
        value: fraction(val, "value", 0.0)?,
        segments: count(val, "segments", 20)?.clamp(1, MAX_CELLS),
        gap: pixels(val, "gap", 0, 2)?,
        thickness: pixels(val, "thickness", 1, 12)?,
        upright: flag(val, "upright", false)?,
        fill: colour(val, "fill", "#3fb950ff")?,
        track: colour(val, "track", "#12161cff")?,
        zones: zones(val)?,
        accent: accent(val)?,
    })
}
