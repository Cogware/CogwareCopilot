// SPDX-License-Identifier: GPL-3.0-only
//! Reading how a line is dashed, what is drawn round a filled shape and
//! which lines of a grid are heavy.

use crate::Color;
use crate::widget::drawn::{Major, Pen, Rim};

use super::super::value::Value;
use super::BuildError;
use super::fields::{count, flag, optional_colour, pixels};

/// Read a line's `dash`, `dash_gap` and `smooth`. A dash with no gap given
/// leaves as much clear as it draws.
pub(super) fn pen(val: &Value) -> Result<Pen, BuildError> {
    let dash = pixels(val, "dash", 0, 0)?;
    Ok(Pen {
        dash,
        gap: pixels(val, "dash_gap", 0, dash)?,
        smooth: flag(val, "smooth", false)?,
    })
}

/// Read a polygon's `stroke`, the colour of the line round it, and `width`.
pub(super) fn rim(val: &Value) -> Result<Rim, BuildError> {
    Ok(Rim {
        color: optional_colour(val, "stroke")?,
        width: pixels(val, "width", 1, 2)?,
    })
}

/// Read a grid's `major_every`, `major_width` and `major_color`: as the
/// rest of its lines are, and twice as thick, unless it says.
pub(super) fn major(val: &Value, width: u32, color: Color) -> Result<Major, BuildError> {
    Ok(Major {
        every: count(val, "major_every", 0)?,
        width: pixels(val, "major_width", 1, width.max(1).saturating_mul(2))?,
        color: optional_colour(val, "major_color")?.unwrap_or(color),
    })
}
