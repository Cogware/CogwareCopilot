// SPDX-License-Identifier: GPL-3.0-only
//! A widget drawn turned: drawn upright into its picture, and the picture
//! turned onto the surface.
//!
//! Nothing here knows what any widget looks like. The widget is drawn by
//! the code that always draws it, haze and shadow and all, into a surface
//! that keeps how clear each pixel is; every pixel of the screen the turned
//! picture covers is then taken from between the four of the picture it
//! falls among. The picture is kept, so a repaint that the widget did not
//! cause only turns it again, and a change inside it redraws only the part
//! the tree marked.

use crate::trig::ONE;
use crate::widget::NodeId;
use crate::widget::Tree;
use crate::widget::turn::{Pixel, Spin, Taken};
use crate::{Caps, Color, PixelFormat, Rect, Size, Surface};

/// The most pixels blended in one call.
const RUN_LEN: usize = 64;

/// Fractional bits of a place in the picture: those of [`ONE`].
const FRAC: u32 = ONE.trailing_zeros();

/// A picture being drawn into: a surface that keeps each pixel's alpha.
pub(super) struct Canvas<'a> {
    /// The picture, row by row.
    pub(super) pixels: &'a mut [Pixel],
    /// How large it is.
    pub(super) size: Size,
}

impl Canvas<'_> {
    /// The pixels of row `y` from `x`, at most `count` of them.
    fn row(&mut self, x: i32, y: i32, count: usize) -> &mut [Pixel] {
        let (w, h) = (self.size.w as usize, self.size.h as usize);
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return &mut [];
        };
        if x >= w || y >= h {
            return &mut [];
        }
        let from = y * w + x;
        let to = from + count.min(w - x);
        self.pixels.get_mut(from..to).unwrap_or(&mut [])
    }

    /// Make `area` clear again.
    pub(super) fn clear(&mut self, area: Rect) {
        for y in area.top()..area.bottom() {
            self.row(area.left(), y, area.size.w as usize).fill([0; 4]);
        }
    }
}

/// `color` with nothing showing through it, as a picture holds it.
fn solid(color: Color) -> Pixel {
    [color.r, color.g, color.b, 255]
}

impl Surface for Canvas<'_> {
    fn size(&self) -> Size {
        self.size
    }

    fn format(&self) -> PixelFormat {
        PixelFormat::Bgrx8888
    }

    fn caps(&self) -> Caps {
        Caps::READ_BACK
    }

    // A fill hides what is under it whatever alpha its colour carries, as
    // it does on a screen, which has no alpha to keep.
    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        self.row(x, y, count as usize).fill(solid(color));
    }

    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        for (px, color) in self.row(x, y, src.len()).iter_mut().zip(src) {
            *px = solid(*color);
        }
    }

    fn blend_span(&mut self, x: i32, y: i32, src: &[Color]) {
        for (px, color) in self.row(x, y, src.len()).iter_mut().zip(src) {
            let a = u32::from(color.a);
            if a == 255 {
                *px = solid(*color);
            } else if a > 0 {
                let over = |c: u8, under: u8| {
                    ((u32::from(c) * a + u32::from(under) * (255 - a) + 127) / 255) as u8
                };
                *px = [
                    over(color.r, px[0]),
                    over(color.g, px[1]),
                    over(color.b, px[2]),
                    over(255, px[3]),
                ];
            }
        }
    }

    fn present(&mut self, _damage: Option<Rect>) {}
}

/// The pixel of `taken` at (`x`, `y`), clear past any edge of it.
fn pixel(taken: &Taken, x: i64, y: i64) -> Pixel {
    let (w, h) = (i64::from(taken.size.w), i64::from(taken.size.h));
    if x < 0 || y < 0 || x >= w || y >= h {
        return [0; 4];
    }
    let found = taken.pixels.get((y * w + x) as usize);
    found.copied().unwrap_or([0; 4])
}

/// What the picture shows at (`u`, `v`), each with [`FRAC`] fractional bits
/// and measured to the centre of its first pixel: taken from between the
/// four pixels round it.
fn sample(taken: &Taken, u: i64, v: i64, smooth: bool) -> Color {
    // One pixel or another, to the nearest, where edges are to stay hard.
    let half = i64::from(ONE / 2);
    let (u, v) = if smooth {
        (u, v)
    } else {
        let whole = |at: i64| (at + half) & !i64::from(ONE - 1);
        (whole(u), whole(v))
    };
    let (x, y) = (u >> FRAC, v >> FRAC);
    // Out of 256, which is as fine as a channel is.
    let part = |at: i64| ((at & i64::from(ONE - 1)) >> (FRAC - 8)) as u32;
    let (fx, fy) = (part(u), part(v));
    let near = pixel(taken, x, y);
    let mixed: [u32; 4] = if fx == 0 && fy == 0 {
        near.map(u32::from)
    } else {
        let (right, below) = (pixel(taken, x + 1, y), pixel(taken, x, y + 1));
        let across = pixel(taken, x + 1, y + 1);
        core::array::from_fn(|i| {
            let top = u32::from(near[i]) * (256 - fx) + u32::from(right[i]) * fx;
            let bottom = u32::from(below[i]) * (256 - fx) + u32::from(across[i]) * fx;
            (top * (256 - fy) + bottom * fy + (1 << 15)) >> 16
        })
    };
    let a = mixed[3].min(255);
    match a {
        0 => Color::TRANSPARENT,
        255 => Color::rgb(mixed[0] as u8, mixed[1] as u8, mixed[2] as u8),
        // Kept multiplied by the alpha, and a surface blends what is not.
        _ => {
            let whole = |c: u32| ((c * 255 + a / 2) / a).min(255) as u8;
            Color::rgba(whole(mixed[0]), whole(mixed[1]), whole(mixed[2]), a as u8)
        }
    }
}

/// Blend the picture `taken` of a widget standing at `at`, turned as `spin`
/// says, over what of `clip` it covers.
fn lay<S: Surface + ?Sized>(
    surface: &mut S,
    taken: &Taken,
    spin: Spin,
    at: Rect,
    clip: Rect,
    smooth: bool,
) {
    let all = at.inset(-(taken.pad as i32));
    let covered = spin.bounds(all).intersection(clip);
    let Some(area) = covered.and_then(|a| super::clip(surface, a)) else {
        return;
    };
    let (sin, cos) = (i64::from(spin.sin), i64::from(spin.cos));
    // The middle of the picture, doubled, and half a pixel back to the
    // centre of its first.
    let middle = |length: u32| (i64::from(length) - 1) * i64::from(ONE) / 2;
    let (mu, mv) = (middle(taken.size.w), middle(taken.size.h));
    let mut run = [Color::TRANSPARENT; RUN_LEN];
    for y in area.top()..area.bottom() {
        // From the centre of the turn to the centre of each pixel, doubled.
        let dy = 2 * i64::from(y) + 1 - i64::from(spin.centre2.1);
        let dx = 2 * i64::from(area.left()) + 1 - i64::from(spin.centre2.0);
        // Turned back, which is where in the picture the pixel came from.
        // Shifted, because a division rounds towards zero and would put a
        // pixel elsewhere for a row begun left of the centre than right.
        let mut u = ((dx * cos + dy * sin) >> 1) + mu;
        let mut v = ((dy * cos - dx * sin) >> 1) + mv;
        let mut x = area.left();
        while x < area.right() {
            let count = ((area.right() - x) as usize).min(RUN_LEN);
            let mut any = false;
            for slot in &mut run[..count] {
                *slot = sample(taken, u, v, smooth);
                any |= slot.a != 0;
                (u, v) = (u + cos, v - sin);
            }
            if any {
                surface.blend_span(x, y, &run[..count]);
            }
            x += count as i32;
        }
    }
}

/// Paints a widget upright through a surface, moved by two distances and
/// kept inside a box.
type Upright<'a> = dyn FnMut(&mut dyn Surface, (i32, i32), Rect) + 'a;

/// Draw node `id`, which stands at `at`, turned, within each of `clips`:
/// `draw` paints it upright through the surface it is given, moved by the
/// two distances and within the box, and the turn is blended when
/// `smooth`. `false`, with nothing drawn, when the
/// node does not turn or has no picture to turn.
pub(super) fn paint<S: Surface + ?Sized>(
    surface: &mut S,
    tree: &Tree,
    id: NodeId,
    at: Rect,
    clips: &[Rect],
    smooth: bool,
    draw: &mut Upright<'_>,
) -> bool {
    let turn = tree.turn(id);
    if turn.is_none() {
        return false;
    }
    let Some(mut taken) = tree.take_picture(id) else {
        return false;
    };
    let whole = Rect::new(0, 0, taken.size.w, taken.size.h);
    if let Some(stale) = taken.stale.and_then(|s| s.intersection(whole)) {
        let mut canvas = Canvas {
            pixels: &mut taken.pixels,
            size: taken.size,
        };
        canvas.clear(stale);
        let pad = taken.pad as i32;
        let shift = (pad.wrapping_sub(at.left()), pad.wrapping_sub(at.top()));
        draw(&mut canvas, shift, stale);
    }
    let spin = Spin::of(at, turn.degrees);
    for clip in clips {
        lay(surface, &taken, spin, at, *clip, smooth);
    }
    tree.put_picture(id, taken.pixels);
    true
}

#[cfg(test)]
mod tests;
