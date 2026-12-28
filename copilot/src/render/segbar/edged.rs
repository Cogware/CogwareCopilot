// SPDX-License-Identifier: GPL-3.0-only
//! The cells of a bank whose long sides follow curves.
//!
//! Each cell is a piece between the two edges, cut along them corner for
//! corner, so a row of them reads as one shape with gaps in it rather than
//! as a staircase, and a corner of the outline is a corner of the cell it
//! falls in.

use crate::widget::bank::{BENDS, Bank, Edges};
use crate::{Color, Rect, Surface};

use super::super::outline::fill_outline;

/// The most corners a cell has once a dash has been cut out of it: one on
/// each edge at every bend, and as many again for the cuts that cross them.
const MOST: usize = 4 * BENDS;

/// A piece of a cell, as corners measured along the bank and across it.
#[derive(Clone, Copy)]
struct Piece {
    corners: [(f32, f32); MOST],
    count: usize,
}

impl Piece {
    /// The part of cell `c0..c1` between fractions `from` and `to` of the
    /// way from the near edge to the far one.
    fn of(bank: &Bank, edges: &Edges, c0: f32, c1: f32, from: f32, to: f32) -> Self {
        let mut bends = [0.0; BENDS];
        let n = bank.bends(edges, c0, c1, &mut bends);
        let at = |along: f32, frac: f32| {
            let (near, far) = bank.sides(edges, along);
            (along, near + (far - near) * frac)
        };
        // Out along the far side and back along the near one, starting
        // from the near side at the cell's first end.
        let mut corners = [(0.0, 0.0); MOST];
        corners[0] = at(c0, from);
        for (k, &along) in bends[..n].iter().enumerate() {
            corners[1 + k] = at(along, to);
            if k > 0 {
                corners[2 * n - k] = at(along, from);
            }
        }
        Self {
            corners,
            count: 2 * n,
        }
    }

    /// What is left of the piece on one side of the line `across`: at or
    /// past it when `keep_past`, short of it otherwise.
    fn cut(self, across: f32, keep_past: bool) -> Self {
        let inside = |p: (f32, f32)| {
            if keep_past {
                p.1 >= across
            } else {
                p.1 <= across
            }
        };
        let mut out = Self {
            corners: [(0.0, 0.0); MOST],
            count: 0,
        };
        let mut push = |p: (f32, f32)| {
            if out.count < MOST {
                out.corners[out.count] = p;
                out.count += 1;
            }
        };
        for i in 0..self.count {
            let (a, b) = (self.corners[i], self.corners[(i + 1) % self.count]);
            if inside(a) {
                push(a);
            }
            if inside(a) != inside(b) {
                let t = (across - a.1) / (b.1 - a.1);
                push((a.0 + (b.0 - a.0) * t, across));
            }
        }
        out
    }

    /// Fill the piece, turning its corners into pixels of the bank's box.
    fn fill<S: Surface + ?Sized>(
        self,
        surface: &mut S,
        clip: Rect,
        bank: &Bank,
        colour: Color,
        antialias: bool,
    ) {
        if self.count < 3 || colour.is_transparent() {
            return;
        }
        let (left, bottom, vertical) = (bank.left, bank.bottom, bank.vertical);
        let corners = self.corners;
        let pixel = move |k: usize| {
            let (along, across) = corners[k];
            if vertical {
                (left + across, bottom - along)
            } else {
                (left + along, bottom - across)
            }
        };
        fill_outline(surface, clip, pixel, self.count, colour, antialias);
    }
}

/// Draw cell `i` of a bank cut to `edges`: lit up to `lit_to` of the way
/// from its near edge to its far one, and unlit from there up to `drawn_to`.
#[allow(clippy::too_many_arguments)] // The cell, its two extents and its two colours.
pub(super) fn cell<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    bank: &Bank,
    edges: &Edges,
    cuts: &[f32],
    i: i32,
    lit_to: f32,
    drawn_to: f32,
    lit: Color,
    unlit: Color,
    antialias: bool,
) {
    let (c0, c1) = bank.cell(i);
    let dashes = bank.dashes_of(cuts);
    if dashes == 0 {
        // The unlit part first and whole, with the lit part laid over it:
        // two pieces meeting along a slanted line would each blend the
        // pixels they share and leave a dark seam between them.
        if drawn_to > lit_to {
            Piece::of(bank, edges, c0, c1, 0.0, drawn_to)
                .fill(surface, clip, bank, unlit, antialias);
        }
        Piece::of(bank, edges, c0, c1, 0.0, lit_to).fill(surface, clip, bank, lit, antialias);
        return;
    }
    // A dash is lit or it is not, by which side of the reading its middle
    // falls down the centre of the cell, and is drawn whole either way:
    // only the bank's own edges cut one short.
    let whole = Piece::of(bank, edges, c0, c1, 0.0, 1.0);
    let (near, far) = bank.sides(edges, (c0 + c1) / 2.0);
    let reach = |frac: f32| near + (far - near) * frac;
    for j in 0..dashes {
        let (b0, b1) = bank.dash_at(cuts, j);
        let middle = (b0 + b1) / 2.0;
        let colour = if middle < reach(lit_to) {
            lit
        } else if middle < reach(drawn_to) {
            unlit
        } else {
            continue;
        };
        whole
            .cut(b0, true)
            .cut(b1, false)
            .fill(surface, clip, bank, colour, antialias);
    }
}
