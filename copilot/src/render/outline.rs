// SPDX-License-Identifier: GPL-3.0-only
//! Filling an outline given in pixels, by the even-odd rule.
//!
//! One scanline at a time: the outline's edges are crossed with the row, the
//! crossings sorted, and each pair bounds a span inside. Shared by the
//! `polygon` widget and by a pointer drawn from an outline of its own.

use crate::surface::outline::MOST_POINTS;
use crate::{Color, Rect, Surface};

use super::fill_rect;

/// The most edge crossings one scanline records.
///
/// Past it, crossings are dropped rather than allocated for: a shape with
/// more than this on one row is not a shape anyone drew on purpose.
pub(super) const MAX_CROSSINGS: usize = 64;

/// How many sub-rows a row is cut into for antialiasing a polygon.
const SUBROWS: u32 = 4;

/// How finely each sub-row's coverage is measured across a pixel.
const ACROSS: u32 = 16;

/// How many columns of coverage an antialiased polygon gathers at a time.
///
/// A whole row of a large panel would not fit on the stack.
const WINDOW: usize = 256;

/// The x positions where the polygon's edges cross the horizontal line at
/// `yc`, sorted, written into `out`. Returns how many there are.
pub(super) fn crossings(
    vertices: impl Fn(usize) -> (f32, f32),
    n: usize,
    yc: f32,
    out: &mut [f32; MAX_CROSSINGS],
) -> usize {
    let mut count = 0;
    for i in 0..n {
        let (ax, ay) = vertices(i);
        let (bx, by) = vertices((i + 1) % n);
        // A horizontal edge never crosses a horizontal line and would
        // divide by zero below.
        if ay == by {
            continue;
        }
        if (ay <= yc && by > yc) || (by <= yc && ay > yc) {
            // Worked out from the upper end whichever way the edge runs, so
            // an edge walked out and back crosses at one place exactly and
            // the two crossings enclose nothing.
            let ((tx, ty), (ux, uy)) = if ay < by {
                ((ax, ay), (bx, by))
            } else {
                ((bx, by), (ax, ay))
            };
            let x = tx + (yc - ty) / (uy - ty) * (ux - tx);
            if count < MAX_CROSSINGS {
                out[count] = x;
                count += 1;
            }
        }
    }
    // Insertion sort: `sort` allocates, and the buffer is short.
    for i in 1..count {
        let key = out[i];
        let mut j = i;
        while j > 0 && out[j - 1] > key {
            out[j] = out[j - 1];
            j -= 1;
        }
        out[j] = key;
    }
    count
}

/// Add to `cov`, which holds the columns from `left` up to `right`, how
/// much of each the span from `xa` to `xb` covers, out of [`ACROSS`].
fn cover(cov: &mut [u16; WINDOW], left: i32, right: i32, xa: f32, xb: f32) {
    let first = super::aa::floor_i(xa).max(left);
    let last = super::aa::ceil_i(xb).min(right);
    if first >= last {
        return;
    }
    let mut part = |from: i32, to: i32| {
        for x in from..to {
            let inside = (xb.min(x as f32 + 1.0) - xa.max(x as f32)).max(0.0);
            cov[(x - left) as usize] += (inside * ACROSS as f32 + 0.5) as u16;
        }
    };
    // The columns wholly inside the span, which is nearly all of a wide
    // one, are covered in full and need no measuring.
    let within = super::aa::ceil_i(xa).clamp(first, last);
    let beyond = super::aa::floor_i(xb).clamp(first, last);
    if within >= beyond {
        return part(first, last);
    }
    part(first, within);
    part(beyond, last);
    for c in &mut cov[(within - left) as usize..(beyond - left) as usize] {
        *c += ACROSS as u16;
    }
}

/// Fill the outline through `vertex(0)` to `vertex(n - 1)`, given in pixels,
/// inside `area`, using the even-odd rule.
pub(super) fn fill_outline<S: Surface + ?Sized>(
    surface: &mut S,
    area: Rect,
    vertex: impl Fn(usize) -> (f32, f32) + Copy,
    n: usize,
    color: Color,
    antialias: bool,
) {
    let Some(area) = super::clip(surface, area).and_then(|on| within(on, vertex, n)) else {
        return;
    };
    // Offered whole: a pointer is a handful of triangles to hardware, and
    // every pixel of its box tested here.
    if n <= MOST_POINTS {
        let mut points = [(0.0f32, 0.0f32); MOST_POINTS];
        for (i, slot) in points.iter_mut().enumerate().take(n) {
            *slot = vertex(i);
        }
        if surface.draw_outline(&points[..n], area, color, antialias) {
            return;
        }
        // Worked out once: every row asks for every corner several times.
        return scan(surface, area, |i| points[i], n, color, antialias);
    }
    scan(surface, area, vertex, n, color, antialias);
}

/// Fill the outline as [`fill_outline`] does, always a row at a time.
///
/// For a path that walks some of its edges twice to join several outlines
/// into one: rows fill it by the even-odd rule, and hardware offered it as
/// one simple outline would not.
pub(super) fn fill_scanned<S: Surface + ?Sized>(
    surface: &mut S,
    area: Rect,
    vertex: impl Fn(usize) -> (f32, f32) + Copy,
    n: usize,
    color: Color,
    antialias: bool,
) {
    if let Some(area) = super::clip(surface, area).and_then(|on| within(on, vertex, n)) {
        scan(surface, area, vertex, n, color, antialias);
    }
}

/// The part of `area` the outline can reach, or `None` when it reaches
/// none of it.
///
/// A small shape is usually drawn into a much larger clip, and every row
/// and column of the clip scanned for it costs as much as the shape itself.
fn within(area: Rect, vertex: impl Fn(usize) -> (f32, f32), n: usize) -> Option<Rect> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for i in 0..n {
        let (x, y) = vertex(i);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    // Held to the area before rounding: an outline far off the surface
    // would overflow the rounding, and the width after it.
    let left = super::aa::floor_i(x0.max(area.left() as f32));
    let top = super::aa::floor_i(y0.max(area.top() as f32));
    let right = super::aa::ceil_i(x1.min(area.right() as f32));
    let bottom = super::aa::ceil_i(y1.min(area.bottom() as f32));
    (right > left && bottom > top)
        .then(|| Rect::new(left, top, (right - left) as u32, (bottom - top) as u32))
}

/// Fill the outline through `vertex(0)` to `vertex(n - 1)` a row at a time,
/// inside `area`, which is on the surface.
fn scan<S: Surface + ?Sized>(
    surface: &mut S,
    area: Rect,
    vertex: impl Fn(usize) -> (f32, f32) + Copy,
    n: usize,
    color: Color,
    antialias: bool,
) {
    if antialias {
        let full = (SUBROWS * ACROSS) as f32;
        for y in area.top()..area.bottom() {
            let mut left = area.left();
            while left < area.right() {
                let right = (left as i64 + WINDOW as i64).min(area.right() as i64) as i32;
                let mut cov = [0u16; WINDOW];
                for s in 0..SUBROWS {
                    let yc = y as f32 + (2 * s + 1) as f32 / (2 * SUBROWS) as f32;
                    let mut xs = [0.0f32; MAX_CROSSINGS];
                    let count = crossings(vertex, n, yc, &mut xs);
                    for pair in xs[..count].as_chunks::<2>().0 {
                        cover(&mut cov, left, right, pair[0], pair[1]);
                    }
                }
                let mut run = super::aa::Run::new(surface, y);
                let cov = &cov[..(right - left) as usize];
                let whole = |c: &u16| u32::from(*c) >= SUBROWS * ACROSS;
                let mut i = 0;
                while let Some(&c) = cov.get(i) {
                    let x = left + i as i32;
                    // The inside of the shape, all one colour, in one piece.
                    let inside = cov[i..].iter().take_while(|c| whole(c)).count();
                    if inside > 1 {
                        run.solid(x, inside as u32, color);
                        i += inside;
                        continue;
                    }
                    if c == 0 {
                        run.flush();
                    } else if whole(&c) {
                        run.push(x, color);
                    } else {
                        run.push(x, super::aa::at_coverage(color, c as f32 / full));
                    }
                    i += 1;
                }
                run.flush();
                left = right;
            }
        }
        return;
    }

    for y in area.top()..area.bottom() {
        let mut xs = [0.0f32; MAX_CROSSINGS];
        let count = crossings(vertex, n, y as f32 + 0.5, &mut xs);
        // Each pair of sorted crossings bounds one span that is inside the
        // polygon under the even-odd rule.
        for pair in xs[..count].as_chunks::<2>().0 {
            // A pixel is in the span when its centre is: the first column
            // whose centre is at or past the crossing, up to the first
            // whose centre is past the far one.
            let x0 = super::aa::ceil_i(pair[0] - 0.5);
            let x1 = super::aa::ceil_i(pair[1] - 0.5);
            if x1 <= x0 {
                continue;
            }
            let span = Rect::new(x0, y, (x1 - x0) as u32, 1);
            if let Some(inter) = span.intersection(area)
                && !inter.is_empty()
            {
                fill_rect(surface, inter, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 800, 480);

    #[test]
    fn a_small_outline_is_scanned_over_its_own_box_and_not_the_whole_clip() {
        let corners = [(100.25, 40.5), (112.75, 42.0), (110.0, 61.5)];
        assert_eq!(
            within(AREA, |i| corners[i], 3),
            Some(Rect::new(100, 40, 13, 22))
        );
    }

    #[test]
    fn an_outline_off_the_clip_or_with_no_size_is_not_scanned_at_all() {
        let off = [(-90.0, 10.0), (-20.0, 10.0), (-20.0, 30.0)];
        assert_eq!(within(AREA, |i| off[i], 3), None);
        let far = [(1.0e30, 1.0e30), (2.0e30, 1.0e30), (2.0e30, 2.0e30)];
        assert_eq!(within(AREA, |i| far[i], 3), None);
        let nonsense = [(f32::NAN, f32::NAN); 3];
        assert_eq!(within(AREA, |i| nonsense[i], 3), None);
        assert_eq!(within(AREA, |_| (0.0, 0.0), 0), None);
    }

    #[test]
    fn an_outline_reaching_past_the_clip_is_cut_to_it() {
        let wide = [(-50.0, 470.0), (900.0, 470.0), (900.0, 600.0)];
        assert_eq!(
            within(AREA, |i| wide[i], 3),
            Some(Rect::new(0, 470, 800, 10))
        );
    }
}
