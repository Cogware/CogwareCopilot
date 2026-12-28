// SPDX-License-Identifier: GPL-3.0-only
//! A counter of numbered wheels, as a mechanical odometer has.
//!
//! Each wheel is a window onto a cylinder: the figure showing, the next one
//! coming up from below as the wheel turns, and both darkening towards the top
//! and bottom where the cylinder curves away. Every pixel is written solid, so
//! nothing here reads the surface.

use crate::font::Font;
use crate::widget::mech::{Drum, MAX_WHEELS, TURN, wheels};
use crate::{Color, Rect, Surface};

use super::gradient::mix;

/// How much of a wheel's height and width its figure fills when the scene
/// leaves the size to be fitted, in tenths.
const FIT_TENTHS: i32 = 6;

/// Fill the part of row `y` between `x0` and `x1` that is inside `clip`.
fn span<S: Surface + ?Sized>(surface: &mut S, clip: Rect, y: i32, x0: i32, x1: i32, color: Color) {
    let (x0, x1) = (x0.max(clip.left()), x1.min(clip.right()));
    if x1 > x0 {
        surface.fill_span(x0, y, (x1 - x0) as u32, color);
    }
}

/// Draw the counter `look` describes into `at`, clipped to `clip`.
pub fn drum<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    look: &Drum,
    font: &Font<'_>,
) {
    let Some(area) = at.intersection(clip).and_then(|a| super::clip(surface, a)) else {
        return;
    };
    let mut places = [0u16; MAX_WHEELS];
    let n = wheels(&look.text, look.digits, look.decimals, &mut places);
    let (h, gap) = (at.size.h as i32, look.gap as i32);
    if n == 0 || area.is_empty() {
        return;
    }
    let wheel_w = look.wheel_width(at.size.w, n);
    let (cell_w, cell_h) = (i32::from(font.cell_w), i32::from(font.cell_h));
    if wheel_w < 1 || cell_w == 0 || cell_h == 0 {
        return;
    }
    // A figure is as wide as it advances, which in a proportional font is
    // less than the cell every glyph of the face has to fit.
    let figure_w = |ch: char| font.width_of(ch.encode_utf8(&mut [0; 4])) as i32;
    let mag = if look.scale == 0 {
        (h * FIT_TENTHS / 10 / cell_h).min(wheel_w * FIT_TENTHS / 10 / figure_w('0').max(1))
    } else {
        i32::from(look.scale)
    }
    .max(1);
    let ink_h = cell_h * mag;
    let origin = i32::from(font.origin()) * mag;
    let rest = at.top() + (h - ink_h) / 2;
    let shade = if look.shade.is_nan() {
        0
    } else {
        (look.shade.clamp(0.0, 1.0) * 255.0) as i64
    };
    let whole = n - (look.decimals as usize).min(n);
    // Paint reflects what the lamp gives it, a channel at a time.
    let lamp = |c: Color| {
        let under = |paint: u8, light: u8| (u16::from(paint) * u16::from(light) / 255) as u8;
        let bulb = look.bulb;
        Color::rgba(
            under(c.r, bulb.r),
            under(c.g, bulb.g),
            under(c.b, bulb.b),
            c.a,
        )
    };
    let inks = [
        (lamp(look.color), lamp(look.drum)),
        (lamp(look.decimal_color), lamp(look.decimal_drum)),
    ];

    for y in area.top()..area.bottom() {
        // Zero on the wheel's middle row and one at its top and bottom edges,
        // squared: a cylinder seen side-on darkens slowly, then quickly.
        let off = i64::from(2 * (y - at.top()) + 1 - h);
        let dark = (shade * off * off / (i64::from(h) * i64::from(h)).max(1)) as i32;
        for (i, &place) in places[..n].iter().enumerate() {
            let x = at.left() + i as i32 * (wheel_w + gap);
            // One wheel turning is most frames' whole damage, and the rest
            // need not be walked to find they are outside it.
            if x >= area.right() || x + wheel_w <= area.left() {
                continue;
            }
            let (figure, wheel) = inks[usize::from(i >= whole)];
            let wheel = mix(wheel, Color::BLACK, dark, 255);
            if !wheel.is_transparent() {
                span(surface, area, y, x, x + wheel_w, wheel);
            }
            let figure = mix(figure, Color::BLACK, dark, 255);
            if figure.is_transparent() {
                continue;
            }
            // The figure showing has moved up by the wheel's turn, and the
            // next one follows it a wheel's height below.
            let showing = u32::from(place / TURN);
            let turned = i32::from(place % TURN) * h / i32::from(TURN);
            for (digit, top) in [(showing, rest - turned), (showing + 1, rest - turned + h)] {
                let row = (y - top).div_euclid(mag);
                if !(0..cell_h).contains(&row) {
                    continue;
                }
                let ch = char::from_digit(digit % 10, 10).unwrap_or('0');
                let left = x + (wheel_w - figure_w(ch) * mag) / 2 - origin;
                let mut col = 0;
                while col < cell_w {
                    if !font.pixel(ch, col as u32, row as u32) {
                        col += 1;
                        continue;
                    }
                    let start = col;
                    while col < cell_w && font.pixel(ch, col as u32, row as u32) {
                        col += 1;
                    }
                    // Kept inside its wheel: a figure wider than the wheel
                    // must not print onto the next one.
                    let (x0, x1) = (left + start * mag, left + col * mag);
                    span(surface, area, y, x0.max(x), x1.min(x + wheel_w), figure);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
