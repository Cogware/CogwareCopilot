// SPDX-License-Identifier: GPL-3.0-only
//! How one cell of a readout is cut into its seven bars.
//!
//! Here because the damage tracker has to know which bars a changed digit
//! lights differently, and where the renderer puts them: both are handed the
//! same [`SegStyle`], so a digit set in from its block or slanted is repainted
//! where it was drawn.

use crate::widget::lean::{FRAC, tangent};
use crate::{Color, Rect};

/// How a readout's digits are cut, and what stands behind them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegStyle {
    /// Whether the segments that are not lit are drawn.
    pub ghosts: bool,
    /// The block behind each digit. Transparent draws none.
    pub backing: Color,
    /// The air between one digit's block and the next, in pixels.
    pub backing_gap: u32,
    /// How far each block's corners are rounded, in pixels.
    pub radius: u32,
    /// How far inside its cell each digit is drawn, in pixels.
    pub pad: u32,
    /// How wide each digit is before it slants, in pixels. 0 fits it to
    /// its cell, less one bar's thickness of air and the slant's run.
    pub width: u32,
    /// How far apart the ends of two bars that meet are drawn, in pixels,
    /// beyond the hairline an antialiased readout has anyway.
    pub gap: u32,
    /// Degrees the digits slant inside their cells, positive tipping their
    /// tops to the right.
    pub slant: i8,
}

impl Default for SegStyle {
    fn default() -> Self {
        Self {
            ghosts: true,
            backing: Color::TRANSPARENT,
            backing_gap: 2,
            radius: 0,
            pad: 0,
            width: 0,
            gap: 0,
            slant: 0,
        }
    }
}

/// The bars of every cell of one readout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bars {
    /// How wide a cell is, the air after its digit included.
    pub cell_w: i32,
    /// How wide a cell's block is: the cell less the air between blocks.
    pub block_w: i32,
    /// How far in from its cell's left the digit starts.
    pub left: i32,
    /// How far in from its cell's top the digit starts.
    pub inset: i32,
    /// How wide the digit is before it slants.
    pub digit_w: i32,
    /// How thick a bar is.
    pub thickness: i32,
    /// How tall the digit is.
    pub height: i32,
    /// How far down the digit its middle bar starts.
    pub middle: i32,
    /// How far apart the ends of two bars that meet are drawn.
    pub gap: i32,
    /// How far each block's corners are rounded.
    pub radius: u32,
    /// Whether the cell had no room for the digit as it was asked for, and
    /// its thickness, inset, slant or width was cut down to fit.
    pub cramped: bool,
    /// The slant's tangent with [`FRAC`] fractional bits.
    tan: i32,
}

impl Bars {
    /// The bars of a readout of `cells` cells filling `at`, or `None` for
    /// one with no cells or no area.
    ///
    /// A digit that does not fit its cell as `style` asks is cut down until
    /// it does: thinner bars first, then less inset, then less slant.
    #[must_use]
    pub fn of(at: Rect, cells: usize, thickness: u32, style: &SegStyle) -> Option<Self> {
        let cell_w = i64::from(at.size.w) / i64::try_from(cells).ok().filter(|n| *n > 0)?;
        let tall = i64::from(at.size.h);
        if cell_w < 1 || tall < 1 {
            return None;
        }
        // The seam belongs to the blocks: a readout with none keeps its
        // digits the width they are without one.
        let backed = !style.backing.is_transparent();
        let seam = if backed {
            i64::from(style.backing_gap)
        } else {
            0
        };
        let block_w = (cell_w - seam).max(1);
        let asked = i64::from(thickness.clamp(1, i32::MAX as u32 / 8));
        // A digit fitted to its cell leaves a bar's thickness of air beside
        // it: cells drawn edge to edge put one digit's right-hand verticals
        // against the next one's left-hand ones. One given a width of its
        // own has said how much air it wants.
        let fitted = style.width == 0;
        // Three bars and a pixel between each pair is the least a digit can
        // be made of, either way.
        let across = if fitted { 4 } else { 3 };
        let t = asked.min((block_w - 2) / across).min((tall - 2) / 3).max(1);
        let least = 3 * t + 2;
        let air = if fitted { t } else { 0 };
        let leaning = tangent(style.slant);
        let run = |height: i64, tan: i32| (height * i64::from(tan.abs()) + (1 << FRAC) - 1) >> FRAC;
        let pad = i64::from(style.pad);
        // The inset gives way before the slant does. Measured against the
        // slant's run over the whole height, which is never less than its
        // run over what the inset leaves.
        let spare = |pad: i64| block_w - 2 * pad - least - air - run(tall - 2 * pad, leaning);
        let inset = if pad <= (tall - least) / 2 && spare(pad) >= 0 {
            pad
        } else {
            pad.min((tall - least) / 2)
                .min((block_w - least - air - run(tall, leaning)) / 2)
                .max(0)
        };
        let height = tall - 2 * inset;
        let room = block_w - 2 * inset;
        let spare = (room - least - air).max(0);
        // Rounded down, so the run it gives is never more than the room.
        let tan = if run(height, leaning) > spare {
            leaning.signum() * ((spare << FRAC) / height) as i32
        } else {
            leaning
        };
        let taken = run(height, tan);
        let asked_w = i64::from(style.width);
        let digit_w = if fitted {
            room - taken - air
        } else {
            asked_w.clamp(least, (room - taken).max(least))
        };
        // On a block the digit stands in the middle, its slant included.
        // With none it stands at the left of its cell, and the air after it
        // is where the point goes.
        let left = if backed {
            ((block_w - digit_w - taken) / 2).max(0)
        } else {
            inset
        };
        Some(Self {
            cell_w: cell_w.min(i64::from(i32::MAX)) as i32,
            block_w: block_w.min(i64::from(i32::MAX)) as i32,
            left: left as i32,
            inset: inset as i32,
            digit_w: digit_w as i32,
            thickness: t as i32,
            height: height as i32,
            middle: ((height - t) / 2) as i32,
            gap: i64::from(style.gap).min(height) as i32,
            radius: style.radius,
            cramped: t != asked
                || inset != pad
                || tan != leaning
                || digit_w < least
                || height < least
                || (!fitted && digit_w != asked_w),
            tan,
        })
    }

    /// Whether the cell is big enough for a digit at all. One that is not
    /// shows its block and nothing on it.
    #[must_use]
    pub fn has_digit(self) -> bool {
        let least = 3 * self.thickness + 2;
        self.digit_w >= least && self.height >= least
    }

    /// Where cell `i` of a readout whose left edge is at `left` starts.
    #[must_use]
    pub fn cell_left(self, left: i32, i: usize) -> i32 {
        (i64::from(left) + i as i64 * i64::from(self.cell_w))
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    }

    /// The block behind the digit of a cell whose top-left is (`x`, `y`) in
    /// a readout `h` tall.
    #[must_use]
    pub fn block(self, x: i32, y: i32, h: u32) -> Rect {
        Rect::new(x, y, self.block_w.max(0) as u32, h)
    }

    /// Whether the digits slant, which makes every bar a parallelogram.
    #[must_use]
    pub fn slanted(self) -> bool {
        self.tan != 0
    }

    /// How far right the slant moves what is at height `row` of a cell whose
    /// top is `y`.
    #[must_use]
    pub fn shift(self, y: i32, row: f32) -> f32 {
        // Measured from the end of the digit that stays put: its foot when
        // it tips right and its head when it tips left.
        let foot = y + self.inset + if self.tan > 0 { self.height } else { 0 };
        (foot as f32 - row) * self.tan as f32 / (1 << FRAC) as f32
    }

    /// Bar `bit` of a cell whose top-left is (`x`, `y`), as the bits of
    /// [`super::segments`] number them and before any slant: its corner,
    /// width and height. Bars 0, 3 and 6 lie across the digit and the rest
    /// stand.
    #[must_use]
    pub fn bar(self, x: i32, y: i32, bit: usize) -> (i32, i32, i32, i32) {
        let (x, y) = (x + self.left, y + self.inset);
        let (t, w, h, mid) = (self.thickness, self.digit_w, self.height, self.middle);
        match bit {
            0 => (x + t, y, w - 2 * t, t),
            1 => (x + w - t, y + t, t, mid - t),
            2 => (x + w - t, y + mid + t, t, h - mid - 2 * t),
            3 => (x + t, y + h - t, w - 2 * t, t),
            4 => (x, y + mid + t, t, h - mid - 2 * t),
            5 => (x, y + t, t, mid - t),
            _ => (x + t, y + mid, w - 2 * t, t),
        }
    }

    /// The decimal point of that cell: in the air to the right of the
    /// digit, on its baseline, and never outside the cell's block.
    #[must_use]
    pub fn point(self, x: i32, y: i32) -> Rect {
        let t = self.thickness;
        let top = y + self.inset + self.height - t;
        // Never negative: the point sits at or below the end that stays put.
        let slid = self.shift(y, top as f32 + t as f32 / 2.0) + 0.5;
        let after = self.left + self.digit_w + slid as i32;
        let last = (self.block_w - t).max(0);
        Rect::new(x + after.min(last), top, t as u32, t as u32)
    }

    /// Everything bar `bit` of that cell can paint: the bar, the points an
    /// antialiased one is given past each end, a pixel round it, and as far
    /// as the slant carries any of that.
    #[must_use]
    pub fn reach(self, x: i32, y: i32, bit: usize) -> Rect {
        let (bx, by, w, h) = self.bar(x, y, bit);
        let past = self.thickness / 2 + 2;
        let (dx, dy) = if bit.is_multiple_of(3) {
            (past, 1)
        } else {
            (1, past)
        };
        let (top, tall) = (by - dy, h.max(0) + 2 * dy);
        let (mut least, mut most) = (0, 0);
        if self.slanted() {
            // The slant runs steadily down the digit, so the rows at the
            // two ends of the bar bound how far it is carried.
            let (a, b) = (
                self.shift(y, top as f32),
                self.shift(y, (top + tall) as f32),
            );
            (least, most) = (a.min(b) as i32 - 1, a.max(b) as i32 + 1);
        }
        Rect::new(
            bx - dx + least,
            top,
            (w.max(0) + 2 * dx + most - least) as u32,
            tall as u32,
        )
    }
}
