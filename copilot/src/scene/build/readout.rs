// SPDX-License-Identifier: GPL-3.0-only
//! Reading a `sevenseg`.

use crate::widget::Kind;
use crate::widget::lean::MAX_LEAN;
use crate::widget::readout::SegStyle;

use super::super::value::Value;
use super::BuildError;
use super::fields::{colour, count, flag, int, pixels, string};

/// Read a `sevenseg`: its text and colours, then how its digits are cut.
pub(super) fn sevenseg(val: &Value) -> Result<Kind, BuildError> {
    let usual = SegStyle::default();
    let field = "slant";
    let slant = i8::try_from(int(val, field, 0)?)
        .ok()
        .filter(|s| (-MAX_LEAN..=MAX_LEAN).contains(s))
        .ok_or(BuildError::BadField { field })?;
    Ok(Kind::SevenSeg {
        text: string(val, "text")?,
        color: colour(val, "color", "#ffffffff")?,
        // Opaque and dark, not a faint white: the surfaces this targets
        // write colours rather than blending them, so a low-alpha ghost
        // lands as the lit colour and every digit comes out an eight.
        ghost: colour(val, "ghost", "#22262cff")?,
        thickness: pixels(val, "thickness", 0, 4)?,
        digits: count(val, "digits", 0)?,
        style: SegStyle {
            ghosts: flag(val, "ghosts", usual.ghosts)?,
            backing: colour(val, "backing", "#00000000")?,
            backing_gap: pixels(val, "backing_gap", 0, usual.backing_gap)?,
            radius: pixels(val, "backing_radius", 0, usual.radius)?,
            pad: pixels(val, "pad", 0, usual.pad)?,
            width: pixels(val, "digit_width", 0, usual.width)?,
            gap: pixels(val, "segment_gap", 0, usual.gap)?,
            slant,
        },
    })
}
