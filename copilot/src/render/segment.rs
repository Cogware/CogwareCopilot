// SPDX-License-Identifier: GPL-3.0-only
//! Seven-segment digits, the way an instrument panel shows a number.
//!
//! Not a font. A bitmap glyph magnified is a picture of a digit; this is the
//! digit, drawn from the seven bars a real display has, so it scales to any
//! size with clean edges and can show its unlit segments -- which is most of
//! what makes a panel read as a panel rather than as text on a screen.
//! Antialiased, each bar is pointed at both ends and the points meet at a
//! mitre with a hairline between them, as the bars of a real display do.

use crate::{Color, Rect, Surface};

use super::aa::{ceil_i, floor_i};
use super::draw::round_rect::round_rect;
use super::fill_rect;
use super::outline::fill_outline;
use crate::widget::readout::{BLANK, Bars, Field, MAX_CELLS, SegStyle, segments};

/// Draw `text` as a seven-segment readout, clipped to the damage region.
///
/// `digits` sets the field width and zero sizes it to the text. A readout
/// showing a decimal point anywhere shows its unlit points on every cell.
/// `antialias` mitres the ends of the bars without moving or thickening them.
#[allow(clippy::too_many_arguments)] // Each one is a distinct property of the readout.
pub fn seven_seg<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    text: &str,
    lit: Color,
    ghost: Color,
    thickness: u32,
    digits: u32,
    antialias: bool,
) {
    let style = SegStyle::default();
    readout(
        surface, at, clip, text, lit, ghost, thickness, digits, &style, antialias,
    );
}

/// Draw `text` as [`seven_seg`] does, with its digits cut and backed as
/// `style` says.
#[allow(clippy::too_many_arguments)] // Each one is a distinct property of the readout.
pub fn readout<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    text: &str,
    lit: Color,
    ghost: Color,
    thickness: u32,
    digits: u32,
    style: &SegStyle,
    antialias: bool,
) {
    if at.intersection(clip).is_none() || at.is_empty() {
        return;
    }

    let mut buf = [BLANK; MAX_CELLS];
    let Some(field) = Field::of(text, digits, &mut buf) else {
        return;
    };
    let n = field.cells;
    let Some(bars) = Bars::of(at, n, thickness, style) else {
        return;
    };
    let any_point = field.any_point(&buf);
    let ghost = if style.ghosts {
        ghost
    } else {
        Color::TRANSPARENT
    };
    let fill = |surface: &mut S, r: Rect, col: Color| {
        if let Some(inter) = r.intersection(clip)
            && !inter.is_empty()
        {
            fill_rect(surface, inter, col);
        }
    };

    for i in 0..n {
        let cell = field.cell(&buf, i);
        let mask = segments(cell.glyph);
        let x = bars.cell_left(at.left(), i);
        let y = at.top();

        if !style.backing.is_transparent() {
            let block = bars.block(x, y, at.size.h);
            round_rect(surface, block, clip, bars.radius, style.backing, antialias);
        }

        if !bars.has_digit() {
            continue;
        }
        // The point, in the air to the right of the digit and on its baseline.
        if any_point {
            let col = if cell.point { lit } else { ghost };
            if !col.is_transparent() {
                fill(surface, bars.point(x, y), col);
            }
        }

        for bit in 0..7 {
            let (sx, sy, sw, sh) = bars.bar(x, y, bit);
            let col = if mask & (1 << bit) != 0 { lit } else { ghost };
            if col.is_transparent() {
                continue;
            }
            let r = Rect::new(sx, sy, sw.max(0) as u32, sh.max(0) as u32);
            // Bars 0, 3 and 6 are the three that lie across the digit.
            let across = bit % 3 == 0;
            if antialias || bars.slanted() {
                shaped(surface, clip, r, across, &bars, y, antialias, col);
                continue;
            }
            let (near, far) = (bars.gap / 2, bars.gap - bars.gap / 2);
            let r = if across {
                Rect::new(sx + near, sy, (sw - near - far).max(0) as u32, r.size.h)
            } else {
                Rect::new(sx, sy + near, r.size.w, (sh - near - far).max(0) as u32)
            };
            fill(surface, r, col);
        }
    }
}

/// Draw the bar whose upright, square-ended form is `bar`, in a cell whose
/// top is `top`: slanted as `bars` says and, when `pointed`, with a point
/// on each end and its edges blended.
///
/// The points reach half a thickness past `bar`, to the middle of the corner
/// it shares with its neighbours, which is still inside the digit's cell.
#[allow(clippy::too_many_arguments)] // The bar, the readout it belongs to and how to draw it.
fn shaped<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    bar: Rect,
    across: bool,
    bars: &Bars,
    top: i32,
    pointed: bool,
    color: Color,
) {
    let thickness = bars.thickness;
    let half = thickness as f32 / 2.0;
    // Along the bar and across it, so one outline serves both directions.
    let (start, len, side) = if across {
        (bar.left(), bar.size.w as i32, bar.top())
    } else {
        (bar.top(), bar.size.h as i32, bar.left())
    };
    let centre = side as f32 + half;
    let end = |surface: &mut S, along: &[f32], aside: &[f32]| {
        let vertex = |i: usize| {
            let (a, b) = (along[i], centre + aside[i]);
            let (x, y) = if across { (a, b) } else { (b, a) };
            (x + bars.shift(top, y), y)
        };
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for (x, y) in (0..along.len()).map(vertex) {
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        }
        let (x, y) = (floor_i(lo.0), floor_i(lo.1));
        let (w, h) = (ceil_i(hi.0) - x, ceil_i(hi.1) - y);
        let area = Rect::new(x, y, w.max(0) as u32, h.max(0) as u32);
        if let Some(area) = area.intersection(clip) {
            fill_outline(surface, area, vertex, along.len(), color, pointed);
        }
    };
    if !pointed {
        let (from, to) = (
            start + bars.gap / 2,
            start + len - (bars.gap - bars.gap / 2),
        );
        if to > from {
            let (from, to) = (from as f32, to as f32);
            end(surface, &[from, to, to, from], &[-half, -half, half, half]);
        }
        return;
    }
    // Each point is drawn back from the corner so the bars meeting there
    // stay apart; never so far that a short bar's two ends pass each other.
    let gap = (thickness as f32 / 10.0).max(0.5) + bars.gap as f32 / 2.0;
    let gap = gap.min(len as f32 / 2.0);
    let (from, to) = (start as f32 + gap - half, (start + len) as f32 - gap + half);
    // The whole pixels between the two points are a plain rectangle, which a
    // backend can take in one piece; only the ends need their edges blended.
    let body = (ceil_i(from + half), floor_i(to - half));
    // A bar too short to have a whole pixel between its points is all ends,
    // and a slanted one has no upright rectangle in it at all.
    if body.1 <= body.0 || bars.slanted() {
        end(
            surface,
            &[from, from + half, to - half, to, to - half, from + half],
            &[0.0, -half, -half, 0.0, half, half],
        );
        return;
    }
    let (length, width) = ((body.1 - body.0) as u32, thickness as u32);
    let middle = if across {
        Rect::new(body.0, side, length, width)
    } else {
        Rect::new(side, body.0, width, length)
    };
    let point = |surface: &mut S, tip: f32, shoulder: f32, flat: i32| {
        let flat = flat as f32;
        end(
            surface,
            &[tip, shoulder, flat, flat, shoulder],
            &[0.0, -half, -half, half, half],
        );
    };
    // In the order they lie along the bar, which a surface that slides a
    // row by part of a pixel needs to see where one piece meets the next.
    point(surface, from, from + half, body.0);
    if let Some(inter) = middle.intersection(clip) {
        fill_rect(surface, inter, color);
    }
    point(surface, to, to - half, body.1);
}

#[cfg(test)]
mod cut_tests;
#[cfg(test)]
mod field_tests;
#[cfg(test)]
mod tests;
