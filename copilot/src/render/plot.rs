// SPDX-License-Identifier: GPL-3.0-only
//! Plotted series: a polyline and the chart built on it.
//!
//! Both take their coordinates as fractions of the widget's box rather than
//! pixels. A tachometer's power curve is the same curve whether it is drawn
//! across a 320-pixel panel or a 1080-pixel one, and a scene file that said
//! pixels would have to be rewritten for every display it ran on.
//!
//! Nothing here allocates: points are mapped as they are walked, and scanline
//! crossings and coverage live in fixed buffers on the stack.

use crate::widget::Newest;
use crate::widget::outline::Outline;
use crate::{Color, Point, Rect, Surface};

use super::draw::clamp01;
use super::fill_rect;
use super::shape::line;

/// Draw connected line segments from normalised coordinates mapped into `at`.
///
/// `closed` joins the last point to the first, and is ignored below three
/// points where it would only double an existing segment.
#[allow(clippy::too_many_arguments)] // A stroke is its points, width, colour, closure and finish.
pub fn polyline<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    points: &[(f32, f32)],
    width: u32,
    color: Color,
    color_to: Color,
    closed: bool,
    antialias: bool,
) {
    // Centred on its path, so half its width and a soft edge overhang.
    let reach = (width / 2).saturating_add(1).min(i32::MAX as u32) as i32;
    if at.is_empty() || at.inset(-reach).intersection(clip).is_none() {
        return;
    }
    if points.len() < 2 {
        return;
    }
    let segment = |surface: &mut S, a: Point, b: Point, c: Color| {
        if antialias {
            let m = |p: Point| (p.x as f32 + 0.5, p.y as f32 + 0.5);
            super::aa::line(surface, clip, m(a), m(b), width.max(1) as f32, c, true);
        } else {
            line(surface, a, b, width, c, clip);
        }
    };

    // Along the path rather than per segment, so an uneven curve changes
    // colour at an even rate instead of racing through its short hops. Walked
    // twice -- once to total it, once to draw -- because there is nowhere to
    // keep the running lengths.
    let flat = color == color_to;
    let total = if flat { 0 } else { walk(at, points, closed) };
    let mut run = 0i64;

    let draw = |surface: &mut S, a: Point, b: Point, run: &mut i64| {
        let c = if flat {
            color
        } else {
            // The middle of the segment, not its start: a segment coloured by
            // where it begins ends on the wrong side of the ramp, and the last
            // one never reaches the far colour at all.
            let half = span(a, b) / 2;
            let c = super::gradient::mix(color, color_to, (*run + half) as i32, total as i32);
            *run += span(a, b);
            c
        };
        segment(surface, a, b, c);
    };

    for pair in points.windows(2) {
        let a = map(at, pair[0].0, pair[0].1);
        let b = map(at, pair[1].0, pair[1].1);
        draw(surface, a, b, &mut run);
    }
    // Two points closed would be the same segment drawn back over itself.
    if closed && points.len() >= 3 {
        let last = points[points.len() - 1];
        let first = points[0];
        let (a, b) = (map(at, last.0, last.1), map(at, first.0, first.1));
        draw(surface, a, b, &mut run);
    }
}

/// How long the segment from `a` to `b` is, in whole pixels.
///
/// An integer root, because `core` has no `sqrt` for floats and a ramp only
/// needs the proportions.
fn span(a: Point, b: Point) -> i64 {
    let dx = i64::from(b.x - a.x);
    let dy = i64::from(b.y - a.y);
    (dx * dx + dy * dy).isqrt()
}

/// The whole length of the path, which is what the ramp is measured against.
fn walk(at: Rect, points: &[(f32, f32)], closed: bool) -> i64 {
    let mut total = 0;
    for pair in points.windows(2) {
        total += span(map(at, pair[0].0, pair[0].1), map(at, pair[1].0, pair[1].1));
    }
    if closed && points.len() >= 3 {
        let last = points[points.len() - 1];
        let first = points[0];
        total += span(map(at, last.0, last.1), map(at, first.0, first.1));
    }
    // A path of zero length still has to divide by something.
    total.max(1)
}

/// Which of a chart's two colours a band is being asked for.
///
/// The line and the area band separately: the area is usually a dark version
/// of the line, and one shared band colour would turn it bright at the
/// threshold.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Band {
    /// The line along the top of the series.
    Stroke,
    /// The area beneath it.
    Fill,
}

impl Band {
    /// Whichever of the pair this band wants.
    const fn pick(self, stroke: Color, fill: Color) -> Color {
        match self {
            Self::Stroke => stroke,
            Self::Fill => fill,
        }
    }
}

/// Everything a chart draws beyond the series itself.
///
/// A struct for the reason [`super::Resources`] is one: the signature would
/// otherwise grow every time the scene format learns another thing a trace
/// can do.
#[derive(Clone, Copy)]
pub struct ChartStyle {
    /// Thickness of the line along the top of the series.
    pub width: u32,
    /// Colour of that line.
    pub stroke: Color,
    /// Colour of the area beneath it.
    pub fill: Color,
    /// Samples at or past this fraction take the caution colours.
    pub warn: f32,
    /// The line's colour there.
    pub warn_stroke: Color,
    /// The area's colour there.
    pub warn_fill: Color,
    /// Samples at or past this fraction take the danger colours.
    pub danger: f32,
    /// The line's colour there.
    pub danger_stroke: Color,
    /// The area's colour there.
    pub danger_fill: Color,
    /// What the oldest sample fades towards, if anything.
    pub fade_to: Option<Color>,
    /// Which end the newest sample is at.
    pub newest: Newest,
}

impl ChartStyle {
    /// The colour a sample of `v` takes, `age` steps back out of `span`.
    ///
    /// Two gradients meeting: the bands say what a reading means and the fade
    /// says how long ago it was.
    fn colour(self, band: Band, v: f32, age: i32, span: i32) -> Color {
        let banded = if v >= self.danger {
            band.pick(self.danger_stroke, self.danger_fill)
        } else if v >= self.warn {
            band.pick(self.warn_stroke, self.warn_fill)
        } else {
            band.pick(self.stroke, self.fill)
        };
        match self.fade_to {
            // `span - age` so the newest sample is the undiluted colour.
            Some(old) => super::gradient::mix(old, banded, span - age, span),
            None => banded,
        }
    }
}

/// Draw `values` as a filled area with a stroke along its top edge.
///
/// Each value is a fraction of the box's height; out-of-range and NaN values
/// are clamped.
pub fn chart<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    values: &[f32],
    style: ChartStyle,
    antialias: bool,
) {
    if at.is_empty() || at.intersection(clip).is_none() {
        return;
    }
    if values.is_empty() {
        return;
    }

    let w = at.size.w as i32;
    let n = values.len();
    // How far along the series a fraction of the width lands. The newest
    // sample sits at whichever end the chart says, so the history runs the
    // other way and one flip here turns the whole picture round.
    let along = |t: f32| match style.newest {
        Newest::Right => t,
        Newest::Left => 1.0 - t,
    };

    // Column by column, so the area follows the interpolated value at every
    // pixel rather than stepping between sample points.
    if !style.fill.is_transparent() {
        let left = at.left();
        let right = at.right();
        let bottom = at.bottom();

        for x in left..right {
            let col_frac = if w > 1 {
                ((x - left) as f32) / (w - 1) as f32
            } else {
                0.0
            };
            let pos = if n == 1 {
                0.0
            } else {
                along(col_frac) * (n - 1) as f32
            };

            let idx = pos as usize;
            let frac = pos - idx as f32;

            let v0 = clamp01(values[idx.min(n - 1)]);
            let v1 = if idx + 1 < n {
                clamp01(values[idx + 1])
            } else {
                v0
            };
            let interp = v0 + (v1 - v0) * frac;
            // Age is counted along the series, not across the box, so a
            // chart drawn right to left fades the same samples either way.
            let colour = style.colour(
                Band::Fill,
                interp,
                (n - 1) as i32 - idx as i32,
                (n - 1).max(1) as i32,
            );
            if colour.is_transparent() {
                continue;
            }

            // A value of zero is the bottom of the box and one the top, hence
            // the inverted fraction.
            if antialias {
                // The column's top lands at a fraction of a pixel, so the
                // filled area follows the curve rather than a staircase of
                // it.
                let h = (at.size.h as i32 - 1).max(0) as f32;
                let top = at.top() as f32 + (1.0 - clamp01(interp)) * h;
                super::aa::frac_rect(
                    surface,
                    clip,
                    x as f32,
                    top,
                    x as f32 + 1.0,
                    bottom as f32,
                    colour,
                    true,
                );
                continue;
            }
            let y = map(at, 0.0, 1.0 - clamp01(interp)).y;

            let col_rect = Rect::new(x, y, 1, (bottom - y).max(0) as u32);
            if let Some(inter) = col_rect.intersection(clip)
                && !inter.is_empty()
            {
                fill_rect(surface, inter, colour);
            }
        }
    }

    // The stroke goes on top, or the fill would bleed over its upper pixels.
    if !style.stroke.is_transparent() && n >= 2 {
        let span = (n - 1) as i32;
        let mut prev: Option<Point> = None;
        // `n >= 2` above, so the divisor is never zero.
        for (i, &v) in values.iter().enumerate() {
            let t = i as f32 / (n - 1) as f32;
            let pt = map(at, along(t), 1.0 - clamp01(v));

            if let Some(p) = prev {
                // The segment takes the colour of the sample it arrives at,
                // so the band changes where the trace crosses the threshold
                // rather than one sample after it.
                let colour = style.colour(Band::Stroke, v, span - i as i32, span.max(1));
                if !colour.is_transparent() {
                    if antialias {
                        let c = |p: Point| (p.x as f32 + 0.5, p.y as f32 + 0.5);
                        super::aa::line(
                            surface,
                            clip,
                            c(p),
                            c(pt),
                            style.width.max(1) as f32,
                            colour,
                            true,
                        );
                    } else {
                        line(surface, p, pt, style.width, colour, clip);
                    }
                }
            }
            prev = Some(pt);
        }
    }
}

/// Turn a pair of normalised fractions into a pixel inside `at`.
fn map(at: Rect, fx: f32, fy: f32) -> Point {
    // `w - 1` rather than `w`: a fraction of 1.0 means the last pixel inside
    // the box, not the first one past its exclusive right edge.
    let w = (at.size.w as i32 - 1).max(0) as f32;
    let h = (at.size.h as i32 - 1).max(0) as f32;
    Point {
        x: at.left() + (clamp01(fx) * w) as i32,
        y: at.top() + (clamp01(fy) * h) as i32,
    }
}

/// Fill a polygon defined by normalised vertices, clipped to the damage
/// region, using the even-odd rule.
pub fn polygon<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    points: &[(f32, f32)],
    color: Color,
    antialias: bool,
) {
    let sharp = Outline::boxed(0);
    fill_points(surface, at, clip, points, &sharp, color, antialias);
}

/// Fill `outline` in the box `at`: its points, or the box itself when it
/// has none, with each corner cut as the outline says.
pub fn shape<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    outline: &Outline,
    color: Color,
    antialias: bool,
) {
    if !outline.is_box() {
        fill_points(
            surface,
            at,
            clip,
            &outline.points,
            outline,
            color,
            antialias,
        );
        return;
    }
    let Some(area) = at.intersection(clip).filter(|a| !a.is_empty()) else {
        return;
    };
    if color.is_transparent() {
        return;
    }
    // Edge to edge, so that cutting the corners of a box loses the corners
    // and not a row and a column as well.
    let corners = box_corners(at);
    fill_rounded(
        surface,
        (at, area),
        |i| corners[i],
        4,
        outline,
        color,
        antialias,
    );
}

/// The corners of `at` in pixels, clockwise from its top-left.
pub(super) fn box_corners(at: Rect) -> [(f32, f32); 4] {
    let (l, t, r, b) = (
        at.left() as f32,
        at.top() as f32,
        at.right() as f32,
        at.bottom() as f32,
    );
    [(l, t), (r, t), (r, b), (l, b)]
}

/// Fill the polygon through `points`, finished as `outline` says.
fn fill_points<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    points: &[(f32, f32)],
    outline: &Outline,
    color: Color,
    antialias: bool,
) {
    if color.is_transparent() || points.len() < 3 {
        return;
    }
    let Some(area) = at.intersection(clip) else {
        return;
    };
    if area.is_empty() {
        return;
    }
    let n = points.len();

    if antialias {
        // Vertices at the same places the aliased path puts them, but not
        // rounded to pixels on the way.
        let w = (at.size.w as i32 - 1).max(0) as f32;
        let h = (at.size.h as i32 - 1).max(0) as f32;
        let vertex = |i: usize| {
            let (fx, fy) = points[i];
            (
                at.left() as f32 + clamp01(fx) * w,
                at.top() as f32 + clamp01(fy) * h,
            )
        };
        fill_rounded(surface, (at, area), vertex, n, outline, color, true);
        return;
    }

    let vertex = |i: usize| {
        let p = map(at, points[i].0, points[i].1);
        (p.x as f32, p.y as f32)
    };
    fill_rounded(surface, (at, area), vertex, n, outline, color, false);
}

/// Fill what `area` covers of an outline given in pixels, finished as
/// `outline` says in the box `at`.
pub(super) fn fill_rounded<S: Surface + ?Sized>(
    surface: &mut S,
    (at, area): (Rect, Rect),
    vertex: impl Fn(usize) -> (f32, f32) + Copy,
    n: usize,
    outline: &Outline,
    color: Color,
    antialias: bool,
) {
    match super::corner::finished(vertex, n, outline, at) {
        Some(round) => super::outline::fill_outline(
            surface,
            area,
            |i| round.at(i),
            round.len(),
            color,
            antialias,
        ),
        None => super::outline::fill_outline(surface, area, vertex, n, color, antialias),
    }
}

#[cfg(test)]
mod chart_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod poly_tests;
