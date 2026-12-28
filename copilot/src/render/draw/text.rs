// SPDX-License-Identifier: GPL-3.0-only
//! One line of text in the bitmap font.
//!
//! Antialiased, a glyph is blended by its coverage; see [`smooth`]. A one-bit
//! font at its own size has no coverage to blend and is drawn the plain way
//! either way.

use crate::font::Font;
use crate::widget::{Align, VAlign};
use crate::{Color, Rect, Surface};

use super::fill_clipped;

mod smooth;

/// How far in from the left edge the first glyph starts.
///
/// `ink` is the run's width, which for fixed cells stops at the end of the
/// last one: counting the gap after the last glyph would push centred text
/// half a space to the left.
fn offset(ink: i32, at: Rect, align: Align) -> i32 {
    if matches!(align, Align::Left) || ink == 0 {
        return 0;
    }
    let slack = at.size.w as i32 - ink;
    // Never negative: text too wide for its box starts at the left edge and
    // runs off the right, which is the one direction a reader can predict.
    match align {
        Align::Left => 0,
        Align::Center => (slack / 2).max(0),
        Align::Right => slack.max(0),
    }
}

/// Draw `text` aligned within `at`, clipped to `clip`.
///
/// Text too long for `at` is clipped, never wrapped: a label is a fixed box
/// and reflowing it would move things the author positioned by hand.
/// `antialias` smooths the glyphs without moving or widening them.
#[allow(clippy::too_many_arguments)] // Each one is a distinct property of the run.
pub(in crate::render) fn draw_text<S: Surface + ?Sized>(
    surface: &mut S,
    text: &str,
    color: Color,
    at: Rect,
    clip: Rect,
    font: &Font<'_>,
    scale: u8,
    align: Align,
    valign: VAlign,
    antialias: bool,
) {
    let mag = i32::from(scale);
    // A proportional cell reaches past both ends of its glyph's advance, and
    // a glyph that overhangs has ink there: outside the box the node repaints.
    let clip = if font.is_proportional() {
        let column = Rect::new(at.left(), clip.top(), at.size.w, clip.size.h);
        match column.intersection(clip) {
            Some(inside) => inside,
            None => return,
        }
    } else {
        clip
    };
    // Blending writes spans directly, which must already be on the surface.
    let smooth = if antialias && mag > 0 && (mag > 1 || font.has_coverage()) {
        crate::render::clip(surface, clip)
    } else {
        None
    };
    let cell_w = u32::from(font.cell_w);
    let cell_h = u32::from(font.cell_h);
    let ink = (font.width_of(text).min(i32::MAX as u32) as i32).saturating_mul(mag);
    // `pen` is the left edge of the next cell, which in a proportional font
    // lies left of where the glyph's own advance is measured from.
    let mut pen = at.left() + offset(ink, at, align) - i32::from(font.origin()) * mag;
    // The glyph's own height, not the line's: there is one line, and leading
    // above and below it would only push the text off the centre it was asked
    // to sit on.
    let ink_h = cell_h as i32 * mag;
    let top = at.top()
        + match valign {
            VAlign::Top => 0,
            VAlign::Middle => ((at.size.h as i32 - ink_h) / 2).max(0),
            VAlign::Bottom => (at.size.h as i32 - ink_h).max(0),
        };

    for ch in text.chars() {
        // Everything after this glyph is further right, so none of it can
        // land inside the clip either.
        if pen >= clip.right() {
            break;
        }
        // A glyph entirely left of the clip still has to advance the pen.
        if let Some(clip) = smooth {
            smooth::glyph(surface, font, ch, pen, top, mag, clip, color);
        } else if pen + cell_w as i32 * mag > clip.left() {
            for y in 0..cell_h {
                let row_y = top + y as i32 * mag;
                // A magnified row is `mag` pixels tall, so the whole band has
                // to be off the clip before it can be skipped.
                if row_y + mag <= clip.top() || row_y >= clip.bottom() {
                    continue;
                }
                let mut x = 0;
                while x < cell_w {
                    if !font.pixel(ch, x, y) {
                        x += 1;
                        continue;
                    }
                    let start = x;
                    while x < cell_w && font.pixel(ch, x, y) {
                        x += 1;
                    }
                    // One rectangle per run of ink, magnified: at scale 12 a
                    // three-pixel run is one 36x12 fill rather than 432
                    // pixels, and one bus transaction where a span is one.
                    let run = Rect::new(
                        pen + start as i32 * mag,
                        row_y,
                        (x - start) * u32::from(scale),
                        scale.into(),
                    );
                    fill_clipped(surface, run, clip, color);
                }
            }
        }
        pen += i32::from(font.advance_of(ch)) * mag;
    }
}

#[cfg(test)]
mod proportional_tests;

#[cfg(test)]
mod tests;
