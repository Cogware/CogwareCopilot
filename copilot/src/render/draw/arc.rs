// SPDX-License-Identifier: GPL-3.0-only
//! The ring gauge: a smooth band, or one cut into segments.

use crate::render::aa;
use crate::render::gauge::to_brad;
use crate::trig::TURN;
use crate::widget::{Lights, Zone};
use crate::{Color, Rect, Surface};

use super::clamp01;

/// How far a segment's clip is grown past its wedge, in pixels.
///
/// An antialiased edge is shaded from samples either side of the geometry,
/// and a bound that fitted the wedge exactly would cut that blending off.
const SEGMENT_PAD: i32 = 4;

/// Draw a ring segment inside `at`.
///
/// Every band is scanlined by [`aa::arc`], so `antialias` decides only whether
/// the edge pixels are blended or hard, never which pixels are covered.
#[allow(clippy::too_many_arguments)] // Every one is a distinct dial property.
pub(super) fn arc<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    start_deg: i32,
    end_deg: i32,
    value: f32,
    thickness: u32,
    fill: Color,
    track: Color,
    zones: &[Zone],
    segments: u32,
    gap_deg: u32,
    cursor: Option<Color>,
    cursor_size: u32,
    lights: Lights,
    antialias: bool,
) {
    let diameter = at.size.w.min(at.size.h);
    if diameter < 2 {
        return;
    }
    let (a0, a1) = (to_brad(start_deg), to_brad(end_deg));
    let sweep = a1.saturating_sub(a0);
    let c = (
        at.left() as f32 + at.size.w as f32 / 2.0,
        at.top() as f32 + at.size.h as f32 / 2.0,
    );
    let outer = diameter as f32 / 2.0;
    let inner = (outer - thickness.max(1) as f32).max(0.0);
    let deg_to_brad = |deg: u32| (i64::from(deg) * i64::from(TURN) / 360) as i32;

    if segments == 0 {
        let lit = (sweep as f32 * value) as i32;
        aa::arc(surface, clip, c, inner, outer, a0, sweep, track, antialias);
        // The fill in bands, each running from where it starts to wherever the
        // next begins or the reading stops, whichever comes first. Walked in
        // order rather than collected, because nothing here may allocate.
        let mut from = 0.0f32;
        let mut colour = fill;
        for z in zones {
            let at = clamp01(z.at);
            if at >= value {
                break;
            }
            if at > from {
                let (a, b) = (sweep as f32 * from, sweep as f32 * at);
                let start = a0.saturating_add(a as i32);
                aa::arc(
                    surface,
                    clip,
                    c,
                    inner,
                    outer,
                    start,
                    (b - a) as i32,
                    colour,
                    antialias,
                );
                from = at;
            }
            colour = z.color;
        }
        let start = a0.saturating_add((sweep as f32 * from) as i32);
        aa::arc(
            surface,
            clip,
            c,
            inner,
            outer,
            start,
            lit.saturating_sub(start.saturating_sub(a0)),
            colour,
            antialias,
        );
        // A smooth ring has no segment to light, so the mark is a band of its
        // own width sitting at the reading -- the leading edge of the fill,
        // which is where a bank's marked cell is too.
        if let Some(mark) = cursor {
            // The band the reading is standing in says what the mark looks
            // like there, so a marker running into the redline stays a marker
            // rather than vanishing into it.
            let mark = match Zone::pick(zones, value) {
                Some(z) => z.mark(),
                None => mark,
            };
            // The one rule for how wide a mark is; `reading_damage` widens
            // the repaint by the same figure so the band's trailing edge is
            // always covered.
            let wide = crate::widget::mark_reach(cursor_size, inner, outer);
            let wide = if sweep < 0 { -wide } else { wide };
            let edge = a0.saturating_add(lit);
            // Clamped to the sweep, so a reading at either end keeps the whole
            // mark on the dial rather than hanging it off the beginning.
            let start = edge.saturating_sub(wide);
            let start = if sweep >= 0 {
                start.max(a0)
            } else {
                start.min(a0)
            };
            aa::arc(
                surface,
                clip,
                c,
                inner,
                outer,
                start,
                edge.saturating_sub(start),
                mark,
                antialias,
            );
        }
        return;
    }

    // Capped like a bank's cells, and for the same reason: a ring asking for
    // more segments than it has pixels of rim is a smear, not a gauge.
    let n = segments.min(crate::widget::MAX_SEGMENTS) as i32;
    // The gap is signed with the sweep, so an anticlockwise dial cuts its
    // segments the same way round as a clockwise one.
    let gap = deg_to_brad(gap_deg);
    let gap = if sweep < 0 { -gap } else { gap };
    // What is left of the sweep once the gaps are taken out of it. A ring
    // whose gaps would eat the whole sweep has no segments to draw.
    let span = sweep - gap * (n - 1);
    if span == 0 || (span < 0) != (sweep < 0) {
        return;
    }
    let step = span / n;
    if step == 0 {
        return;
    }

    // Shared with the bank and with the damage check, so a dial cannot light
    // one number of segments while something else decides whether that counts
    // as a change.
    let count = crate::widget::lit_segments(value, segments) as i32;

    // A mark sized in degrees is rounded to the segments it touches: one that
    // ended halfway through a segment would be a segment lit half its length,
    // which is not a thing the instrument can show.
    let marked = if cursor_size == 0 {
        1
    } else {
        let step_and_gap = (step + gap).abs().max(1);
        (deg_to_brad(cursor_size) / step_and_gap).max(1)
    };

    for i in 0..n {
        let is_lit = match lights {
            Lights::Bar => i < count,
            Lights::All => true,
            Lights::One => count > 0 && i == count - 1,
        };
        // Where this segment sits on the scale, which is what a band is about
        // rather than where the reading has got to.
        let at_frac = (i + 1) as f32 / n as f32;
        let is_mark = cursor.is_some() && count > 0 && i > count - 1 - marked && i < count;
        let colour = if !is_lit {
            Zone::unlit(zones, at_frac, track)
        } else if let Some(z) = Zone::pick(zones, at_frac) {
            if is_mark { z.mark() } else { z.color }
        } else if let Some(c) = cursor
            && is_mark
        {
            c
        } else {
            fill
        };
        let a = a0.saturating_add(i.saturating_mul(step.saturating_add(gap)));
        // Clipped to the wedge this segment can reach, not to the whole
        // damaged box: `aa::arc` tests every pixel of the clip it is given,
        // which for thirty segments would be thirty passes over one rectangle.
        let bounds = crate::geom::sector_bounds(
            c.0 as i32,
            c.1 as i32,
            inner as i32,
            // Rounded outwards by hand: `f32::ceil` is std, and a radius a
            // pixel too large only widens a bound that is already padded.
            outer as i32 + 1,
            a,
            a.saturating_add(step),
        );
        let reach = Rect::new(
            bounds.left() - SEGMENT_PAD,
            bounds.top() - SEGMENT_PAD,
            bounds.size.w + 2 * SEGMENT_PAD as u32,
            bounds.size.h + 2 * SEGMENT_PAD as u32,
        );
        let Some(seg_clip) = clip.intersection(reach) else {
            continue;
        };
        aa::arc(
            surface, seg_clip, c, inner, outer, a, step, colour, antialias,
        );
    }
}
