// SPDX-License-Identifier: GPL-3.0-only
//! Dial furniture: the tick marks round a dial and along a bar.
//!
//! The scale takes the same sweep description as [`super::draw`]'s arc -- degrees
//! clockwise from twelve o'clock -- so a needle, a scale and a ring stacked
//! in one node all agree about where a given value sits.

use core::fmt::Write;

use crate::font::Font;
use crate::textbuf::TextBuf;
use crate::trig::{ONE, TURN, cos, sin};
use crate::widget::{Align, VAlign};
use crate::{Color, Point, Rect, Surface};

use super::draw::draw_text;
use super::fill_rect;
use super::shape::line;

mod rule;
pub(super) use rule::printed;

/// The most marks a scale or ruler draws, so a mistyped count cannot stall a
/// frame.
const MAX_TICKS: u32 = 100_000;

/// Degrees clockwise from twelve o'clock, as brads from three o'clock.
///
/// Saturating, so a wildly out-of-range angle cannot wrap the fixed-point
/// turn and land on the wrong side of the dial.
pub(super) fn to_brad(deg: i32) -> i32 {
    ((deg as i64 * TURN as i64) / 360 - i64::from(TURN / 4)).clamp(i32::MIN as i64, i32::MAX as i64)
        as i32
}

/// The point `dist` out from (`cx`, `cy`) at `angle` brads.
pub(super) fn point_at(cx: i32, cy: i32, angle: i32, dist: i32) -> Point {
    // In i64 and clamped back, so a large distance cannot overflow the
    // coordinate space.
    let dx = (i64::from(cos(angle)) * i64::from(dist)) / i64::from(ONE);
    let dy = (i64::from(sin(angle)) * i64::from(dist)) / i64::from(ONE);
    Point {
        x: (i64::from(cx) + dx).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
        y: (i64::from(cy) + dy).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
    }
}

/// Draw evenly spaced tick marks around the rim of `at`.
///
/// Major ticks are half as long again as minor ones and a pixel thicker.
#[allow(clippy::too_many_arguments)] // Every one is a distinct dial property.
pub fn scale<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    start_deg: i32,
    end_deg: i32,
    ticks: u32,
    major_every: u32,
    length: u32,
    width: u32,
    color: Color,
    major_color: Color,
    antialias: bool,
) {
    if at.intersection(clip).is_none() {
        return;
    }
    let w = at.size.w as i32;
    let h = at.size.h as i32;
    let radius = w.min(h) / 2;
    if radius <= 0 || ticks == 0 {
        return;
    }
    let cx = at.left() + w / 2;
    let cy = at.top() + h / 2;
    let start_brad = to_brad(start_deg);
    let sweep = to_brad(end_deg).saturating_sub(start_brad);
    // Floored to a pixel, so a zero length or width still leaves a mark.
    let length = length.max(1);
    let width = width.max(1);
    for i in 0..ticks.min(MAX_TICKS) {
        let angle = if ticks == 1 {
            start_brad
        } else {
            // In i64: the sweep times the tick index overflows i32.
            let step = (i64::from(sweep) * i64::from(i)) / i64::from(ticks - 1);
            start_brad.saturating_add(step as i32)
        };
        let is_major = major_every > 0 && i % major_every == 0;
        let tick_length = if is_major { length * 3 / 2 } else { length };
        let tick_width = if is_major { width + 1 } else { width };
        let tick_color = if is_major { major_color } else { color };
        let outer = point_at(cx, cy, angle, radius);
        // Clamped at zero so an over-long tick stops at the pivot instead of
        // carrying on out of the far side of the dial.
        let inner_dist = (radius - tick_length as i32).max(0);
        let inner = point_at(cx, cy, angle, inner_dist);
        if antialias {
            super::aa::line(
                surface,
                clip,
                (outer.x as f32 + 0.5, outer.y as f32 + 0.5),
                (inner.x as f32 + 0.5, inner.y as f32 + 0.5),
                tick_width as f32,
                tick_color,
                true,
            );
        } else {
            line(surface, outer, inner, tick_width, tick_color, clip);
        }
    }
}

/// The numbers printed round a dial, inside its major ticks.
#[derive(Clone, Copy, Debug)]
pub struct Numerals {
    /// The number at the first tick.
    pub from: f32,
    /// The number at the last tick.
    pub to: f32,
    /// Font magnification.
    pub scale: u8,
    /// Pixels between a major tick's inner end and its number.
    pub inset: u32,
    /// The numbers' colour.
    pub color: Color,
    /// Digits printed after the decimal point.
    pub decimals: u8,
}

/// Print a number inside each major tick of the dial [`scale`] draws with the
/// same sweep and counts, or inside every tick when none is major.
///
/// The numbers stand upright whatever the angle, each as close to its tick
/// as its own box allows.
#[allow(clippy::too_many_arguments)] // The scale's own description, and the numbers'.
pub fn numerals<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    start_deg: i32,
    end_deg: i32,
    ticks: u32,
    major_every: u32,
    length: u32,
    numbers: &Numerals,
    font: &Font<'_>,
    antialias: bool,
) {
    if at.intersection(clip).is_none() || numbers.scale == 0 || numbers.color.is_transparent() {
        return;
    }
    let w = at.size.w as i32;
    let h = at.size.h as i32;
    let radius = w.min(h) / 2;
    if radius <= 0 || ticks == 0 {
        return;
    }
    let cx = at.left() + w / 2;
    let cy = at.top() + h / 2;
    let start_brad = to_brad(start_deg);
    let sweep = to_brad(end_deg).saturating_sub(start_brad);
    let mag = i32::from(numbers.scale);
    let cell_h = i32::from(font.cell_h) * mag;
    // Where the ticks this number belongs to end, which is as long as a
    // major one when the dial has them.
    let tick = length.max(1) as i32 * if major_every > 0 { 3 } else { 2 } / 2;
    let clear = radius - tick - numbers.inset as i32;

    for i in 0..ticks.min(MAX_TICKS) {
        if major_every > 0 && i % major_every != 0 {
            continue;
        }
        let (angle, value) = if ticks == 1 {
            (start_brad, numbers.from)
        } else {
            let step = (i64::from(sweep) * i64::from(i)) / i64::from(ticks - 1);
            let along = i as f32 / (ticks - 1) as f32;
            (
                start_brad.saturating_add(step as i32),
                numbers.from + (numbers.to - numbers.from) * along,
            )
        };
        let mut text = TextBuf::new();
        // A number too long for the buffer prints what fitted.
        let _ = write!(text, "{:.*}", usize::from(numbers.decimals), value);
        if text.as_str().is_empty() {
            continue;
        }
        let tw = (font.width_of(text.as_str()).min(i32::MAX as u32) as i32).saturating_mul(mag);
        let th = cell_h;
        // Pulled in from the tick by as much of its own box as lies along
        // the spoke: half its width at three and nine o'clock, half its
        // height at twelve and six.
        let (ux, uy) = (i64::from(cos(angle)), i64::from(sin(angle)));
        let own = (ux.abs() * i64::from(tw) + uy.abs() * i64::from(th)) / (2 * i64::from(ONE));
        let centre = point_at(cx, cy, angle, (i64::from(clear) - own).max(0) as i32);
        let cell = Rect::new(
            centre.x.saturating_sub(tw / 2),
            centre.y.saturating_sub(th / 2),
            tw.max(0) as u32,
            th.max(0) as u32,
        );
        draw_text(
            surface,
            text.as_str(),
            numbers.color,
            cell,
            clip,
            font,
            numbers.scale,
            Align::Left,
            VAlign::Top,
            antialias,
        );
    }
}

/// Draw tick marks along the near edge of `at`, clipped to `clip`.
///
/// The tick count is capped, so a misconfigured scene cannot stall a frame.
#[allow(clippy::too_many_arguments)] // Every one is a distinct dial property.
pub fn ruler<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    ticks: u32,
    major_every: u32,
    length: u32,
    width: u32,
    color: Color,
    major_color: Color,
    vertical: bool,
) {
    if at.is_empty() || at.intersection(clip).is_none() || ticks == 0 {
        return;
    }

    // Floored to a pixel for the reason the dial's ticks are.
    let w = width.max(1) as i32;
    let len = length.max(1) as i32;

    // `span` is the axis the ticks are spaced along; `across` is the one
    // they reach into, which bounds how long a tick can be.
    let (span, across) = if vertical {
        (at.size.h as i64, at.size.w as i32)
    } else {
        (at.size.w as i64, at.size.h as i32)
    };

    let is_major = |i: u32| major_every > 0 && i.is_multiple_of(major_every);
    let thickness = |i: u32| if is_major(i) { w + 1 } else { w };
    // The marks' leading edges are spread over the span less the last
    // mark's thickness, so that one ends on the far edge whole instead of
    // starting there and losing all but a pixel to the box.
    let travel = (span - i64::from(thickness(ticks - 1))).max(0);

    for i in 0..ticks.min(MAX_TICKS) {
        let pos = if ticks == 1 {
            0
        } else {
            (travel * i as i64) / (ticks - 1) as i64
        };
        let origin = if vertical { at.top() } else { at.left() };
        let p = (origin as i64 + pos).clamp(i32::MIN as i64, i32::MAX as i64) as i32;

        let tick_len = if is_major(i) {
            (len * 3 / 2).min(across)
        } else {
            len.min(across)
        };
        let thickness = thickness(i);
        let tick_color = if is_major(i) { major_color } else { color };
        if tick_color.is_transparent() {
            continue;
        }

        // A horizontal ruler's ticks hang down from the top edge; a vertical
        // one's reach right from the left edge.
        let tick_rect = if vertical {
            Rect::new(at.left(), p, tick_len as u32, thickness as u32)
        } else {
            Rect::new(p, at.top(), thickness as u32, tick_len as u32)
        };

        // Against the widget's own box as well as the damage region: a mark
        // thicker than the box is long would hang past it, and a widget that
        // paints outside its rectangle cannot be repainted from its own
        // damage.
        let Some(clipped) = tick_rect
            .intersection(at)
            .and_then(|r| r.intersection(clip))
        else {
            continue;
        };
        if clipped.is_empty() {
            continue;
        }

        fill_rect(surface, clipped, tick_color);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod mark_tests;
#[cfg(test)]
mod rule_tests;
#[cfg(test)]
mod ruler_tests;
