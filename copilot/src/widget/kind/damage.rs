// SPDX-License-Identifier: GPL-3.0-only
//! What a moving reading has to repaint.
//!
//! The segment rule and the reach of a dial's mark live here, shared with the
//! renderer, because damage computed from a second copy of either would
//! disagree with what was drawn and leave stale pixels on the glass.

use crate::Rect;
use crate::geom::sector_bounds;
use crate::trig::TURN;

use super::bank::{self, Bank};
use super::pointer::Pointer;
use super::readout::{BLANK, Bars, Field, MAX_CELLS, changed_bars, segments};
use super::{Kind, TrackShape};

/// Most segments a ring or a bank will draw, so the loop that draws them
/// terminates on any count a scene can name.
pub const MAX_SEGMENTS: u32 = 4096;

/// The most rectangles [`Kind::reading_damage`] can produce: a needle's hub,
/// one band per radial slice of its sweep, and two more for its tail.
pub const MAX_READING_RECTS: usize = 8;

/// How far back from the reading a dial's mark reaches, in brad.
///
/// The mark is a band ending at the leading edge of the fill, so a reading
/// that moves drags this much behind it. With no size of its own it is as
/// wide as the ring between `inner` and `outer` is thick.
#[must_use]
pub fn mark_reach(cursor_size: u32, inner: f32, outer: f32) -> i32 {
    if cursor_size > 0 {
        return (i64::from(cursor_size) * i64::from(TURN) / 360) as i32;
    }
    // An arc's length is its angle times its radius, so the angle is the
    // length over it.
    let mid = ((inner + outer) / 2.0).max(1.0);
    (((outer - inner) / mid) * (TURN as f32) / core::f32::consts::TAU) as i32
}

/// How many of `segments` a reading of `value` lights.
///
/// Ceiling, not rounding: a reading part way into a segment lights it, so a
/// gauge barely off zero reads as barely off zero rather than as empty.
#[must_use]
pub fn lit_segments(value: f32, segments: u32) -> u32 {
    if segments == 0 {
        return 0;
    }
    let n = segments.min(MAX_SEGMENTS);
    let scaled = value * n as f32;
    // By hand, because `f32::ceil` is not in `core`.
    let mut count = scaled as i32;
    if (count as f32) < scaled {
        count += 1;
    }
    count.clamp(0, n as i32) as u32
}

impl Kind {
    /// The rectangles that can differ when a reading moves from `old` to
    /// `new`, written into `out` and counted by the return value.
    ///
    /// The widget's whole rectangle unless the kind can do better: an arc
    /// reports the swept wedge, and a needle the wedge cut into radial bands,
    /// because the bounding box of a long thin spoke is most of its quadrant.
    #[must_use]
    pub fn reading_damage(
        &self,
        absolute: Rect,
        old: f32,
        new: f32,
        out: &mut [Rect; MAX_READING_RECTS],
    ) -> usize {
        let clamp01 = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        let (old, new) = (clamp01(old), clamp01(new));
        let w = absolute.size.w as i32;
        let h = absolute.size.h as i32;
        let radius = w.min(h) / 2;
        let whole = |out: &mut [Rect; MAX_READING_RECTS]| {
            out[0] = absolute;
            1
        };
        if radius <= 0 {
            return whole(out);
        }
        let cx = absolute.left() + w / 2;
        let cy = absolute.top() + h / 2;
        // Degrees clockwise from twelve o'clock into the renderer's brads,
        // which put zero at three. Same conversion as `render::draw`, and it
        // has to stay the same or the wedge misses what was drawn.
        let to_brad = |deg: i32| {
            ((deg as i64 * TURN as i64) / 360 - i64::from(TURN / 4))
                .clamp(i32::MIN as i64, i32::MAX as i64) as i32
        };

        // Padded and never clamped to `absolute`: a stroke is centred on its
        // geometry, so a needle five pixels wide reaches two and a half
        // pixels past the rectangle whose edge its tip sits on. Marking more
        // than changed is merely slower; marking less leaves a stale pixel.
        let grow = |r: Rect, pad: i32| {
            Rect::new(
                r.left() - pad,
                r.top() - pad,
                r.size.w + 2 * pad as u32,
                r.size.h + 2 * pad as u32,
            )
        };

        match *self {
            Kind::Arc {
                start,
                end,
                thickness,
                segments,
                cursor,
                cursor_size,
                ..
            } => {
                // A ring cut into segments only looks different when a
                // different number of them is lit, so both ends are snapped
                // to their segment: a value that never quite holds still
                // must not repaint a wedge of ring every frame. Snapped
                // through `lit_segments`, the renderer's own rule, because a
                // second copy that disagreed would leave stale segments lit.
                let (old, new) = if segments > 0 {
                    let snap = |v: f32| lit_segments(v, segments) as f32 / segments as f32;
                    (snap(old), snap(new))
                } else {
                    (old, new)
                };
                if old == new {
                    return 0;
                }
                let a0 = to_brad(start);
                let sweep = to_brad(end).saturating_sub(a0);
                let angle = |v: f32| a0.saturating_add((sweep as f32 * v) as i32);
                let inner = (radius - thickness.max(1) as i32).max(0);
                let (mut from, mut to) = (angle(old), angle(new));
                // The mark trails the reading, so the wedge is widened at
                // whichever end it trails from: the low end of a clockwise
                // sweep and the high end of an anticlockwise one. A segmented
                // dial marks whole segments, so it reaches at least one.
                if cursor.is_some() {
                    let mut reach = mark_reach(cursor_size, inner as f32, radius as f32);
                    if segments > 0 {
                        reach = reach.max(sweep.abs() / segments.max(1) as i32);
                    }
                    if sweep >= 0 {
                        from = from.min(to).saturating_sub(reach);
                        to = to.max(angle(old)).max(angle(new));
                    } else {
                        to = to.max(angle(old)).saturating_add(reach);
                        from = from.min(angle(old)).min(angle(new));
                    }
                }
                out[0] = grow(sector_bounds(cx, cy, inner, radius, from, to), 2);
                1
            }
            Kind::Needle {
                start,
                end,
                width,
                hub,
                shape,
                tip,
                tail,
                inset,
                length,
                ref points,
                pivot,
                cap,
                ..
            } => {
                let a0 = to_brad(start);
                let sweep = to_brad(end).saturating_sub(a0);
                let angle = |v: f32| a0.saturating_add((sweep as f32 * v) as i32);
                let (a, b) = (angle(old), angle(new));
                let reach = Pointer::of(
                    radius, shape, width, tip, tail, inset, length, points, pivot,
                );
                // Every point of the pointer is within `half` of its centre
                // line, so the line's own sweep grown by that covers it.
                let pad = reach.half as i32 + 3;

                let mut n = 0;
                // The pivot, where the hub sits and every sweep overlaps.
                let boss = hub.max(cap);
                if boss > 0 {
                    let r = i32::try_from(boss).unwrap_or(i32::MAX).saturating_add(1);
                    out[n] = grow(
                        Rect::new(
                            cx.saturating_sub(r),
                            cy.saturating_sub(r),
                            (r as u32).saturating_mul(2).saturating_add(1),
                            (r as u32).saturating_mul(2).saturating_add(1),
                        ),
                        pad,
                    );
                    n += 1;
                }
                // The spoke, in bands. Four is enough to follow the triangle
                // closely without the per-rectangle cost of the compositor
                // walking the tree again outweighing the pixels saved.
                const BANDS: i32 = 4;
                let (near, far) = (reach.from.max(0.0) as i32, reach.to.max(0.0) as i32);
                for k in 0..BANDS {
                    let lo = near + (far - near) * k / BANDS;
                    let hi = near + (far - near) * (k + 1) / BANDS;
                    out[n] = grow(sector_bounds(cx, cy, lo, hi, a, b), pad);
                    n += 1;
                }
                // A tail sweeps the opposite side of the dial, half a turn
                // round from the tip.
                if reach.from < 0.0 {
                    const TAIL_BANDS: i32 = 2;
                    let back = (-reach.from) as i32 + 1;
                    let (ta, tb) = (a.saturating_add(TURN / 2), b.saturating_add(TURN / 2));
                    for k in 0..TAIL_BANDS {
                        let lo = back * k / TAIL_BANDS;
                        let hi = back * (k + 1) / TAIL_BANDS;
                        out[n] = grow(sector_bounds(cx, cy, lo, hi, ta, tb), pad);
                        n += 1;
                    }
                }
                n
            }
            // A bank of cells only looks different when a different number of
            // them is lit, as with the segmented ring above -- and then only
            // in the cells the reading crossed and the ones its mark stood on.
            // A cell's colour comes from where it sits, not from the reading,
            // so every other cell is already right.
            Kind::SegBar {
                segments,
                gap,
                cursor,
                cursor_size,
                vertical,
                divisions,
                div_gap,
                ref columns,
                ..
            } if segments > 0 => {
                let (was, now) = (
                    lit_segments(old, segments) as i32,
                    lit_segments(new, segments) as i32,
                );
                if was == now {
                    return 0;
                }
                let Some(bank) = Bank::new(absolute, segments, gap, divisions, div_gap, vertical)
                    .and_then(|bank| bank.grouped(columns.group, columns.group_gap))
                else {
                    return whole(out);
                };
                // The mark trails the reading by this many cells; without one
                // it is still the cell the reading stands on, which is the
                // only cell a bank lighting one at a time ever changes.
                let trail = match cursor {
                    Some(_) => cursor_size.clamp(1, MAX_SEGMENTS) as i32,
                    None => 1,
                };
                let from = (was.min(now) - trail).max(0);
                let to = was.max(now).min(bank.cells);
                out[0] = bank.pixels(from, to, 0.0, bank.across);
                1
            }
            // A smooth bar keeps every band's colour where it is and only
            // moves its leading edge, so the strip the edge crossed is all
            // that can differ.
            Kind::Bar { vertical, .. } => {
                if old == new {
                    return 0;
                }
                let (lo, hi) = (old.min(new), old.max(new));
                let edge = |span: u32, f: f32| i64::from((span as f32 * f) as i32);
                // Two pixels generous each way: the edge is drawn at a
                // fraction of a pixel, and touches the whole pixel it is in.
                let strip = |start: i64, len: i64| {
                    let start = start.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
                    (start, len.clamp(0, i64::from(u32::MAX)) as u32)
                };
                out[0] = if vertical {
                    let bottom = i64::from(absolute.bottom());
                    let (y, h) = strip(
                        bottom - edge(absolute.size.h, hi) - 2,
                        edge(absolute.size.h, hi) - edge(absolute.size.h, lo) + 4,
                    );
                    Rect::new(absolute.left(), y, absolute.size.w, h)
                } else {
                    let left = i64::from(absolute.left());
                    let (x, w) = strip(
                        left + edge(absolute.size.w, lo) - 2,
                        edge(absolute.size.w, hi) - edge(absolute.size.w, lo) + 4,
                    );
                    Rect::new(x, absolute.top(), w, absolute.size.h)
                };
                // A bar draws nothing outside its own rectangle.
                match out[0].intersection(absolute) {
                    Some(strip) => {
                        out[0] = strip;
                        1
                    }
                    None => 0,
                }
            }
            Kind::Sweep(ref sweep) => match sweep.damage(absolute, old, new) {
                Some(changed) => {
                    out[0] = changed;
                    1
                }
                None => 0,
            },
            _ => whole(out),
        }
    }

    /// The rectangles that can differ when a readout's text changes from
    /// `old` to `new`, written into `out` and counted by the return value.
    ///
    /// The bars and points that changed, for a seven-segment readout whose
    /// field keeps its width; the wheels that turned, for a counter; the
    /// widget's whole rectangle otherwise, because a label's glyphs are placed by a font this tree
    /// has never seen.
    #[must_use]
    pub fn text_damage(
        &self,
        absolute: Rect,
        old: &str,
        new: &str,
        out: &mut [Rect; MAX_READING_RECTS],
    ) -> usize {
        let whole = |out: &mut [Rect; MAX_READING_RECTS]| {
            out[0] = absolute;
            1
        };
        if let Kind::Odometer(drum) = self {
            return drum.text_damage(absolute, old, new, out);
        }
        let Kind::SevenSeg {
            digits,
            thickness,
            style,
            ..
        } = *self
        else {
            return whole(out);
        };
        let (mut was, mut now) = ([BLANK; MAX_CELLS], [BLANK; MAX_CELLS]);
        let (Some(a), Some(b)) = (
            Field::of(old, digits, &mut was),
            Field::of(new, digits, &mut now),
        ) else {
            return whole(out);
        };
        // A field that changed width moved every cell, and a point appearing
        // anywhere puts an unlit one on every cell.
        if a.cells != b.cells || a.any_point(&was) != b.any_point(&now) {
            return whole(out);
        }
        let differs = |i: usize| {
            let (x, y) = (a.cell(&was, i), b.cell(&now, i));
            segments(x.glyph) != segments(y.glyph) || x.point != y.point
        };
        let Some(first) = (0..a.cells).find(|i| differs(*i)) else {
            return 0;
        };
        let last = (0..a.cells).rfind(|i| differs(*i)).unwrap_or(first);
        if let Some(bars) = Bars::of(absolute, a.cells, thickness, &style) {
            let cell = |i: usize| (a.cell(&was, i), b.cell(&now, i));
            let parts = changed_bars(bars, absolute, first..=last, cell, out);
            if parts > 0 {
                return parts;
            }
        }
        // The same division the renderer makes, so a cell here is a cell
        // there.
        let cell_w = i64::from(absolute.size.w) / a.cells as i64;
        let x = i64::from(absolute.left()) + first as i64 * cell_w;
        let w = (last - first + 1) as i64 * cell_w;
        out[0] = Rect::new(
            x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            absolute.top(),
            w.clamp(0, i64::from(u32::MAX)) as u32,
            absolute.size.h,
        );
        1
    }

    /// The rectangles that can differ when a bank's second axis moves from
    /// `old` to `new`, written into `out` and counted by the return value.
    ///
    /// Nothing at all when no cell's lit height lands on a different dash,
    /// which on a divided bank is most small changes. The widget's whole
    /// rectangle for a kind with no second axis.
    #[must_use]
    pub fn height_damage(
        &self,
        absolute: Rect,
        old: f32,
        new: f32,
        out: &mut [Rect; MAX_READING_RECTS],
    ) -> usize {
        let Kind::SegBar {
            value,
            segments,
            gap,
            track_shape,
            lights,
            vertical,
            ref profile,
            divisions,
            div_gap,
            ref edges,
            ref columns,
            ..
        } = *self
        else {
            out[0] = absolute;
            return 1;
        };
        let Some(bank) = Bank::new(absolute, segments, gap, divisions, div_gap, vertical)
            .and_then(|bank| bank.grouped(columns.group, columns.group_gap))
        else {
            // A bank that lays out to nothing draws nothing either way.
            return 0;
        };
        let clamp01 = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        let (old, new) = (clamp01(old), clamp01(new));
        let lit = lit_segments(clamp01(value), segments) as i32;
        // An unlit cell follows the height too when it is drawn only as far
        // as the lit ones stand.
        let follows = |i: i32| track_shape == TrackShape::Lit || bank::lights(lights, i, lit);

        // One rectangle per run of cells rather than one over the lot: a
        // bank cut to a curve stands at a different height in every cell,
        // and a single box over all of them is most of the widget again.
        let per = (bank.cells as usize).div_ceil(MAX_READING_RECTS) as i32;
        let mut n = 0;
        let mut first = 0;
        while first < bank.cells {
            let last = (first + per).min(bank.cells);
            // The cells in this run that changed, and the band they changed in.
            let (mut from, mut to) = (i32::MAX, i32::MIN);
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for i in first..last {
                if !follows(i) {
                    continue;
                }
                let cuts = columns.cuts(i);
                let band = if edges.is_empty() {
                    let stand = |tall| columns.stand(bank.envelope(profile, i), tall);
                    let was = bank.reach(profile, cuts, i, stand(old));
                    let now = bank.reach(profile, cuts, i, stand(new));
                    (was != now).then_some((was.min(now), was.max(now)))
                } else {
                    let envelope = bank::shaped(profile, i);
                    let (c0, c1) = bank.cell(i);
                    let (near, far) = bank.sides(edges, (c0 + c1) / 2.0);
                    let stand = |tall| columns.stand((far - near) * envelope, tall);
                    let (old, new) = (stand(old), stand(new));
                    // A solid cell standing its full height is drawn with
                    // no unlit piece under it, and its blended sides differ
                    // for that all the way across.
                    let full = |tall: f32| match track_shape {
                        TrackShape::Lit => false,
                        TrackShape::Envelope => tall >= 1.0,
                        TrackShape::Box => envelope * tall >= 1.0,
                    };
                    if bank.dashes_of(cuts) == 0 && full(old) != full(new) {
                        Some((0.0, bank.across))
                    } else {
                        bank.edged_change(edges, cuts, i, envelope * old, envelope * new)
                    }
                };
                let Some((low, high)) = band else {
                    continue;
                };
                from = from.min(i);
                to = to.max(i + 1);
                lo = lo.min(low);
                hi = hi.max(high);
            }
            if from < to {
                out[n] = bank.pixels(from, to, lo, hi);
                n += 1;
            }
            first = last;
        }
        n
    }
}
