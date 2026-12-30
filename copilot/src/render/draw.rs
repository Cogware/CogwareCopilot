// SPDX-License-Identifier: GPL-3.0-only
//! Drawing a single widget.
//!
//! Split from [`super::compose()`] so the tree walk and the per-widget
//! painting can be tested apart: a stacking bug and a bar-geometry bug look
//! identical on screen and are found in completely different places.

use crate::menu::rows::Rows;
use crate::surface::TextureId;
use crate::widget::Kind;
use crate::{Color, Rect, Surface};

use super::{Resources, fill_rect, image};

mod arc;
mod bar;
mod frame;
mod lamp;
pub(super) mod round_rect;
mod text;

pub(super) use crate::textbuf::TextBuf;
pub(super) use text::draw_text;

/// What a widget naming an asset or menu that does not exist is filled with.
///
/// Loud on purpose: drawing nothing is indistinguishable from a transparent
/// widget that is working correctly.
const PLACEHOLDER: Color = Color::rgb(255, 0, 255);

/// Clamp to 0.0..=1.0, treating NaN as zero.
///
/// NaN fails every comparison, so a bare `clamp` leaves it NaN and the cast to
/// a pixel count or an alpha becomes implementation-defined.
pub(super) fn clamp01(v: f32) -> f32 {
    if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) }
}

/// Fill `rect`, but never outside `clip`.
///
/// [`fill_rect`] clips only to the surface; a widget drawn during a partial
/// repaint must also stay inside the damage rectangle, or it erases
/// neighbours that were never dirty.
fn fill_clipped<S: Surface + ?Sized>(surface: &mut S, rect: Rect, clip: Rect, color: Color) {
    if let Some(r) = rect.intersection(clip) {
        fill_rect(surface, r, color);
    }
}

/// Draw one widget into `surface` at `at` (already in screen coordinates).
///
/// `clip` is the damage rectangle being repainted; nothing outside it may be
/// touched.
pub fn draw_kind<S: Surface + ?Sized>(
    surface: &mut S,
    kind: &Kind,
    at: Rect,
    clip: Rect,
    res: Resources<'_>,
    antialias: bool,
) {
    // A pointer is not confined to its node: a tail or a blade wider than
    // the dial's box sweeps glass outside it, and culling by the box would
    // leave that part of the last frame behind.
    if super::needle::of_kind(surface, kind, at, clip, res.images, antialias)
        || super::stroke::stroke_of_kind(surface, kind, at, clip, antialias)
    {
        return;
    }

    let Some(area) = at.intersection(clip) else {
        return;
    };
    if area.is_empty() {
        return;
    }

    match kind {
        Kind::Panel { background } => {
            fill_rect(surface, area, *background);
        }
        // Which page is up is carried entirely by the children's `visible`
        // flag, which the compositor already honours.
        Kind::Pager { .. } => {}
        // Made of other widgets, which only the compositor can reach.
        Kind::Reflection(_) => {}
        Kind::Menu {
            menu,
            color,
            selected,
            editing,
            scale,
            row,
            steppers,
        } => {
            let Some(m) = res.menus.iter().find(|m| &m.name == menu) else {
                fill_clipped(surface, at, clip, PLACEHOLDER);
                return;
            };
            let rows = Rows::of(m, at, res.font, *scale, *row, *steppers);
            let inks = [*color, *selected, *editing];
            super::menu::menu(surface, m, &rows, clip, res, inks, *scale, antialias);
        }
        Kind::Frame {
            color,
            width,
            radius,
        } => frame::frame(surface, at, clip, *color, *width, *radius, antialias),
        // A rate is drawn exactly as a label is: it is its own kind only so
        // that `render::fps` can find it to keep it up to date.
        Kind::Label {
            text,
            color,
            scale,
            align,
            valign,
            font,
        } => {
            if color.is_transparent() {
                return;
            }
            let font = crate::font::pick(*font, res.font, res.fonts);
            draw_text(
                surface,
                text,
                *color,
                at,
                clip,
                &font,
                (*scale).max(1),
                *align,
                *valign,
                antialias,
            );
        }
        Kind::Fps {
            text,
            color,
            scale,
            align,
            valign,
            ..
        } => {
            if color.is_transparent() {
                return;
            }
            draw_text(
                surface,
                text,
                *color,
                at,
                clip,
                res.font,
                (*scale).max(1),
                *align,
                *valign,
                antialias,
            );
        }
        Kind::Image { image: index } => {
            let Some(img) = res.images.get(*index) else {
                fill_clipped(surface, at, clip, PLACEHOLDER);
                return;
            };
            image(
                surface,
                TextureId::Image { index: *index },
                at,
                clip,
                &img.pixels,
                img.width,
                img.height,
            );
        }
        Kind::Anim { anim, frame, .. } => {
            let Some(a) = res.anims.get(*anim) else {
                fill_clipped(surface, at, clip, PLACEHOLDER);
                return;
            };
            // A frame index past the end shows the last frame rather than
            // nothing: a widget seeked out of range should look wrong in an
            // obvious way, not vanish.
            let idx = (*frame as usize).min(a.frames.len().saturating_sub(1));
            let Some(f) = a.frames.get(idx) else { return };
            image(
                surface,
                TextureId::AnimFrame {
                    anim: *anim,
                    frame: idx as u32,
                },
                at,
                clip,
                &f.pixels,
                u32::from(a.width),
                u32::from(a.height),
            );
        }
        Kind::Arc {
            start,
            end,
            value,
            thickness,
            fill,
            track,
            zones,
            segments,
            gap,
            cursor,
            cursor_size,
            lights,
        } => {
            arc::arc(
                surface,
                at,
                clip,
                *start,
                *end,
                clamp01(*value),
                *thickness,
                *fill,
                *track,
                zones,
                *segments,
                *gap,
                *cursor,
                *cursor_size,
                *lights,
                antialias,
            );
        }
        // Drawn before the cull above, which is by the node's rectangle.
        Kind::Needle { .. } => {}
        Kind::Scale {
            start,
            end,
            ticks,
            major_every,
            length,
            width,
            color,
            major_color,
            label_scale,
            label_from,
            label_to,
            label_inset,
            label_color,
            label_decimals,
        } => {
            super::gauge::scale(
                surface,
                at,
                clip,
                *start,
                *end,
                *ticks,
                *major_every,
                *length,
                *width,
                *color,
                *major_color,
                antialias,
            );
            if *label_scale > 0 {
                let numbers = super::gauge::Numerals {
                    from: *label_from,
                    to: *label_to,
                    scale: *label_scale,
                    inset: *label_inset,
                    color: *label_color,
                    decimals: *label_decimals,
                };
                super::gauge::numerals(
                    surface,
                    at,
                    clip,
                    *start,
                    *end,
                    *ticks,
                    *major_every,
                    *length,
                    &numbers,
                    res.font,
                    antialias,
                );
            }
        }
        // Drawn above, before anything is culled by its box.
        Kind::Line { .. } | Kind::Polygon { .. } => {}
        Kind::Chart {
            values,
            width,
            stroke,
            fill,
            warn,
            warn_stroke,
            warn_fill,
            danger,
            danger_stroke,
            danger_fill,
            fade_to,
            newest,
            ..
        } => {
            let style = super::plot::ChartStyle {
                width: *width,
                stroke: *stroke,
                fill: *fill,
                warn: *warn,
                warn_stroke: *warn_stroke,
                warn_fill: *warn_fill,
                danger: *danger,
                danger_stroke: *danger_stroke,
                danger_fill: *danger_fill,
                fade_to: *fade_to,
                newest: *newest,
            };
            super::plot::chart(surface, at, clip, values, style, antialias);
        }
        Kind::SevenSeg {
            text,
            color,
            ghost,
            thickness,
            digits,
            style,
        } => {
            super::segment::readout(
                surface, at, clip, text, *color, *ghost, *thickness, *digits, style, antialias,
            );
        }
        Kind::Gradient { from, to, vertical } => {
            super::gradient::gradient(surface, at, clip, *from, *to, *vertical);
        }
        Kind::Ruler(ruler) if ruler.is_plain() => {
            super::gauge::ruler(
                surface,
                at,
                clip,
                ruler.ticks,
                ruler.major_every,
                ruler.length,
                ruler.width,
                ruler.color,
                ruler.major_color,
                ruler.vertical,
            );
        }
        Kind::Ruler(ruler) => {
            let font = crate::font::pick(ruler.font, res.font, res.fonts);
            super::gauge::printed(surface, at, clip, ruler, &font, antialias);
        }
        Kind::SegBar {
            value,
            segments,
            gap,
            fill,
            fill_to,
            track,
            track_shape,
            zones,
            cursor,
            cursor_size,
            lights,
            vertical,
            profile,
            height,
            divisions,
            div_gap,
            accent,
            edges,
            columns,
        } => {
            super::segbar::seg_bar_columns(
                surface,
                at,
                clip,
                clamp01(*value),
                clamp01(*height),
                *segments,
                *gap,
                *fill,
                *fill_to,
                *track,
                *track_shape,
                zones,
                *cursor,
                *cursor_size,
                *lights,
                *vertical,
                profile,
                *divisions,
                *div_gap,
                *accent,
                edges,
                columns,
                antialias,
            );
        }
        Kind::Grid {
            pitch_x,
            pitch_y,
            columns,
            rows,
            width,
            color,
            major,
        } => {
            let (across, down) = ((*pitch_x, *columns), (*pitch_y, *rows));
            super::grid::grid_ruled(surface, at, clip, across, down, *width, *color, *major);
        }
        Kind::Led {
            color,
            level,
            off,
            symbol,
            mask,
            print,
            ..
        } => {
            // A lamp is drawn even when dark, in its unlit colour, so that a
            // driver can tell a lamp that is off from one that is not there.
            // Lighting ramps from that colour to the lit one rather than
            // scaling the lit one: a grey lens over an amber bulb is paler
            // out than lit, which no dimming of `color` reaches.
            let c = super::gradient::mix(*off, *color, (clamp01(*level) * 255.0) as i32, 255);
            let font = crate::font::pick(print.font, res.font, res.fonts);
            lamp::lamp(
                surface, at, clip, c, *symbol, *mask, print, &font, antialias,
            );
        }
        Kind::Bezel(look) => super::mech::bezel(surface, at, clip, look, antialias),
        Kind::Dial(look) => super::mech::dial(surface, at, clip, look, antialias),
        Kind::Odometer(look) => {
            let font = crate::font::pick(look.font, res.font, res.fonts);
            super::drum::drum(surface, at, clip, look, &font);
        }
        Kind::Metal(look) => super::metal::metal(surface, at, clip, look, antialias),
        Kind::Sweep(look) => super::sweep::sweep(surface, at, clip, look, antialias),
        Kind::RoundRect {
            background,
            outline,
        } => round_rect::block(surface, at, clip, outline, *background, antialias),
        Kind::Bar {
            value,
            fill,
            track,
            zones,
            vertical,
        } => {
            bar::bar(
                surface, at, clip, *value, *fill, *track, zones, *vertical, antialias,
            );
        }
    }
}

#[cfg(test)]
mod align_tests;
#[cfg(test)]
mod arc_tests;
#[cfg(test)]
mod bar_tests;
#[cfg(test)]
mod clip_tests;
#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod led_tests;
#[cfg(test)]
mod round_rect_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_support;
#[cfg(test)]
mod widget_tests;
