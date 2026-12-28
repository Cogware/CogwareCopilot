// SPDX-License-Identifier: GPL-3.0-only
//! The surface a widget is drawn into to find what it lights, and the blur
//! that spreads it.
//!
//! Light adds, so pixels landing in one cell are summed and a pixel painted
//! twice counts twice, up to the cell being full. The blur is a box run
//! three times each way, which is within a few percent of a Gaussian and
//! costs the same whatever its width.

use crate::widget::shadow::glow::{Layout, Work};
use crate::{Color, PixelFormat, Rect, Size, Surface};

/// What a cell holds when everything under it is fully lit.
pub(super) const FULL: u32 = 1 << 14;

/// The widest box one pass of the blur averages over.
const RING: usize = 16;

/// The cells that hold any light: the first and last column, then the first
/// and last row.
pub(super) type Lit = [usize; 4];

/// A picture's working cells, as somewhere to draw.
pub(super) struct Mask<'a> {
    cells: &'a mut [Work],
    layout: Layout,
    /// How far a sum is shifted down to fit a cell: nothing until a cell
    /// covers more than sixteen pixels a side.
    shift: u32,
    lit: Option<Lit>,
}

impl<'a> Mask<'a> {
    /// A mask over `cells`, which must be `layout`'s and dark wherever it
    /// is drawn on and as far past that as the blur reaches.
    pub(super) fn new(cells: &'a mut [Work], layout: Layout) -> Self {
        let most = u64::from(layout.scale).pow(2) * 255;
        Self {
            cells,
            layout,
            shift: most.ilog2().saturating_sub(15),
            lit: None,
        }
    }

    /// The row of cells pixel row `y` falls in, and `x` as a column of
    /// pixels, when both are on the picture.
    fn place(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        let row = y / self.layout.scale as usize;
        (row < self.layout.h as usize).then_some((row, x))
    }

    /// Add `count` pixels of `color` to the cell at `col` of `row`.
    fn light(&mut self, row: usize, col: usize, color: Color, count: u32) {
        let w = self.layout.w as usize;
        let a = u32::from(color.a);
        if a == 0 || col >= w {
            return;
        }
        let Some(cell) = self.cells.get_mut(row * w + col) else {
            return;
        };
        let ink = [
            u32::from(color.r) * a / 255,
            u32::from(color.g) * a / 255,
            u32::from(color.b) * a / 255,
            a,
        ];
        for (sum, part) in cell.iter_mut().zip(ink) {
            let more = (part * count) >> self.shift;
            *sum = (u32::from(*sum) + more).min(u32::from(u16::MAX)) as u16;
        }
        let [x0, x1, y0, y1] = self.lit.unwrap_or([col, col, row, row]);
        self.lit = Some([x0.min(col), x1.max(col), y0.min(row), y1.max(row)]);
    }

    /// Scale every sum to a share of [`FULL`], and say which cells are lit.
    pub(super) fn finish(self) -> Option<Lit> {
        let lit = self.lit?;
        let most = ((u64::from(self.layout.scale).pow(2) * 255) >> self.shift) as u32;
        // Eight fractional bits, which a sum of sixteen keeps inside 32.
        let unit = (FULL << 8) / most.max(1);
        for row in rows(self.cells, self.layout.w as usize, lit) {
            for cell in row {
                *cell = cell.map(|v| ((u32::from(v) * unit) >> 8).min(FULL) as u16);
            }
        }
        Some(lit)
    }
}

/// The cells of `lit`, a row at a time.
pub(super) fn rows<T>(cells: &mut [T], w: usize, lit: Lit) -> impl Iterator<Item = &mut [T]> {
    let [x0, x1, y0, y1] = lit;
    cells
        .chunks_exact_mut(w.max(1))
        .skip(y0)
        .take(y1 + 1 - y0)
        .filter_map(move |row| row.get_mut(x0..=x1))
}

impl Surface for Mask<'_> {
    fn size(&self) -> Size {
        Size {
            w: self.layout.w.saturating_mul(self.layout.scale),
            h: self.layout.h.saturating_mul(self.layout.scale),
        }
    }

    fn format(&self) -> PixelFormat {
        PixelFormat::Bgrx8888
    }

    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        let Some((row, x)) = self.place(x, y) else {
            return;
        };
        let scale = self.layout.scale as usize;
        let (mut at, end) = (x, x.saturating_add(count as usize));
        while at < end {
            let col = at / scale;
            let stop = ((col + 1) * scale).min(end);
            self.light(row, col, color, (stop - at) as u32);
            at = stop;
        }
    }

    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        self.blend_span(x, y, src);
    }

    // Taken whole, which spares a filled widget a call for every pixel.
    fn draw_rect(&mut self, rect: Rect, color: Color) -> bool {
        for y in rect.top()..rect.bottom() {
            self.fill_span(rect.left(), y, rect.size.w, color);
        }
        true
    }

    fn blend_span(&mut self, x: i32, y: i32, src: &[Color]) {
        let Some((row, x)) = self.place(x, y) else {
            return;
        };
        let scale = self.layout.scale as usize;
        let (mut col, mut within) = (x / scale, x % scale);
        for color in src {
            self.light(row, col, *color, 1);
            within += 1;
            if within == scale {
                (col, within) = (col + 1, 0);
            }
        }
    }

    // A pixel at a time, as a blended span is, so each is rounded alike.
    fn blend_run(&mut self, x: i32, y: i32, count: u32, color: Color) {
        crate::surface::blend_in_spans(self, x, y, count, color);
    }

    fn present(&mut self, _damage: Option<Rect>) {}
}

/// How many columns are blurred down the picture together: enough that the
/// rows are read along as they lie in memory, few enough to stand on the
/// stack.
const ABREAST: usize = 32;

/// What one cell of a box `n` wide is given of its sum, out of 65536.
fn share(n: usize) -> u32 {
    (65536 + n as u32 / 2) / n as u32
}

/// One channel's part of `sum`, which is of cells sharing it by `share`.
fn averaged(sum: u32, share: u32) -> u16 {
    // Cells are at most `FULL` and a box at most `RING` of them, so the
    // product stays inside 32 bits; said outright, because a checked one is
    // not vectorised.
    (sum.wrapping_mul(share).wrapping_add(32768) >> 16) as u16
}

/// `sum` with `leaving` taken out and `incoming` put in.
fn slid(sum: u32, incoming: u16, leaving: u16) -> u32 {
    // What leaves was put in before it, so the sum never goes below
    // nothing; said outright for the same reason.
    sum.wrapping_add(u32::from(incoming))
        .wrapping_sub(u32::from(leaving))
}

/// Average each cell of `line` with the `r` before and after it. Past
/// either end counts as dark.
fn across(line: &mut [Work], r: usize) {
    let n = 2 * r + 1;
    let share = share(n);
    let mut ring = [[0u16; 4]; RING];
    let mut sum = [0u32; 4];
    let mut slot = 0;
    for i in 0..line.len() + r {
        let incoming = line.get(i).copied().unwrap_or([0; 4]);
        let at = slot;
        slot = if slot + 1 == n { 0 } else { slot + 1 };
        // A dark stretch, which most of a sparse picture is, is left alone:
        // with nothing in the sum there is nothing in the ring either.
        if incoming == [0; 4] && sum == [0; 4] {
            continue;
        }
        let leaving = core::mem::replace(&mut ring[at], incoming);
        sum = core::array::from_fn(|c| slid(sum[c], incoming[c], leaving[c]));
        // Written `r` behind what is read, so no cell is read after it is
        // overwritten.
        if let Some(cell) = i.checked_sub(r).and_then(|j| line.get_mut(j)) {
            *cell = sum.map(|s| averaged(s, share));
        }
    }
}

/// Average each cell of `within` with the `r` above and below it. Past
/// either end counts as dark.
fn down(cells: &mut [Work], w: usize, within: Lit, r: usize) {
    let [left, right, top, bottom] = within;
    let rows = bottom + 1 - top;
    let n = 2 * r + 1;
    let share = share(n);
    let mut from = left;
    while from <= right {
        let abreast = (right + 1 - from).min(ABREAST);
        // Channel after channel with no cell between them, which is the
        // shape of loop that is vectorised.
        let mut ring = [[0u16; 4 * ABREAST]; RING];
        let mut sum = [0u32; 4 * ABREAST];
        let mut slot = 0;
        for i in 0..rows + r {
            let held = &mut ring[slot][..4 * abreast];
            slot = if slot + 1 == n { 0 } else { slot + 1 };
            let start = (top + i) * w + from;
            match cells.get(start..start + abreast).filter(|_| i < rows) {
                Some(incoming) => {
                    let incoming = incoming.as_flattened();
                    for ((sum, held), part) in sum.iter_mut().zip(held).zip(incoming) {
                        *sum = slid(*sum, *part, *held);
                        *held = *part;
                    }
                }
                None => {
                    for (sum, held) in sum.iter_mut().zip(held) {
                        *sum = slid(*sum, 0, *held);
                        *held = 0;
                    }
                }
            }
            // Written `r` behind what is read, so no row is read after it
            // is overwritten.
            let Some(start) = i.checked_sub(r).map(|j| (top + j) * w + from) else {
                continue;
            };
            if let Some(out) = cells.get_mut(start..start + abreast) {
                for (part, sum) in out.as_flattened_mut().iter_mut().zip(&sum) {
                    *part = averaged(*sum, share);
                }
            }
        }
        from += abreast;
    }
}

/// Blur `cells`, laid out as `layout` and lit only within `lit`, returning
/// the cells lit afterwards.
pub(super) fn blur(cells: &mut [Work], layout: Layout, lit: Lit) -> Lit {
    let (w, h) = (layout.w as usize, layout.h as usize);
    let reach = layout.reach as usize;
    let [x0, x1, y0, y1] = lit;
    let (x0, x1) = (x0.saturating_sub(reach), (x1 + reach).min(w - 1));
    let (y0, y1) = (y0.saturating_sub(reach), (y1 + reach).min(h - 1));
    // Three boxes whose widths add up to the reach, the widest first.
    let boxes = [2, 1, 0].map(|i| ((reach + i) / 3).min((RING - 1) / 2));
    for r in boxes.into_iter().filter(|r| *r > 0) {
        for line in rows(cells, w, [x0, x1, lit[2], lit[3]]) {
            across(line, r);
        }
    }
    for r in boxes.into_iter().filter(|r| *r > 0) {
        down(cells, w, [x0, x1, y0, y1], r);
    }
    [x0, x1, y0, y1]
}
