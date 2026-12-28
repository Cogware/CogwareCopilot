// SPDX-License-Identifier: GPL-3.0-only
//! A dial's pointer: a stroke, a blade, an outline or a picture, turned about
//! the pivot.
//!
//! Every shape is described in the pointer's own frame -- so far along it, so
//! far to one side -- and turned to the reading here. The sweep is the one
//! [`super::draw`]'s arc and [`super::gauge`]'s scale use, so the three stacked
//! in one node agree about where a value sits.

use crate::asset::{Image, ImageTable};
use crate::trig::{ONE, cos, sin};
use crate::widget::pointer::{OUTLINE_REACH, Pointer};
use crate::widget::{Kind, NeedleShape};
use crate::{Color, Point, Rect, Surface};

use super::aa::{Run, ceil_i, floor_i};
use super::gauge::{point_at, to_brad};
use super::outline::fill_outline;
use super::shape::{disc, line};

/// The most points an outline is drawn from, which is what the polygon fill
/// underneath can sort on one scanline without dropping a crossing.
const MAX_OUTLINE: usize = 32;

/// How a pointer looks, apart from where it points.
#[derive(Clone, Copy, Debug)]
pub struct Needle<'a> {
    /// What it is drawn as.
    pub shape: NeedleShape,
    /// Its width, at the pivot end for a blade.
    pub width: u32,
    /// Its colour. A picture brings its own.
    pub color: Color,
    /// A blade's width at the far end.
    pub tip: u32,
    /// How far it runs back past the pivot.
    pub tail: u32,
    /// How far out from the pivot it begins.
    pub inset: u32,
    /// How far it reaches from the pivot, or 0 for the rim.
    pub length: u32,
    /// An outline's points, in fractions of the length.
    pub points: &'a [(f32, f32)],
    /// The picture, for a pointer that is one. `None` draws nothing.
    pub image: Option<&'a Image>,
    /// Where in the picture the pivot is, in fractions of its width and of
    /// its height from the top.
    pub pivot: Option<(f32, f32)>,
    /// Radius of the disc over the pivot, and its colour.
    pub hub: u32,
    /// The hub's colour.
    pub hub_color: Color,
    /// Radius of a second disc over the hub, and its colour.
    pub cap: u32,
    /// The cap's colour.
    pub cap_color: Color,
}

/// The pointer's frame on the glass: its pivot and the two unit vectors that
/// run along it and to its right.
#[derive(Clone, Copy)]
struct Frame {
    pivot: (f32, f32),
    along: (f32, f32),
    right: (f32, f32),
}

impl Frame {
    /// Where the point `a` along and `s` to the right lands, in pixels.
    fn place(&self, a: f32, s: f32) -> (f32, f32) {
        (
            self.pivot.0 + self.along.0 * a + self.right.0 * s,
            self.pivot.1 + self.along.1 * a + self.right.1 * s,
        )
    }

    /// The pixel at (`x`, `y`) in the pointer's frame: how far along, and how
    /// far to the right.
    fn locate(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (x - self.pivot.0, y - self.pivot.1);
        (
            dx * self.along.0 + dy * self.along.1,
            dx * self.right.0 + dy * self.right.1,
        )
    }
}

/// Draw a pointer about the centre of `at`, at `value` of the way round the
/// sweep from `start_deg` to `end_deg`.
///
/// The hub and its cap are drawn last, over the pivot end of whatever the
/// pointer is.
#[allow(clippy::too_many_arguments)] // A sweep, a reading and a look.
pub fn needle<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    start_deg: i32,
    end_deg: i32,
    value: f32,
    look: &Needle<'_>,
    antialias: bool,
) {
    let w = at.size.w as i32;
    let h = at.size.h as i32;
    let radius = w.min(h) / 2;
    if radius <= 0 {
        return;
    }
    let cx = at.left() + w / 2;
    let cy = at.top() + h / 2;
    let start_brad = to_brad(start_deg);
    let sweep = to_brad(end_deg).saturating_sub(start_brad);
    let angle = start_brad.saturating_add((value * sweep as f32) as i32);
    let reach = Pointer::of(
        radius,
        look.shape,
        look.width,
        look.tip,
        look.tail,
        look.inset,
        look.length,
        look.points,
        look.pivot,
    );
    pointer(surface, clip, cx, cy, angle, radius, reach, look, antialias);
}

/// Draw the pointer and its hub about (`cx`, `cy`), already turned to `angle`.
#[allow(clippy::too_many_arguments)] // The pivot, the turn, the reach and the look.
fn pointer<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    cx: i32,
    cy: i32,
    angle: i32,
    radius: i32,
    reach: Pointer,
    look: &Needle<'_>,
    antialias: bool,
) {
    // From pixel centre to pixel centre, which is where the integer path
    // aims, so a pointer drawn either way sits on the same pixels.
    let frame = Frame {
        pivot: (cx as f32 + 0.5, cy as f32 + 0.5),
        along: (
            cos(angle) as f32 / ONE as f32,
            sin(angle) as f32 / ONE as f32,
        ),
        right: (
            -(sin(angle) as f32) / ONE as f32,
            cos(angle) as f32 / ONE as f32,
        ),
    };

    match look.shape {
        NeedleShape::Bar => stroke(surface, clip, cx, cy, angle, &frame, reach, look, antialias),
        NeedleShape::Taper => {
            let (base, tip) = (look.width.max(1) as f32 / 2.0, look.tip as f32 / 2.0);
            let blade = [
                (reach.from, -base),
                (reach.to, -tip),
                (reach.to, tip),
                (reach.from, base),
            ];
            outline(surface, clip, &frame, &blade, look.color, antialias);
        }
        NeedleShape::Points => {
            let mut shape = [(0.0f32, 0.0f32); MAX_OUTLINE];
            let mut n = 0;
            for &(along, across) in look.points.iter().take(MAX_OUTLINE) {
                if along.is_nan() || across.is_nan() {
                    continue;
                }
                let unit = radius_or(look.length, radius);
                shape[n] = (
                    along.clamp(-OUTLINE_REACH, OUTLINE_REACH) * unit,
                    across.clamp(-OUTLINE_REACH, OUTLINE_REACH) * unit,
                );
                n += 1;
            }
            outline(surface, clip, &frame, &shape[..n], look.color, antialias);
        }
        NeedleShape::Image => {
            if let Some(image) = look.image {
                picture(surface, clip, &frame, reach, image, antialias);
            }
        }
    }

    let pivot = Point { x: cx, y: cy };
    for (r, color) in [(look.hub, look.hub_color), (look.cap, look.cap_color)] {
        if r == 0 || color.is_transparent() {
            continue;
        }
        if antialias {
            // Half a pixel more, to match the disc the integer path draws,
            // which spans 2r + 1.
            super::aa::disc(surface, clip, frame.pivot, r as f32 + 0.5, color, true);
        } else {
            disc(
                surface,
                pivot,
                i32::try_from(r).unwrap_or(i32::MAX),
                color,
                clip,
            );
        }
    }
}

/// Draw `kind` if it is a needle, returning whether it was.
pub(super) fn of_kind<S: Surface + ?Sized>(
    surface: &mut S,
    kind: &Kind,
    at: Rect,
    clip: Rect,
    images: &ImageTable,
    antialias: bool,
) -> bool {
    let Kind::Needle {
        start,
        end,
        value,
        width,
        color,
        hub,
        shape,
        tip,
        tail,
        inset,
        length,
        points,
        image,
        pivot,
        hub_color,
        cap,
        cap_color,
    } = kind
    else {
        return false;
    };
    let look = Needle {
        shape: *shape,
        width: *width,
        color: *color,
        tip: *tip,
        tail: *tail,
        inset: *inset,
        length: *length,
        points,
        image: images.get(*image),
        pivot: *pivot,
        hub: *hub,
        hub_color: *hub_color,
        cap: *cap,
        cap_color: *cap_color,
    };
    let value = if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    };
    needle(surface, at, clip, *start, *end, value, &look, antialias);
    true
}

/// The length a pointer's fractions are measured against.
fn radius_or(length: u32, radius: i32) -> f32 {
    if length == 0 {
        radius.max(0) as f32
    } else {
        length as f32
    }
}

/// A stroke of one width with round ends, from where the pointer starts to
/// where it ends.
#[allow(clippy::too_many_arguments)] // The pivot twice over, and the look.
fn stroke<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    cx: i32,
    cy: i32,
    angle: i32,
    frame: &Frame,
    reach: Pointer,
    look: &Needle<'_>,
    antialias: bool,
) {
    let width = look.width.max(1);
    if antialias {
        super::aa::line(
            surface,
            clip,
            frame.place(reach.from, 0.0),
            // The tip is the integer path's tip, so the two agree to the pixel.
            {
                let tip = point_at(cx, cy, angle, reach.to as i32);
                (tip.x as f32 + 0.5, tip.y as f32 + 0.5)
            },
            width as f32,
            look.color,
            true,
        );
        return;
    }
    // Half a turn round for a tail: a negative distance at this angle is a
    // positive one at the opposite.
    let from = if reach.from < 0.0 {
        point_at(
            cx,
            cy,
            angle.wrapping_add(crate::trig::TURN / 2),
            -reach.from as i32,
        )
    } else {
        point_at(cx, cy, angle, reach.from as i32)
    };
    line(
        surface,
        from,
        point_at(cx, cy, angle, reach.to as i32),
        width,
        look.color,
        clip,
    );
}

/// The smallest rectangle of whole pixels holding `points`, cut to `clip`
/// and to the surface.
fn bounds<S: Surface + ?Sized>(surface: &S, clip: Rect, points: &[(f32, f32)]) -> Option<Rect> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in points {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    if points.is_empty() || !(x1 >= x0 && y1 >= y0) {
        return None;
    }
    let (left, top) = (floor_i(x0), floor_i(y0));
    let w = (i64::from(ceil_i(x1)) - i64::from(left) + 1).clamp(0, i64::from(u32::MAX)) as u32;
    let h = (i64::from(ceil_i(y1)) - i64::from(top) + 1).clamp(0, i64::from(u32::MAX)) as u32;
    super::clip(surface, Rect::new(left, top, w, h).intersection(clip)?)
}

/// Fill an outline given in the pointer's frame.
fn outline<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    frame: &Frame,
    shape: &[(f32, f32)],
    color: Color,
    antialias: bool,
) {
    if shape.len() < 3 || color.is_transparent() {
        return;
    }
    let mut placed = [(0.0f32, 0.0f32); MAX_OUTLINE];
    for (slot, &(a, s)) in placed.iter_mut().zip(shape) {
        *slot = frame.place(a, s);
    }
    let placed = &placed[..shape.len().min(MAX_OUTLINE)];
    // Only the rows the outline reaches: the fill walks every row it is
    // given, and the clip is usually far larger than a pointer.
    let Some(area) = bounds(surface, clip, placed) else {
        return;
    };
    fill_outline(surface, area, |i| placed[i], placed.len(), color, antialias);
}

/// Draw `image` stretched over the pointer's box and turned with it: its top
/// edge at the tip, its bottom edge at the tail.
fn picture<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    frame: &Frame,
    reach: Pointer,
    image: &Image,
    smooth: bool,
) {
    // The picture's own box, which sits to one side of the line through
    // the pivot when the pivot is off the picture's centre.
    let wide = (reach.half - reach.offset.abs()) * 2.0;
    let (near, far) = (reach.offset - wide / 2.0, reach.offset + wide / 2.0);
    let long = reach.to - reach.from;
    if !(long > 0.0 && wide > 0.0) || image.width == 0 || image.height == 0 {
        return;
    }
    let corners = [
        frame.place(reach.from, near),
        frame.place(reach.to, near),
        frame.place(reach.to, far),
        frame.place(reach.from, far),
    ];
    let Some(area) = bounds(surface, clip, &corners) else {
        return;
    };
    let (iw, ih) = (image.width as f32, image.height as f32);
    let texel = |u: i32, v: i32| {
        let u = u.clamp(0, image.width as i32 - 1) as usize;
        let v = v.clamp(0, image.height as i32 - 1) as usize;
        image.pixels[v * image.width as usize + u]
    };
    for y in area.top()..area.bottom() {
        let mut run = Run::new(surface, y);
        for x in area.left()..area.right() {
            let (a, s) = frame.locate(x as f32 + 0.5, y as f32 + 0.5);
            // Where this pixel's centre falls in the picture, in texels.
            let u = (s - near) / wide * iw;
            let v = (reach.to - a) / long * ih;
            if !(u >= 0.0 && u < iw && v >= 0.0 && v < ih) {
                run.flush();
                continue;
            }
            let color = if smooth {
                blend4(&texel, u - 0.5, v - 0.5)
            } else {
                texel(u as i32, v as i32)
            };
            if color.is_transparent() {
                run.flush();
            } else {
                run.push(x, color);
            }
        }
        run.flush();
    }
}

/// The four texels round (`u`, `v`), weighted by how near each is.
fn blend4(texel: &impl Fn(i32, i32) -> Color, u: f32, v: f32) -> Color {
    let (u0, v0) = (floor_i(u), floor_i(v));
    let (fu, fv) = (u - u0 as f32, v - v0 as f32);
    let mut sum = [0.0f32; 4];
    for (du, dv, weight) in [
        (0, 0, (1.0 - fu) * (1.0 - fv)),
        (1, 0, fu * (1.0 - fv)),
        (0, 1, (1.0 - fu) * fv),
        (1, 1, fu * fv),
    ] {
        let c = texel(u0 + du, v0 + dv);
        // Weighted by its own opacity as well, so a transparent neighbour
        // does not drag an edge towards whatever colour it happens to hold.
        let alpha = f32::from(c.a) * weight;
        sum[0] += f32::from(c.r) * alpha;
        sum[1] += f32::from(c.g) * alpha;
        sum[2] += f32::from(c.b) * alpha;
        sum[3] += alpha;
    }
    if sum[3] <= 0.0 {
        return Color::TRANSPARENT;
    }
    Color::rgba(
        (sum[0] / sum[3] + 0.5) as u8,
        (sum[1] / sum[3] + 0.5) as u8,
        (sum[2] / sum[3] + 0.5) as u8,
        (sum[3] + 0.5).min(255.0) as u8,
    )
}

#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod tests;
