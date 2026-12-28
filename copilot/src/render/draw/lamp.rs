// SPDX-License-Identifier: GPL-3.0-only
//! A tell-tale lamp: its body, its symbol and the words on it.
//!
//! Either the print is the lamp, and nothing else of the box is drawn, or
//! the body is the lamp and the print sits over it in a colour that never
//! changes. A `mask` is what says which.

use crate::font::Font;
use crate::render::symbol::{Style, styled};
use crate::widget::outline::Outline;
use crate::widget::symbol::Print;
use crate::widget::{Align, Symbol, VAlign};
use crate::{Color, Rect, Surface};

use super::draw_text;

/// Draw a lamp lit to `ink` in `at`. `mask` is the colour of print laid
/// over a body that lights whole; without one the print itself lights.
#[allow(clippy::too_many_arguments)] // The lamp's parts, each its own property.
pub(super) fn lamp<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    ink: Color,
    symbol: Option<Symbol>,
    mask: Option<Color>,
    print: &Print,
    font: &Font<'_>,
    antialias: bool,
) {
    let worded = !print.legend.is_empty();
    let body_lit = mask.is_some() || (symbol.is_none() && !worded);
    if body_lit {
        // A shape of the lamp's own with nothing printed on it is the
        // lamp's symbol, and is drawn hollow as a built-in one is.
        if print.hollow && symbol.is_none() && !worded && !print.shape.is_box() {
            traced(surface, at, clip, print, ink, antialias);
        } else {
            body(surface, at, clip, print, ink, antialias);
        }
        // Kept to the box, which is all a change of level repaints.
        if let Some(clip) = at.intersection(clip) {
            for line in &print.strokes {
                let (points, width) = (&line.points[..], line.width);
                crate::render::plot::polyline(
                    surface, at, clip, points, width, ink, ink, false, antialias,
                );
            }
        }
        if let Some(border) = print.border {
            edge(surface, at, clip, print, border, antialias);
        }
    }
    // What the symbol and the words are drawn in: the mask's colour over a
    // lit body, the lamp's own when they are the lamp.
    let Some(printed) = mask.or((!body_lit).then_some(ink)) else {
        return;
    };
    let mag = print.scale.max(1);
    let text_h = (u32::from(font.cell_h) * u32::from(mag)).min(at.size.h);
    // Words go under a symbol, and in the middle of a lamp with none.
    let (above, words) = match (symbol.is_some(), worded) {
        (true, true) => (
            Rect::new(at.left(), at.top(), at.size.w, at.size.h - text_h),
            Rect::new(at.left(), at.bottom() - text_h as i32, at.size.w, text_h),
        ),
        _ => (at, at),
    };
    if let Some(symbol) = symbol {
        let style = if print.hollow {
            Style::Hollow(print.stroke)
        } else {
            Style::Solid
        };
        let above = sized(above, print.symbol_scale);
        styled(surface, above, clip, symbol, printed, style, antialias);
        if let (Some(border), false) = (print.border, body_lit) {
            let rim = Style::Rim(print.stroke);
            styled(surface, above, clip, symbol, border, rim, antialias);
        }
    }
    if worded && !printed.is_transparent() {
        draw_text(
            surface,
            &print.legend,
            printed,
            words,
            clip,
            font,
            mag,
            Align::Center,
            VAlign::Middle,
            antialias,
        );
    }
}

/// The middle of `room`, `scale` as large: where a symbol of that size goes.
fn sized(room: Rect, scale: f32) -> Rect {
    if !(scale > 0.0 && scale < 1.0) {
        return room;
    }
    let part = |length: u32| ((length as f32 * scale + 0.5) as u32).max(1);
    let (w, h) = (part(room.size.w), part(room.size.h));
    let (dx, dy) = (room.size.w.saturating_sub(w), room.size.h.saturating_sub(h));
    Rect::new(
        room.left().saturating_add(dx as i32 / 2),
        room.top().saturating_add(dy as i32 / 2),
        w,
        h,
    )
}

/// Fill the lamp's body in `ink`: the whole of its shape, or with a border
/// and a gap, the shape drawn that much smaller inside the border.
fn body<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    print: &Print,
    ink: Color,
    antialias: bool,
) {
    let shape = &print.shape;
    if shape.is_box() && !print.strokes.is_empty() {
        return;
    }
    if !print.parts.is_empty() {
        // Several outlines joined into one path, which only a fill by
        // rows reads as the separate pieces it is.
        let Some(area) = at.intersection(clip).filter(|_| !ink.is_transparent()) else {
            return;
        };
        let points = Some(&shape.points[..]);
        let vertex = |i: usize| crate::render::cut::place(at, points, antialias, i);
        let n = shape.points.len();
        return crate::render::outline::fill_scanned(surface, area, vertex, n, ink, antialias);
    }
    if print.border.is_none() || print.gap == 0 {
        return super::round_rect::block(surface, at, clip, shape, ink, antialias);
    }
    // A box's border lies wholly inside it; a line round a shape of its
    // own is centred on the outline, and half of it is inside.
    let line = if shape.is_box() {
        print.stroke
    } else {
        print.stroke / 2
    };
    let inset = line.saturating_add(print.gap);
    let within = at.inset(inset.min(i32::MAX as u32) as i32);
    if shape.is_box() && shape.corners.is_empty() {
        // The corners keep their centres, so the gap is even round them.
        let inner = Outline::boxed(shape.radius.saturating_sub(inset));
        super::round_rect::block(surface, within, clip, &inner, ink, antialias);
    } else {
        super::round_rect::block(surface, within, clip, shape, ink, antialias);
    }
}

/// Draw the lamp's own shape as a line `stroke` thick in `ink`.
///
/// The line is laid half its thickness inside the box and cut to it, so a
/// hollow shape is no larger than the solid one and lights nothing outside
/// the lamp's own rectangle, which is all a change of level repaints.
fn traced<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    print: &Print,
    ink: Color,
    antialias: bool,
) {
    let Some(clip) = at.intersection(clip) else {
        return;
    };
    let half = (print.stroke / 2).min(at.size.w / 2).min(at.size.h / 2) as i32;
    let within = at.inset(half);
    for points in print.outlines() {
        let (width, closed) = (print.stroke, true);
        crate::render::plot::polyline(
            surface, within, clip, points, width, ink, ink, closed, antialias,
        );
    }
}

/// Draw the border round a lamp's body: a frame for a box, and a line
/// through the points of a shape of its own.
fn edge<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    print: &Print,
    color: Color,
    antialias: bool,
) {
    let shape = &print.shape;
    if print.fills_box() {
        super::frame::frame(
            surface,
            at,
            clip,
            color,
            print.stroke,
            shape.radius,
            antialias,
        );
    } else {
        for points in print.outlines() {
            let (width, closed) = (print.stroke, true);
            crate::render::plot::polyline(
                surface, at, clip, points, width, color, color, closed, antialias,
            );
        }
    }
}
