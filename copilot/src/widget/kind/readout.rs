// SPDX-License-Identifier: GPL-3.0-only
//! How a readout's text falls into its cells.
//!
//! Shared by the renderer and the damage tracker, so that which cell a digit
//! lands in is decided once: a tracker laying the text out for itself would
//! repaint the cell beside the one that changed.

use crate::Rect;

mod bars;
pub use bars::{Bars, SegStyle};

/// The segments `ch` lights, one bit each from the top bar clockwise, with
/// the middle bar last. A character seven bars cannot form lights none.
#[must_use]
pub fn segments(ch: char) -> u8 {
    match ch {
        '0' | 'O' => 0x3F,
        '1' | 'I' => 0x06,
        '2' => 0x5B,
        '3' => 0x4F,
        '4' => 0x66,
        '5' | 'S' => 0x6D,
        '6' => 0x7D,
        '7' => 0x07,
        '8' => 0x7F,
        '9' => 0x6F,
        '-' => 0x40,
        '_' => 0x08,
        // A letter with one seven-bar shape takes it in either case; only
        // C, H, O and U have a capital and a small form to tell apart.
        'A' | 'a' => 0x77,
        'B' | 'b' => 0x7C,
        'C' => 0x39,
        'c' => 0x58,
        'D' | 'd' => 0x5E,
        'E' | 'e' => 0x79,
        'F' | 'f' => 0x71,
        'G' | 'g' => 0x3D,
        'H' => 0x76,
        'h' => 0x74,
        'J' | 'j' => 0x1E,
        'L' | 'l' => 0x38,
        'N' | 'n' => 0x54,
        'o' => 0x5C,
        'P' | 'p' => 0x73,
        'R' | 'r' => 0x50,
        'T' | 't' => 0x78,
        'U' => 0x3E,
        'u' => 0x1C,
        'Y' | 'y' => 0x6E,
        _ => 0x00,
    }
}

/// One cell of a readout: a digit, and whether its decimal point is lit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    /// The character whose segments this cell lights.
    pub glyph: char,
    /// Whether the point after this digit is lit.
    pub point: bool,
}

/// A cell with nothing lit.
pub const BLANK: Cell = Cell {
    glyph: ' ',
    point: false,
};

/// The most cells a readout is built from at once.
///
/// Not a limit on what a caller may pass: overflowing this does what
/// overflowing the field does, and keeps the low-order end.
pub const MAX_CELLS: usize = 16;

/// Lay `text` out into `out`, returning how many cells were written.
///
/// A `.` attaches to the digit before it, and one with no digit before it gets
/// a blank cell to sit on, so `.5` is two cells. Fills a caller's array rather
/// than returning a `Vec` because this runs once per readout per frame.
pub fn cells_into(text: &str, out: &mut [Cell; MAX_CELLS]) -> usize {
    let mut n: usize = 0;
    for c in text.chars() {
        // A point folds into the cell before it, the one case that does not
        // advance the count.
        if c == '.'
            && let Some(last) = n.checked_sub(1)
            && !out[last].point
        {
            out[last].point = true;
            continue;
        }
        let cell = if c == '.' {
            Cell {
                point: true,
                ..BLANK
            }
        } else {
            Cell { glyph: c, ..BLANK }
        };
        if n == MAX_CELLS {
            // Past the end, keep shifting: the low-order digits are the ones
            // that still move.
            out.rotate_left(1);
            out[MAX_CELLS - 1] = cell;
        } else {
            out[n] = cell;
            n += 1;
        }
    }
    n
}

/// A readout's text laid into a field of cells.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// How many cells the field has.
    pub cells: usize,
    /// How many of those, at the left, are blank padding.
    lead: usize,
    /// Where in the laid-out text the first shown cell is.
    first: usize,
    /// One past the last shown cell.
    end: usize,
}

impl Field {
    /// Lay `text` into `buf` for a field of `digits` cells, zero sizing it to
    /// the text. `None` for a readout with nothing to show.
    ///
    /// Right-aligned, keeping the low-order digits when the value has
    /// outgrown the field: a number too big for its display is a scene that
    /// needs a wider one, and the last digits are the ones that still move.
    #[must_use]
    pub fn of(text: &str, digits: u32, buf: &mut [Cell; MAX_CELLS]) -> Option<Self> {
        let written = cells_into(text, buf);
        let cells = match digits {
            0 => written,
            d => d as usize,
        };
        if cells == 0 {
            return None;
        }
        let first = written.saturating_sub(cells);
        Some(Self {
            cells,
            lead: cells - (written - first),
            first,
            end: written,
        })
    }

    /// What cell `i` of the field shows. The blank cells are the leading
    /// ones, so a short number sits at the right-hand end where a reader
    /// expects the units digit.
    #[must_use]
    pub fn cell(&self, buf: &[Cell; MAX_CELLS], i: usize) -> Cell {
        i.checked_sub(self.lead)
            .and_then(|j| buf[self.first..self.end].get(j))
            .copied()
            .unwrap_or(BLANK)
    }

    /// Whether any shown cell lights its point, which is what makes every
    /// cell draw an unlit one.
    #[must_use]
    pub fn any_point(&self, buf: &[Cell; MAX_CELLS]) -> bool {
        buf[self.first..self.end].iter().any(|c| c.point)
    }
}

/// Write into `out` what the bars and points that differ between the two
/// cells `cell` gives for each of `changed` can paint, in a readout at `at`,
/// and return how many rectangles that is: one a bar while they fit, one a
/// cell while those do, and none when neither does.
pub(super) fn changed_bars(
    bars: Bars,
    at: Rect,
    changed: core::ops::RangeInclusive<usize>,
    cell: impl Fn(usize) -> (Cell, Cell),
    out: &mut [Rect],
) -> usize {
    // What bar `bit` of cell `i` can paint, the point counting as an eighth.
    let reach = |i: usize, bit: usize| {
        let x = bars.cell_left(at.left(), i);
        match bit {
            7 => bars.point(x, at.top()),
            _ => bars.reach(x, at.top(), bit),
        }
    };
    let differing = |i: usize| {
        let (was, now) = cell(i);
        let bits = segments(was.glyph) ^ segments(now.glyph);
        let bits = bits | (u8::from(was.point != now.point) << 7);
        (0..8).filter(move |bit| bits & (1 << bit) != 0)
    };
    let every = || {
        changed
            .clone()
            .flat_map(|i| differing(i).map(move |bit| (i, bit)))
    };
    if every().count() <= out.len() {
        return every()
            .zip(out.iter_mut())
            .map(|((i, bit), slot)| *slot = reach(i, bit))
            .count();
    }
    let cells = || changed.clone().filter(|i| differing(*i).next().is_some());
    if cells().count() > out.len() {
        return 0;
    }
    cells()
        .zip(out.iter_mut())
        .map(|(i, slot)| {
            let all = differing(i).map(|bit| reach(i, bit));
            *slot = all.reduce(Rect::union).unwrap_or(Rect::ZERO);
        })
        .count()
}
