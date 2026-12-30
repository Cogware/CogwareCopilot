// SPDX-License-Identifier: GPL-3.0-only
//! Laying a reflection over the surface it is in.
//!
//! What the surface sees is drawn, by the code that always draws it, over
//! black into a picture the tree keeps, and the picture is laid down as
//! light: a pixel covers what is under it only as far as it is bright. So
//! black throws nothing back whatever it is painted on, and nothing has to
//! say what is a background and what is not.

use crate::widget::reflect::Taken;
use crate::widget::reflection::{MAX_BLUR, Reflection, Side};
use crate::widget::{NodeId, Tree};
use crate::{Caps, Color, Rect, Surface};

use super::turn::Canvas;

/// The most pixels blended in one call.
const RUN_LEN: usize = 64;

/// Fractional bits of a [`Gain`].
const GAIN_BITS: u32 = 32;

/// What a softened sum of each channel is multiplied by to give the light
/// thrown back.
type Gain = [u64; 3];

/// The gain for `look`, whose sums are of `cells` pixels each, with
/// `opacity` of it showing.
fn gain(look: &Reflection, cells: u32, opacity: u8) -> Gain {
    let share = f64::from(look.strength.clamp(0.0, 1.0)) * f64::from(opacity) / 255.0;
    let unit = share * (1u64 << GAIN_BITS) as f64 / (255.0 * f64::from(cells.max(1)));
    [look.tint.r, look.tint.g, look.tint.b].map(|c| (unit * f64::from(c)) as u64)
}

/// How much is left, out of 256, `along` pixels of `length` from the edge
/// the image comes in at.
fn left_at(fade: f32, along: i32, length: u32) -> u64 {
    let gone = fade.clamp(0.0, 1.0) * (along.max(0) as f32 + 0.5) / length.max(1) as f32;
    ((1.0 - gone) * 256.0) as u64
}

/// The light in `sum`, as a colour that covers only as far as it is bright.
fn light(sum: [u32; 3], gain: Gain, left: u64) -> Color {
    let of =
        |i: usize| ((((u64::from(sum[i]) * gain[i]) >> GAIN_BITS) * left) >> 8).min(255) as u32;
    let (r, g, b) = (of(0), of(1), of(2));
    let a = r.max(g).max(b);
    if a == 0 {
        return Color::TRANSPARENT;
    }
    let whole = |c: u32| (c * 255 / a) as u8;
    Color::rgba(whole(r), whole(g), whole(b), a as u8)
}

/// Add row `y` of the picture to every column's sum, or take it away.
fn sum_row(taken: &mut Taken, y: usize, add: bool) {
    let w = taken.size.w as usize;
    let Some(row) = taken.pixels.get(y * w..(y + 1) * w) else {
        return;
    };
    for (sum, px) in taken.sums.iter_mut().zip(row) {
        for (s, c) in sum.iter_mut().zip(px) {
            let c = u16::from(*c);
            *s = if add {
                s.wrapping_add(c)
            } else {
                s.wrapping_sub(c)
            };
        }
    }
}

/// Lay `taken`, which is what `look` sees from `at`, over `area` of it.
fn lay<S: Surface + ?Sized>(
    surface: &mut S,
    taken: &mut Taken,
    look: &Reflection,
    at: Rect,
    area: Rect,
    opacity: u8,
) {
    let blur = look.blur.min(MAX_BLUR) as usize;
    let gain = gain(look, ((2 * blur + 1) * (2 * blur + 1)) as u32, opacity);
    // Moving does not enter into it: the picture is already of what is seen.
    let (across, down) = look.axes(at);
    let width = area.size.w as usize;
    let first = (area.left() - at.left()) as usize;
    let mut held: Option<usize> = None;
    let mut run = [Color::TRANSPARENT; RUN_LEN];
    for y in area.top()..area.bottom() {
        let row = if down.is_some() {
            at.bottom() - 1 - y
        } else {
            y - at.top()
        } as usize;
        // The columns' sums carry from one row to the next one beside it.
        match held {
            Some(was) if row == was + 1 => {
                sum_row(taken, was, false);
                sum_row(taken, row + 2 * blur, true);
            }
            Some(was) if row + 1 == was => {
                sum_row(taken, was + 2 * blur, false);
                sum_row(taken, row, true);
            }
            _ => {
                taken.sums.fill([0; 3]);
                (row..=row + 2 * blur).for_each(|r| sum_row(taken, r, true));
            }
        }
        held = Some(row);

        let whole = at.size.w as usize;
        let column = |i: usize| {
            if across.is_some() {
                whole - 1 - (first + i)
            } else {
                first + i
            }
        };
        let sums = &taken.sums;
        let add = |window: &mut [u32; 3], c: usize| {
            if let Some(sum) = sums.get(c) {
                (0..3).for_each(|i| window[i] += u32::from(sum[i]));
            }
        };
        let take = |window: &mut [u32; 3], c: usize| {
            if let Some(sum) = sums.get(c) {
                (0..3).for_each(|i| window[i] -= u32::from(sum[i]));
            }
        };
        let mut window = [0u32; 3];
        (column(0)..=column(0) + 2 * blur).for_each(|c| add(&mut window, c));
        let down_it = match look.side {
            Side::Above => Some(y - at.top()),
            Side::Below => Some(at.bottom() - 1 - y),
            Side::Left | Side::Right => None,
        };
        let row_left = down_it.map(|d| left_at(look.fade, d, at.size.h));
        let mut done = 0;
        while done < width {
            let count = (width - done).min(RUN_LEN);
            let mut any = false;
            for (n, slot) in run[..count].iter_mut().enumerate() {
                let i = done + n;
                if i > 0 {
                    let (was, now) = (column(i - 1), column(i));
                    if now > was {
                        take(&mut window, was);
                        add(&mut window, now + 2 * blur);
                    } else {
                        take(&mut window, was + 2 * blur);
                        add(&mut window, now);
                    }
                }
                if window == [0; 3] {
                    *slot = Color::TRANSPARENT;
                    continue;
                }
                let left = row_left.unwrap_or_else(|| {
                    let along = if look.side == Side::Left {
                        first + i
                    } else {
                        whole - 1 - (first + i)
                    };
                    left_at(look.fade, along as i32, at.size.w)
                });
                *slot = light(window, gain, left);
                any |= slot.a != 0;
            }
            if any {
                surface.blend_span(area.left() + done as i32, y, &run[..count]);
            }
            done += count;
        }
    }
}

/// Paints what is reflected through a surface, moved by two distances and
/// kept inside a box.
type Seen<'a> = dyn FnMut(&mut dyn Surface, (i32, i32), Rect) + 'a;

/// Draw reflection `id`, which stands at `at`, within each of `clips`:
/// `draw` paints the scene, less its reflections, through the surface it is
/// given.
///
/// A surface that cannot be read back has nothing drawn: all but the
/// brightest of a reflection would be lost and the rest come out solid.
#[allow(clippy::too_many_arguments)] // The node, where, how strongly and what of.
pub(super) fn paint<S: Surface + ?Sized>(
    surface: &mut S,
    tree: &Tree,
    id: NodeId,
    look: &Reflection,
    at: Rect,
    clips: &[Rect],
    opacity: u8,
    draw: &mut Seen<'_>,
) {
    if !surface.caps().contains(Caps::READ_BACK) || !clips.iter().any(|c| c.intersects(at)) {
        return;
    }
    // Where it is on the screen, which inside a transition or a leaning
    // group is not where it is being drawn.
    let Some(stands) = tree.absolute_rect(id) else {
        return;
    };
    let Some(mut taken) = tree.take_reflection(id, look, stands) else {
        return;
    };
    if let Some(stale) = taken.stale.take() {
        let mut canvas = Canvas {
            pixels: &mut taken.pixels,
            size: taken.size,
        };
        canvas.clear(stale);
        let sees = look.sees(stands);
        let blur = look.blur.min(MAX_BLUR) as i32;
        draw(&mut canvas, (blur - sees.left(), blur - sees.top()), stale);
    }
    for clip in clips {
        let shown = at.intersection(*clip);
        if let Some(area) = shown.and_then(|a| super::clip(surface, a)) {
            lay(surface, &mut taken, look, at, area, opacity);
        }
    }
    tree.put_reflection(id, taken);
}
