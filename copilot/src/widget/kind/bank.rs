// SPDX-License-Identifier: GPL-3.0-only
//! Where the cells of a segmented bank fall.
//!
//! The renderer draws from this and the damage tracker measures from it. They
//! share one copy because a tracker working from its own arithmetic would mark
//! a slightly different rectangle from the one that was painted, and the
//! difference is a stale edge left on the glass.

use crate::Rect;

use super::{Lights, MAX_SEGMENTS};

/// The most places [`Bank::bends`] finds in one cell.
pub const BENDS: usize = 2 * KNOTS + 2;

mod columns;
mod edges;
pub use columns::{Columns, MAX_DASHES, MAX_PATTERNS};
pub use edges::{Edges, KNOTS};

fn clamp01(v: f32) -> f32 {
    if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) }
}

/// How far across its box cell `i` reaches, as a fraction.
///
/// An empty profile fills every cell, which is a plain bargraph; a profile
/// cuts the row to a curve, the way segments follow one printed on a lens.
#[must_use]
pub fn shaped(profile: &[f32], i: i32) -> f32 {
    if profile.is_empty() {
        return 1.0;
    }
    let Ok(idx) = usize::try_from(i) else {
        return 1.0;
    };
    // A cell past the end of the profile keeps the last value rather than
    // collapsing: a short profile is an unfinished one, not a request for a
    // gauge that stops halfway.
    let f = profile
        .get(idx)
        .or_else(|| profile.last())
        .copied()
        .unwrap_or(1.0);
    clamp01(f)
}

/// Whether the reading lights cell `i`, given how many cells it has reached.
#[must_use]
pub fn lights(lights: Lights, i: i32, lit: i32) -> bool {
    match lights {
        Lights::Bar => i < lit,
        Lights::All => true,
        Lights::One => lit > 0 && i == lit - 1,
    }
}

/// The geometry of one bank inside its rectangle.
#[derive(Clone, Copy, Debug)]
pub struct Bank {
    /// How many cells, capped so a loop over them terminates.
    pub cells: i32,
    /// Pixels of dark between cells.
    pub gap: f32,
    /// How many cells stand together before a wider gap, or 0 for none.
    pub group: i32,
    /// How much wider the gap between groups is than the one between cells,
    /// in pixels.
    pub wider: f32,
    /// How long one cell is along the bank.
    pub pitch: f32,
    /// How long the whole bank is, from the first cell's start to the last
    /// one's end.
    pub span: f32,
    /// How far the box reaches across the bank.
    pub across: f32,
    /// How many dashes a cell is cut into across, capped like the cells.
    pub dashes: i32,
    /// How long one dash is across the bank.
    pub dash: f32,
    /// Pixels of dark between dashes.
    pub dash_gap: f32,
    /// Whether the cells are cut into dashes at all.
    pub divided: bool,
    /// Whether cells stack upwards rather than running rightwards.
    pub vertical: bool,
    /// The box's left edge.
    pub left: f32,
    /// The box's bottom edge, which both orientations measure from.
    pub bottom: f32,
}

impl Bank {
    /// Lay a bank out in `at`, or `None` for one with no cells or with cells
    /// thinner than a pixel: those would be a smear rather than a gauge, and
    /// nothing is drawn.
    #[must_use]
    pub fn new(
        at: Rect,
        segments: u32,
        gap: u32,
        divisions: u32,
        div_gap: u32,
        vertical: bool,
    ) -> Option<Self> {
        if segments == 0 {
            return None;
        }
        let cells = segments.min(MAX_SEGMENTS) as i32;
        let g = gap as f32;
        // The cells and the gaps between them share the axis exactly.
        let span = if vertical {
            at.size.h as f32
        } else {
            at.size.w as f32
        };
        let pitch = (span - g * (cells - 1) as f32) / cells as f32;
        if pitch < 1.0 || pitch.is_nan() {
            return None;
        }
        // The dashes are measured across the whole widget, not across the
        // cell, so they line up right along the bank: that common grid is
        // what makes it read as one display rather than a row of gauges.
        let across = if vertical {
            at.size.w as f32
        } else {
            at.size.h as f32
        };
        let dashes = divisions.min(MAX_SEGMENTS) as i32;
        let dash_gap = div_gap as f32;
        let dash = if dashes > 0 {
            (across - dash_gap * (dashes - 1) as f32) / dashes as f32
        } else {
            across
        };
        Some(Self {
            cells,
            gap: g,
            group: 0,
            wider: 0.0,
            pitch,
            span,
            across,
            dashes,
            dash,
            dash_gap,
            // Dashes too thin to see are not drawn; the cell stays solid.
            divided: dashes > 0 && dash >= 1.0,
            vertical,
            left: at.left() as f32,
            bottom: at.bottom() as f32,
        })
    }

    /// This bank with every `group` cells followed by `group_gap` pixels of
    /// dark rather than its gap, each cell giving up its share of the
    /// difference. `None` when that leaves them thinner than a pixel.
    #[must_use]
    pub fn grouped(self, group: u32, group_gap: u32) -> Option<Self> {
        let group = group.min(MAX_SEGMENTS) as i32;
        if group == 0 || group >= self.cells {
            return Some(self);
        }
        let wider = group_gap as f32 - self.gap;
        let breaks = (self.cells - 1) / group;
        let pitch = self.pitch - wider * breaks as f32 / self.cells as f32;
        (pitch >= 1.0).then_some(Self {
            group,
            wider,
            pitch,
            ..self
        })
    }

    /// Where cell `i` starts and ends along the bank, from its origin end.
    #[must_use]
    pub fn cell(&self, i: i32) -> (f32, f32) {
        let mut c0 = i as f32 * (self.pitch + self.gap);
        if self.group > 0 {
            c0 += (i / self.group) as f32 * self.wider;
        }
        (c0, c0 + self.pitch)
    }

    /// Where along the bank a reading `fraction` of the way up it has got
    /// to: from the middle of one gap to the middle of the next as it
    /// crosses each cell, so that a mark for it stands beside the cell it
    /// lights however the cells are grouped.
    #[must_use]
    pub fn reached(&self, fraction: f32) -> f32 {
        // Past either end the bank has no cells, and the scale carries on.
        if self.group == 0 || !(0.0..1.0).contains(&fraction) {
            return fraction * self.span;
        }
        let place = fraction * self.cells as f32;
        // A shade over, for a reading exactly on a cell's end that comes out
        // of the scale's arithmetic just short of it.
        let i = ((place + 1.0e-3) as i32).min(self.cells - 1);
        let side = |k: i32| match k {
            0 => 0.0,
            k if k >= self.cells => self.span,
            k => (self.cell(k - 1).1 + self.cell(k).0) / 2.0,
        };
        let (from, to) = (side(i), side(i + 1));
        from + (to - from) * (place - i as f32)
    }

    /// Where the bank's two sides stand `along` pixels from its origin, as
    /// reaches across the box in pixels.
    #[must_use]
    pub fn sides(&self, edges: &Edges, along: f32) -> (f32, f32) {
        let (near, far) = edges.at(self.vertical, along / self.span);
        (near * self.across, far * self.across)
    }

    /// Every place along the bank from `c0` to `c1` where a cell between
    /// them changes direction: its two sides, and a hair either side of
    /// each corner of `edges` that falls between them, so an edge that
    /// steps there is followed up the step. Written into `out` in rising
    /// order; returns how many there are.
    #[must_use]
    pub fn bends(&self, edges: &Edges, c0: f32, c1: f32, out: &mut [f32; BENDS]) -> usize {
        // Far enough apart to land on the two runs that meet at a corner,
        // and far too close to see.
        const HAIR: f32 = 1.0 / 64.0;
        let mut knots = [0.0; KNOTS];
        let n = if self.span > 0.0 {
            edges.knots(self.vertical, c0 / self.span, c1 / self.span, &mut knots)
        } else {
            0
        };
        out[0] = c0;
        for (k, knot) in knots[..n].iter().enumerate() {
            let along = knot * self.span;
            out[1 + 2 * k] = (along - HAIR).max(c0);
            out[2 + 2 * k] = (along + HAIR).min(c1);
        }
        out[2 * n + 1] = c1;
        2 * n + 2
    }

    /// How far across the box cell `i`'s printed envelope reaches.
    #[must_use]
    pub fn envelope(&self, profile: &[f32], i: i32) -> f32 {
        self.across * shaped(profile, i)
    }

    /// How many dashes a cell is cut into: by its own pattern when `cuts`
    /// holds one, as [`Columns::cuts`] gives it, and by the bank's grid when
    /// not. 0 for a solid cell.
    #[must_use]
    pub fn dashes_of(&self, cuts: &[f32]) -> i32 {
        let own = cuts.len() as i32 - 1;
        if own < 1 {
            return if self.divided { self.dashes } else { 0 };
        }
        // Dashes too thin to see are not drawn; the cell stays solid.
        if self.across - self.dash_gap * (own - 1) as f32 >= own as f32 {
            own
        } else {
            0
        }
    }

    /// Round a reach across the box out to a whole number of the dashes a
    /// cell with `cuts` has.
    ///
    /// A dash more than half covered lights and the rest does not, so the
    /// reading lands where the eye expects rather than always short of it.
    /// Undivided cells have nothing to snap to and are returned untouched.
    #[must_use]
    pub fn snapped(&self, cuts: &[f32], reach: f32) -> f32 {
        let dashes = self.dashes_of(cuts);
        if dashes == 0 || reach <= 0.0 {
            return reach;
        }
        if cuts.len() > 1 {
            // The far edge of the last dash whose middle the reach has got to.
            let mut edge = 0.0;
            for j in 0..dashes {
                let (b0, b1) = self.dash_at(cuts, j);
                if (b0 + b1) / 2.0 > reach {
                    break;
                }
                edge = b1;
            }
            return edge;
        }
        let step = self.dash + self.dash_gap;
        if step <= 0.0 {
            return reach;
        }
        // How many dashes are at least half covered. The division is done on
        // a value known to be positive so that a cast truncates the way a
        // floor would; `f32::floor` lives in `std`.
        let half = self.dash / 2.0;
        if reach < half {
            return 0.0;
        }
        let whole = (((reach - half) / step) as i32 + 1).min(self.dashes);
        if whole <= 0 {
            return 0.0;
        }
        // The far edge of the last one, which is a dash short of the gap
        // after it.
        (whole - 1) as f32 * step + self.dash
    }

    /// Where dash `j` of a cell with `cuts` starts and ends across the box.
    #[must_use]
    pub fn dash_at(&self, cuts: &[f32], j: i32) -> (f32, f32) {
        let own = cuts.len() as i32 - 1;
        if own >= 1 && (0..own).contains(&j) {
            // The dashes share what the gaps between them leave.
            let lit = self.across - self.dash_gap * (own - 1) as f32;
            let before = j as f32 * self.dash_gap;
            let j = j as usize;
            return (cuts[j] * lit + before, cuts[j + 1] * lit + before);
        }
        let b0 = j as f32 * (self.dash + self.dash_gap);
        (b0, b0 + self.dash)
    }

    /// The band across the box in which cell `i` of a bank cut to `edges`
    /// looks different standing `new` of the way from its near edge to its
    /// far one than it did standing `old`, or `None` when it looks the same.
    #[must_use]
    pub fn edged_change(
        &self,
        edges: &Edges,
        cuts: &[f32],
        i: i32,
        old: f32,
        new: f32,
    ) -> Option<(f32, f32)> {
        let (c0, c1) = self.cell(i);
        let dashes = self.dashes_of(cuts);
        if dashes == 0 {
            if old == new {
                return None;
            }
            // The cell's top is a line bent where the edges are at either
            // height, so the band runs from the lowest of its corners to
            // the highest.
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            let mut bends = [0.0; BENDS];
            let n = self.bends(edges, c0, c1, &mut bends);
            for &along in &bends[..n] {
                let (near, far) = self.sides(edges, along);
                for frac in [old, new] {
                    let reach = near + (far - near) * frac;
                    lo = lo.min(reach);
                    hi = hi.max(reach);
                }
            }
            return Some((lo, hi));
        }
        // A dash changes when its middle is on one side of the old height
        // and the other side of the new one, down the centre of the cell:
        // the renderer's own rule, asked of the same numbers.
        let (near, far) = self.sides(edges, (c0 + c1) / 2.0);
        let (was, now) = (near + (far - near) * old, near + (far - near) * new);
        // A grid says about where the two heights fall; a pattern is short
        // enough to ask every dash.
        let (first, last) = if cuts.len() > 1 {
            (0, dashes)
        } else {
            let step = self.dash + self.dash_gap;
            let about = |reach: f32| ((reach - self.dash / 2.0) / step) as i32;
            (
                about(was.min(now)).saturating_sub(1).max(0),
                about(was.max(now)).saturating_add(2).min(dashes),
            )
        };
        let mut band = None;
        for j in first..last {
            let (b0, b1) = self.dash_at(cuts, j);
            let middle = (b0 + b1) / 2.0;
            if (middle < was) != (middle < now) {
                band = Some((band.map_or(b0, |(from, _)| from), b1));
            }
        }
        band
    }

    /// How far across cell `i` a height of `tall` stands, on a boundary of
    /// the dashes `cuts` gives it.
    #[must_use]
    pub fn reach(&self, profile: &[f32], cuts: &[f32], i: i32, tall: f32) -> f32 {
        self.snapped(cuts, self.envelope(profile, i) * tall)
    }

    /// The pixels cells `from..to` cover between `lo` and `hi` across the
    /// box, a pixel generous on every side: an edge drawn at a fraction of a
    /// pixel touches the whole pixel it falls in.
    #[must_use]
    pub fn pixels(&self, from: i32, to: i32, lo: f32, hi: f32) -> Rect {
        if to <= from || hi < lo {
            return Rect::ZERO;
        }
        let (start, _) = self.cell(from);
        let (_, end) = self.cell(to - 1);
        let (x0, y0, x1, y1) = if self.vertical {
            (
                self.left + lo,
                self.bottom - end,
                self.left + hi,
                self.bottom - start,
            )
        } else {
            (
                self.left + start,
                self.bottom - hi,
                self.left + end,
                self.bottom - lo,
            )
        };
        // Saturating casts, then widened so the padding cannot overflow.
        let (l, t) = (i64::from(x0 as i32) - 2, i64::from(y0 as i32) - 2);
        let (r, b) = (i64::from(x1 as i32) + 2, i64::from(y1 as i32) + 2);
        let clamp = |v: i64| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        let (l, t) = (clamp(l), clamp(t));
        Rect::new(
            l,
            t,
            (r - i64::from(l)).clamp(0, i64::from(u32::MAX)) as u32,
            (b - i64::from(t)).clamp(0, i64::from(u32::MAX)) as u32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bank(group: u32, group_gap: u32) -> Bank {
        let at = Rect::new(0, 0, 200, 20);
        let plain = Bank::new(at, 10, 4, 0, 0, false).unwrap();
        plain.grouped(group, group_gap).unwrap()
    }

    #[test]
    fn grouped_cells_keep_one_width_and_fill_the_bank_between_wider_gaps() {
        let b = bank(4, 16);
        // Two breaks after cells 3 and 7; the other seven gaps stay at 4.
        for i in 1..10 {
            let gap = b.cell(i).0 - b.cell(i - 1).1;
            let wanted = if i % 4 == 0 { 16.0 } else { 4.0 };
            assert!((gap - wanted).abs() < 1.0e-3, "before cell {i}: {gap}");
        }
        assert!((b.pitch - (200.0 - 28.0 - 32.0) / 10.0).abs() < 1.0e-3);
        assert!((b.cell(9).1 - 200.0).abs() < 1.0e-2);
    }

    #[test]
    fn a_group_as_long_as_the_bank_or_of_nothing_changes_no_cell() {
        for (group, gap) in [(0, 30), (10, 30), (99, 30)] {
            assert_eq!(bank(group, gap).cell(7), bank(0, 0).cell(7));
        }
        // A gap narrower than the cells' own closes the groups up.
        assert!(bank(5, 0).pitch > bank(0, 0).pitch);
        let at = Rect::new(0, 0, 60, 20);
        let tight = Bank::new(at, 10, 4, 0, 0, false).unwrap();
        assert!(tight.grouped(2, 40).is_none(), "no room for the cells");
    }

    #[test]
    fn a_reading_reaches_the_middle_of_the_gap_where_its_group_ends() {
        let b = bank(5, 20);
        let middle = (b.cell(4).1 + b.cell(5).0) / 2.0;
        assert!((b.reached(0.5) - middle).abs() < 1.0e-3);
        assert_eq!((b.reached(0.0), b.reached(1.0)), (0.0, 200.0));
        // Inside a cell, beside that cell; and never backwards.
        for i in 0..10 {
            let (c0, c1) = b.cell(i);
            let at = b.reached((i as f32 + 0.5) / 10.0);
            assert!(at > c0 && at < c1, "{at} is not beside cell {i}");
        }
        let steps = (0..=1000).map(|k| b.reached(k as f32 / 1000.0));
        assert!(steps.collect::<alloc::vec::Vec<_>>().is_sorted());
    }
}
