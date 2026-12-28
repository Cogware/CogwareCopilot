// SPDX-License-Identifier: GPL-3.0-only
//! What the columns of a bank have of their own: dashes cut to a pattern
//! rather than to one grid, the least a lit column stands, and the wider
//! gaps that stand them in groups.
//!
//! A grid of `divisions` lines the dashes up right along the bank. Printed
//! columns often do not: each has its own run of long and short dashes, and
//! the eye reads the bank as columns because they disagree.

use alloc::vec::Vec;

/// The most dashes one pattern cuts a cell into.
pub const MAX_DASHES: usize = 64;

/// The most patterns a bank holds before they repeat.
pub const MAX_PATTERNS: usize = 256;

/// The patterns a bank's cells are cut to and the floor under its height.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Columns {
    /// Every pattern end to end, each as the places its dashes start and
    /// end: fractions of the cell's lit length rising from 0.0 to 1.0.
    cuts: Vec<f32>,
    /// Where each pattern starts in `cuts`, and how many places it has.
    patterns: Vec<(u16, u16)>,
    /// The least a lit cell stands, in pixels, however low the height it
    /// is given. 0 for none.
    pub height_min: u32,
    /// How many cells stand together before a wider gap. 0 for a bank whose
    /// cells are all spaced alike.
    pub group: u32,
    /// Pixels of dark between two groups, in place of the gap between cells.
    pub group_gap: u32,
}

impl Columns {
    /// Columns cut to `patterns`, each a list of dash lengths in any one
    /// unit, standing at least `height_min` pixels. Cell `i` takes pattern
    /// `i`, and the patterns repeat along a bank with more cells than
    /// there are of them.
    ///
    /// A length that is not a positive number is left out, and so is a
    /// pattern with nothing left in it.
    #[must_use]
    pub fn new(patterns: &[Vec<f32>], height_min: u32) -> Self {
        let mut out = Self {
            height_min,
            ..Self::default()
        };
        for pattern in patterns.iter().take(MAX_PATTERNS) {
            let lengths = || {
                pattern
                    .iter()
                    .copied()
                    .filter(|l| l.is_finite() && *l > 0.0)
                    .take(MAX_DASHES)
            };
            let total: f32 = lengths().sum();
            if total <= 0.0 || !total.is_finite() {
                continue;
            }
            let start = out.cuts.len();
            let mut reached = 0.0;
            out.cuts.push(0.0);
            for length in lengths() {
                reached += length;
                out.cuts.push((reached / total).min(1.0));
            }
            out.patterns
                .push((start as u16, (out.cuts.len() - start) as u16));
        }
        out
    }

    /// Whether the bank has no patterns, no floor and no groups.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.patterns.is_empty() && self.height_min == 0 && self.group == 0
    }

    /// Whether any cell is cut to a pattern of its own.
    #[must_use]
    pub fn patterned(&self) -> bool {
        !self.patterns.is_empty()
    }

    /// How many patterns there are before they repeat.
    #[must_use]
    pub fn count(&self) -> usize {
        self.patterns.len()
    }

    /// The places cell `i`'s dashes start and end, as [`Columns::new`]
    /// stores them: one more than it has dashes. Empty for a bank with no
    /// patterns, whose cells are cut by its grid.
    #[must_use]
    pub fn cuts(&self, i: i32) -> &[f32] {
        let Ok(cell) = usize::try_from(i) else {
            return &[];
        };
        if self.patterns.is_empty() {
            return &[];
        }
        let (start, len) = self.patterns[cell % self.patterns.len()];
        let start = usize::from(start);
        self.cuts
            .get(start..start + usize::from(len))
            .unwrap_or(&[])
    }

    /// The dash lengths of pattern `p`, as fractions of the cell that add
    /// up to 1.0, written into `out`. Returns how many there are.
    #[must_use]
    pub fn lengths(&self, p: usize, out: &mut [f32; MAX_DASHES]) -> usize {
        let cuts = if p < self.patterns.len() {
            self.cuts(p as i32)
        } else {
            &[]
        };
        let mut n = 0;
        for (pair, slot) in cuts.windows(2).zip(out.iter_mut()) {
            *slot = pair[1] - pair[0];
            n += 1;
        }
        n
    }

    /// How far up a cell `extent` pixels long the lit part stands when the
    /// bank's height is `tall`, as a fraction: `tall`, or the floor where
    /// that is more.
    #[must_use]
    pub fn stand(&self, extent: f32, tall: f32) -> f32 {
        if self.height_min == 0 || extent.is_nan() || extent <= 0.0 {
            return tall;
        }
        tall.max((self.height_min as f32 / extent).min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn a_pattern_is_kept_as_the_places_its_dashes_end() {
        let c = Columns::new(&[vec![1.0, 3.0], vec![2.0, 2.0, 4.0]], 0);
        assert_eq!(c.cuts(0), [0.0, 0.25, 1.0]);
        assert_eq!(c.cuts(1), [0.0, 0.25, 0.5, 1.0]);
        assert_eq!(c.cuts(2), c.cuts(0), "the patterns repeat");
        assert!(c.cuts(-1).is_empty());
        let mut lengths = [0.0; MAX_DASHES];
        assert_eq!(c.lengths(1, &mut lengths), 3);
        assert_eq!(lengths[..3], [0.25, 0.25, 0.5]);
        assert_eq!(c.lengths(2, &mut lengths), 0);
    }

    #[test]
    fn lengths_that_are_not_lengths_are_left_out() {
        let c = Columns::new(
            &[vec![f32::NAN, -1.0, 0.0], vec![2.0, f32::INFINITY, 2.0]],
            0,
        );
        assert_eq!(c.count(), 1);
        assert_eq!(c.cuts(0), [0.0, 0.5, 1.0]);
        assert!(Columns::new(&[], 0).is_plain());
        assert!(Columns::default().cuts(3).is_empty());
    }

    #[test]
    fn a_floor_holds_a_low_height_up_and_never_past_the_cell() {
        let c = Columns::new(&[], 28);
        assert_eq!(c.stand(280.0, 0.05), 0.1);
        assert_eq!(c.stand(280.0, 0.5), 0.5);
        assert_eq!(c.stand(14.0, 0.0), 1.0);
        assert_eq!(c.stand(0.0, 0.3), 0.3);
        assert_eq!(c.stand(f32::NAN, 0.3), 0.3);
        assert_eq!(Columns::default().stand(280.0, 0.05), 0.05);
    }
}
