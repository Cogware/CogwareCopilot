// SPDX-License-Identifier: GPL-3.0-only
//! The text a ruler prints with a mark, and where it goes.
//!
//! Placed from the mark it belongs to and never from the box, so moving the
//! mark moves its text; a side and a shift then say where about the mark
//! the text is wanted, in directions that turn with the scale.

use crate::font::Font;
use crate::widget::ruler::TextSide;
use crate::widget::{Align, VAlign};
use crate::{Color, Rect, Surface};

use super::super::super::draw::draw_text;
use super::{Lay, Stood};

/// How a mark's text is printed.
pub(super) struct Print<'a> {
    /// Pixels of clear space between the mark and the text.
    pub gap: u32,
    pub color: Color,
    pub font: &'a Font<'a>,
    /// Font magnification; 0 prints at 1.
    pub scale: u8,
    pub side: TextSide,
    /// Pixels the text is moved along the scale and outwards from it.
    pub shift: (i32, i32),
}

impl Lay<'_> {
    /// Which way, in pixels, is one pixel further along the scale and one
    /// further out from it at the mark `mark`.
    fn ways(&self, mark: Stood) -> ((f32, f32), (f32, f32)) {
        if self.path.is_none() {
            return if self.vertical {
                ((0.0, -1.0), (self.out, 0.0))
            } else {
                ((1.0, 0.0), (0.0, -self.out))
            };
        }
        // Down the middle of the band a pixel of scale is a pixel of path,
        // which it is not along either edge of a bend.
        let middle = self.across / 2.0;
        let (ax, ay) = self.pixel(mark.along - 0.5, middle);
        let (bx, by) = self.pixel(mark.along + 0.5, middle);
        let (px, py) = self.pixel(mark.along, mark.to);
        let (qx, qy) = self.pixel(mark.along, mark.to + self.out);
        ((bx - ax, by - ay), (qx - px, qy - py))
    }

    /// Print `text` for the mark [`tick`](Self::tick) returned `mark` for:
    /// past its end and centred on it, or beside it, clear of it by the gap.
    pub(super) fn label<S: Surface + ?Sized>(
        &self,
        surface: &mut S,
        clip: Rect,
        text: &str,
        mark: Stood,
        print: &Print<'_>,
        antialias: bool,
    ) {
        if text.is_empty() || print.color.is_transparent() {
            return;
        }
        let scale = print.scale.max(1);
        let mag = i32::from(scale);
        let tw = (print.font.width_of(text).min(i32::MAX as u32) as i32).saturating_mul(mag);
        let th = i32::from(print.font.cell_h) * mag;
        let gap = print.gap as f32;
        let (onward, outward) = self.ways(mark);
        // How far the text's box reaches from its middle in a direction.
        let half = |(dx, dy): (f32, f32)| ((dx * tw as f32).abs() + (dy * th as f32).abs()) / 2.0;
        let round = crate::render::aa::round_i;
        let (left, top) = match print.side {
            TextSide::End if self.path.is_some() => {
                // Pushed outwards until its box is clear of the mark's end.
                let (x, y) = self.pixel(mark.along, mark.to + self.out * gap);
                let push = half(outward);
                (
                    round(x + outward.0 * push - tw as f32 / 2.0),
                    round(y + outward.1 * push - th as f32 / 2.0),
                )
            }
            TextSide::End => {
                let (x, y) = self.pixel(mark.along, mark.to + self.out * gap);
                let (x, y) = (round(x), round(y));
                // Across the scale it starts at the mark's end; along it,
                // it is centred on the mark.
                match (self.vertical, self.out > 0.0) {
                    (true, true) => (x, y - th / 2),
                    (true, false) => (x - tw, y - th / 2),
                    (false, true) => (x - tw / 2, y - th),
                    (false, false) => (x - tw / 2, y),
                }
            }
            TextSide::Before | TextSide::After => {
                // Level with the middle of the mark's length, and pushed
                // along the scale until its box is clear of the mark's side.
                let (x, y) = self.pixel(mark.along, (mark.from + mark.to) / 2.0);
                let way = if print.side == TextSide::After {
                    1.0
                } else {
                    -1.0
                };
                let push = way * (mark.thick / 2.0 + gap + half(onward));
                (
                    round(x + onward.0 * push - tw as f32 / 2.0),
                    round(y + onward.1 * push - th as f32 / 2.0),
                )
            }
        };
        let (along, out) = (print.shift.0 as f32, print.shift.1 as f32);
        let left = left.saturating_add(round(onward.0 * along + outward.0 * out));
        let top = top.saturating_add(round(onward.1 * along + outward.1 * out));
        let cell = Rect::new(left, top, tw.max(0) as u32, th.max(0) as u32);
        draw_text(
            surface,
            text,
            print.color,
            cell,
            clip,
            print.font,
            scale,
            Align::Left,
            VAlign::Top,
            antialias,
        );
    }
}
