// SPDX-License-Identifier: GPL-3.0-only
//! One mark of a ruler: where it stands and what it is drawn as.

use crate::widget::ruler::MarkShape;
use crate::widget::sweep::root;
use crate::{Color, Rect, Surface};

use super::super::super::outline::fill_outline;
use super::{Lay, Stood, quad};

/// How many straight pieces each round end of a mark is drawn in.
const ARC: usize = 12;

/// What one mark looks like.
#[derive(Clone, Copy)]
pub(super) struct Look {
    /// How thick it is along the scale, in pixels.
    pub thick: u32,
    /// How far it reaches from the edge it stands on. 0 draws nothing and
    /// still gives its text a place.
    pub length: u32,
    pub color: Color,
}

/// Fill the shape with round ends that reaches from `p` to `q` and is
/// `thick` across, in pixels: a disc when the two are `thick` apart.
fn capsule<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    p: (f32, f32),
    q: (f32, f32),
    thick: f32,
    color: Color,
    antialias: bool,
) {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let long = root(dx * dx + dy * dy);
    if long <= 0.0 || thick <= 0.0 || color.is_transparent() {
        return;
    }
    let (ux, uy) = (dx / long, dy / long);
    let mid = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
    // The round ends are on the shape's longer axis, so a mark thicker
    // than it is long is rounded along the scale.
    let (r, reach, (ux, uy)) = if long >= thick {
        (thick / 2.0, (long - thick) / 2.0, (ux, uy))
    } else {
        (long / 2.0, (thick - long) / 2.0, (-uy, ux))
    };
    let vertex = move |k: usize| {
        // Half a turn round the far centre, then half round the near one.
        let far = k <= ARC;
        let step = if far { k } else { k - 1 } as i32;
        let angle = step * (crate::trig::TURN / 2) / ARC as i32 - crate::trig::TURN / 4;
        let one = crate::trig::ONE as f32;
        let (c, s) = (
            crate::trig::cos(angle) as f32 / one,
            crate::trig::sin(angle) as f32 / one,
        );
        let side = if far { reach } else { -reach };
        (
            mid.0 + ux * (side + r * c) - uy * r * s,
            mid.1 + uy * (side + r * c) + ux * r * s,
        )
    };
    let (floor, ceil) = (crate::render::aa::floor_i, crate::render::aa::ceil_i);
    let half = reach + r + 1.0;
    let (x, y) = (floor(mid.0 - half), floor(mid.1 - half));
    let side = (ceil(mid.0 + half) - x).max(ceil(mid.1 + half) - y).max(0) as u32;
    if let Some(area) = Rect::new(x, y, side, side).intersection(clip) {
        fill_outline(surface, area, vertex, 2 * ARC + 2, color, antialias);
    }
}

impl Lay<'_> {
    /// Where a mark placed `fraction` of the way along the scale stands:
    /// there, or on the middle of the cell that lights there.
    pub(super) fn seat(&self, fraction: f32) -> f32 {
        match self.bar {
            Some(bar) if self.on_cells => bar.cell_middle(fraction, self.span),
            Some(bar) => bar.reached(fraction, self.span),
            None => fraction,
        }
    }

    /// Where the two sides of a mark `thick` pixels wide fall along the
    /// scale, for one `fraction` of the way along it.
    ///
    /// On whole pixels, so a mark's sides stay hard. Beside a bar the mark is
    /// centred on its place, which is where the bar's reading is; on a ruler
    /// of its own the marks share the length less one mark, so the first and
    /// the last stand whole inside the box.
    pub(super) fn sides(&self, fraction: f32, thick: f32) -> (f32, f32) {
        let start = if self.centred {
            fraction * self.span - thick / 2.0
        } else {
            fraction * (self.span - thick).max(0.0)
        };
        let a0 = crate::render::aa::round_i(start) as f32;
        (a0, a0 + thick)
    }

    /// Draw one mark `fraction` of the way along the scale and return
    /// where it stands.
    pub(super) fn tick<S: Surface + ?Sized>(
        &self,
        surface: &mut S,
        clip: Rect,
        fraction: f32,
        look: Look,
        antialias: bool,
    ) -> Stood {
        let (a0, a1) = self.sides(fraction, look.thick as f32);
        let (thick, length) = (a1 - a0, look.length as f32);
        let mid = (a0 + a1) / 2.0;
        // A mark of no length is a place for its text and nothing else.
        let color = if look.length == 0 {
            Color::TRANSPARENT
        } else {
            look.color
        };
        let cut = self.shape == MarkShape::Cut && self.path.is_none();
        if !cut {
            // Square to the scale where its middle is, so a mark beside a
            // bend or a slope is still a mark and not a wedge.
            let inner = self.base(mid);
            let end = inner + self.out * length;
            let (p, q) = (self.pixel(mid, inner), self.pixel(mid, end));
            if self.shape == MarkShape::Round {
                capsule(surface, clip, p, q, thick, color, antialias);
            } else if !color.is_transparent() {
                // The two ends are `length` apart, which makes this half
                // the mark's thickness along the scale.
                let half = thick / 2.0 / length.max(1.0);
                let (tx, ty) = ((p.1 - q.1) * half, (q.0 - p.0) * half);
                let corners = [
                    (p.0 - tx, p.1 - ty),
                    (p.0 + tx, p.1 + ty),
                    (q.0 + tx, q.1 + ty),
                    (q.0 - tx, q.1 - ty),
                ];
                quad(surface, clip, corners, color, antialias);
            }
            return Stood {
                along: mid,
                from: inner,
                to: end,
                thick,
            };
        }
        // Its inner end lies along the edge it stands on; its outer end is
        // square.
        let (in0, in1) = (self.base(a0), self.base(a1));
        let from = (in0 + in1) / 2.0;
        let inner = if self.middle {
            from
        } else if self.out > 0.0 {
            in0.max(in1)
        } else {
            in0.min(in1)
        };
        let end = inner + self.out * length;
        self.piece(
            surface,
            clip,
            (a0, a1),
            (in0, in1),
            (end, end),
            color,
            antialias,
        );
        Stood {
            along: mid,
            from,
            to: end,
            thick,
        }
    }
}
