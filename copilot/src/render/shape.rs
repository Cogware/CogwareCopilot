// SPDX-License-Identifier: GPL-3.0-only
//! Lines, circles and discs.
//!
//! All integer: no float maths anywhere, because the core crate has none to
//! reach for. Bresenham for lines, midpoint for circles, and a square root
//! per row for discs.
//!
//! Every one of these clips before it writes rather than relying on the
//! surface to reject what falls outside. A widget drawn during a partial
//! repaint has to stay inside its damage rectangle, which is a tighter
//! bound than the surface.

use crate::trig::isqrt;
use crate::{Color, Point, Rect, Surface};

use super::fill_rect;

/// The largest radius `circle` and `disc` will honour.
///
/// `disc` squares the radius and 32767² is the last square that fits an
/// `i32`; both also walk it a step at a time, so an unclamped `i32::MAX`
/// would never finish.
const MAX_RADIUS: i32 = 32_767;

/// The most steps `line` takes inside the clip, so a clip or a width too
/// large to be a real one still terminates.
const MAX_LINE_STEPS: u32 = 1_000_000;

/// Draw a `width`-pixel line from `a` to `b`.
///
/// Integer Bresenham, plotting a `width`-square at each step. A `width` below
/// one still draws a single-pixel line.
pub fn line<S: Surface + ?Sized>(
    surface: &mut S,
    a: Point,
    b: Point,
    width: u32,
    color: Color,
    clip: Rect,
) {
    // i64 throughout the error term: a caller may hand us coordinates a whole
    // i32 apart, and both the difference and the doubling below overflow i32
    // long before the line leaves the clip.
    let dx = (i64::from(b.x) - i64::from(a.x)).abs();
    let dy = -(i64::from(b.y) - i64::from(a.y)).abs();
    let sx = if a.x < b.x { 1 } else { -1 };
    let sy = if a.y < b.y { 1 } else { -1 };
    let w = width.max(1);
    let half = (w / 2) as i32;

    // A square plotted outside the clip grown by the width on every side
    // cannot reach into it, so only the part of the walk inside that matters.
    let grow = i64::from(w);
    let xs = Axis {
        from: i64::from(a.x),
        forward: sx > 0,
        lo: i64::from(clip.left()) - grow,
        hi: i64::from(clip.right()) + grow,
    };
    let ys = Axis {
        from: i64::from(a.y),
        forward: sy > 0,
        lo: i64::from(clip.top()) - grow,
        hi: i64::from(clip.bottom()) + grow,
    };
    let Some((nx, ny, mut err)) = enter(dx, -dy, xs, ys) else {
        return;
    };
    // Both counts are at most the distance between two `i32`s, taken towards
    // `b`, so neither sum leaves the range the endpoints span.
    let mut x = (i64::from(a.x) + i64::from(sx) * nx) as i32;
    let mut y = (i64::from(a.y) + i64::from(sy) * ny) as i32;

    for _ in 0..MAX_LINE_STEPS {
        // The walk never turns back, so once past the far side it is done.
        if xs.past(x) || ys.past(y) {
            break;
        }
        let r = Rect::new(x.saturating_sub(half), y.saturating_sub(half), w, w);
        if let Some(v) = r.intersection(clip) {
            fill_rect(surface, v, color);
        }

        if x == b.x && y == b.y {
            break;
        }

        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x = x.saturating_add(sx);
        }
        if e2 <= dx {
            err += dx;
            y = y.saturating_add(sy);
        }
    }
}

/// One axis of a line's walk: where it starts, which way it goes, and the
/// inclusive span outside which nothing it plots can show.
#[derive(Clone, Copy)]
struct Axis {
    from: i64,
    forward: bool,
    lo: i64,
    hi: i64,
}

impl Axis {
    /// How many steps from the start reach the span, zero if already there.
    fn until_inside(self) -> i64 {
        let gap = if self.forward {
            self.lo - self.from
        } else {
            self.from - self.hi
        };
        gap.max(0)
    }

    /// Whether `v` is beyond the span in the direction of travel.
    fn past(self, v: i32) -> bool {
        if self.forward {
            i64::from(v) > self.hi
        } else {
            i64::from(v) < self.lo
        }
    }
}

/// The state of `line`'s walk where it first reaches both spans, as steps
/// taken in x, steps taken in y and the error term, or `None` if it never does.
///
/// Exactly the state stepping there would have left, so the pixels that
/// follow are the ones an unclipped walk draws.
fn enter(dx: i64, dy: i64, xs: Axis, ys: Axis) -> Option<(i64, i64, i64)> {
    // The major axis moves on every step and the minor one follows it to the
    // nearest pixel, so the walk's position is a function of the step count.
    let steep = dy > dx;
    let (major, minor) = if steep { (dy, dx) } else { (dx, dy) };
    let (need_major, need_minor) = if steep {
        (ys.until_inside(), xs.until_inside())
    } else {
        (xs.until_inside(), ys.until_inside())
    };
    if need_major > major || need_minor > minor {
        return None;
    }
    // Both deltas and both needs are below 2^32 from here on, so every
    // product below fits a u64.
    let (major, minor) = (major as u64, minor as u64);
    let (need_major, need_minor) = (need_major as u64, need_minor as u64);

    // The minor axis has taken `t` steps once `2 * minor * k + major` reaches
    // `2 * major * t`. Divided in two parts, because the whole numerator can
    // pass 2^64.
    let for_minor = if need_minor == 0 {
        0
    } else {
        let whole = (need_minor - 1) * major;
        whole / minor + (2 * (whole % minor) + major).div_ceil(2 * minor)
    };
    let k = need_major.max(for_minor);
    if k == 0 {
        return Some((0, 0, dx - dy));
    }
    if k > major {
        return None;
    }

    let (q, r) = ((minor * k) / major, (minor * k) % major);
    let up = u64::from(2 * r >= major);
    let (k, across, r) = (k as i64, (q + up) as i64, r as i64);
    // The error term is `dx - dy + ny * dx - nx * dy`, which in terms of the
    // remainder never leaves the range of the two deltas.
    Some(if steep {
        (across, k, dx - dy + r - up as i64 * dy)
    } else {
        (k, across, dx - dy + up as i64 * dx - r)
    })
}

/// Draw the outline of a circle centred on `c` with radius `r`.
///
/// Integer midpoint circle, plotting a `width`-square at each of the eight
/// symmetric points. A radius of zero or less draws nothing.
pub fn circle<S: Surface + ?Sized>(
    surface: &mut S,
    c: Point,
    r: i32,
    width: u32,
    color: Color,
    clip: Rect,
) {
    if r <= 0 {
        return;
    }
    let r = r.min(MAX_RADIUS);

    let w = width.max(1);
    let half = (w / 2) as i32;

    let mut x = r;
    let mut y = 0;
    let mut err = 0;

    while x >= y {
        let points = [
            (c.x.saturating_add(x), c.y.saturating_add(y)),
            (c.x.saturating_add(y), c.y.saturating_add(x)),
            (c.x.saturating_sub(y), c.y.saturating_add(x)),
            (c.x.saturating_sub(x), c.y.saturating_add(y)),
            (c.x.saturating_sub(x), c.y.saturating_sub(y)),
            (c.x.saturating_sub(y), c.y.saturating_sub(x)),
            (c.x.saturating_add(y), c.y.saturating_sub(x)),
            (c.x.saturating_add(x), c.y.saturating_sub(y)),
        ];

        for (px, py) in points {
            let r = Rect::new(px.saturating_sub(half), py.saturating_sub(half), w, w);
            if let Some(v) = r.intersection(clip) {
                fill_rect(surface, v, color);
            }
        }

        y += 1;
        if err <= 0 {
            err += 2 * y + 1;
        } else {
            x -= 1;
            err += 2 * (y - x) + 1;
        }
    }
}

/// Fill a disc centred on `c` with radius `r`.
///
/// One span per row, the half-width from an integer square root. A radius of
/// zero or less draws nothing.
pub fn disc<S: Surface + ?Sized>(surface: &mut S, c: Point, r: i32, color: Color, clip: Rect) {
    if r <= 0 {
        return;
    }
    let r = r.min(MAX_RADIUS);

    let r2 = r * r;

    for dy in -r..=r {
        let half_w = isqrt(r2 - dy * dy);
        let row = Rect::new(
            c.x.saturating_sub(half_w),
            c.y.saturating_add(dy),
            (2 * half_w + 1) as u32,
            1,
        );
        if let Some(v) = row.intersection(clip) {
            fill_rect(surface, v, color);
        }
    }
}

#[cfg(test)]
mod tests;
