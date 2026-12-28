// SPDX-License-Identifier: GPL-3.0-only
//! A bargraph laid along a path, one filled quadrilateral a cell.

use crate::widget::sweep::Sweep;
use crate::widget::{Accent, Zone};
use crate::{Rect, Surface};

use super::outline::fill_outline;

/// Draw `look` in the box `at`, clipped to `clip`.
pub fn sweep<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    look: &Sweep,
    antialias: bool,
) {
    let Some(area) = at.intersection(clip) else {
        return;
    };
    let (n, lit) = look.cells();
    for i in 0..n {
        // The band a cell sits in is decided by where the cell ends, as a
        // segbar's is, so the last cell of a redline is red.
        let at_frac = (i + 1) as f32 / n as f32;
        let color = if i >= lit {
            let unlit = Zone::unlit(&look.zones, at_frac, look.track);
            Accent::paint(look.accent, i, false, unlit)
        } else {
            let banded = Zone::pick(&look.zones, at_frac).map_or(look.fill, |z| z.color);
            Accent::paint(look.accent, i, true, banded)
        };
        if color.is_transparent() {
            continue;
        }
        if let Some(corners) = look.cell(at, i) {
            fill_outline(surface, area, |k| corners[k], 4, color, antialias);
        }
    }
}

#[cfg(test)]
mod tests;
