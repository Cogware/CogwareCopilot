// SPDX-License-Identifier: GPL-3.0-only
//! A ruler that prints more than ticks, or that graduates a bar.
//!
//! Every mark is placed by a fraction of the scale's length and stands on
//! one line: the ruler's own edge, or the edge of the bar it follows, curve
//! included. The numbers are placed from the marks, so nothing here can be
//! moved without the rest following.

use core::fmt::Write;

use crate::font::Font;
use crate::textbuf::TextBuf;
use crate::widget::bank::Edges;
use crate::widget::ruler::{MarkShape, Ruler};
use crate::widget::sweep::Sweep;
use crate::{Color, Rect, Surface};

use super::super::outline::fill_outline;
use super::MAX_TICKS;

mod mark;
mod text;
use mark::Look;
use text::Print;

/// How far apart, in pixels, a spine along a curved edge is sampled.
const SPINE_STEP: f32 = 6.0;

/// How far either side of a bend in a path, in pixels, the run before it
/// and the run after are asked which way they face.
const BEND: f32 = 0.05;

/// The line the marks stand on, and which way they reach from it.
struct Lay<'a> {
    vertical: bool,
    /// The left of the bar's box, in pixels.
    left: f32,
    /// The bottom of the bar's box, which both orientations measure from.
    bottom: f32,
    /// The scale's length.
    span: f32,
    /// How far the bar's box reaches across the scale.
    across: f32,
    edges: Option<&'a Edges>,
    /// The bar's box and the path through it, when the bar is a sweep: the
    /// scale then runs along the path and its reach is across the band.
    path: Option<(Rect, &'a Sweep)>,
    /// Which way the marks reach across the scale: 1.0 away from the bar's
    /// near edge, -1.0 back past it.
    out: f32,
    offset: f32,
    /// Whether a mark is centred on its place, as beside a bar, rather than
    /// kept whole inside the scale's length.
    centred: bool,
    /// The bar the marks stand beside.
    bar: Option<&'a crate::widget::ruler::Track>,
    /// Whether they stand on the cells their values light.
    on_cells: bool,
    shape: MarkShape,
    /// Whether a cut mark's length is measured down its middle.
    middle: bool,
}

impl<'a> Lay<'a> {
    fn of(at: Rect, ruler: &'a Ruler) -> Self {
        let (vertical, flip) = (ruler.vertical, ruler.flip);
        let (bar, vertical, edges) = match &ruler.track {
            Some(track) => (
                track.rect.translate(at.left(), at.top()),
                track.vertical,
                Some(&track.edges),
            ),
            // On its own a ruler graduates one of its box's edges, which is
            // a bar with no thickness lying along it.
            None => {
                let bar = match (vertical, flip) {
                    (false, false) => Rect::new(at.left(), at.top(), at.size.w, 0),
                    (false, true) => Rect::new(at.left(), at.bottom(), at.size.w, 0),
                    (true, false) => Rect::new(at.left(), at.top(), 0, at.size.h),
                    (true, true) => Rect::new(at.right(), at.top(), 0, at.size.h),
                };
                (bar, vertical, None)
            }
        };
        let path = ruler.track.as_ref().and_then(|t| t.path.as_ref());
        let (span, across) = match (path, vertical) {
            (Some(sweep), _) => (sweep.length(bar), sweep.thickness as f32),
            (None, true) => (bar.size.h as f32, bar.size.w as f32),
            (None, false) => (bar.size.w as f32, bar.size.h as f32),
        };
        Self {
            vertical,
            left: bar.left() as f32,
            bottom: bar.bottom() as f32,
            span,
            across,
            edges,
            path: path.map(|sweep| (bar, sweep)),
            // Down or right unless flipped: right is away from an upright
            // bar's near edge, and down is back past a level one's.
            out: if vertical != flip { 1.0 } else { -1.0 },
            offset: ruler.offset as f32,
            centred: ruler.track.is_some(),
            bar: ruler.track.as_ref(),
            on_cells: ruler.on_cells,
            shape: ruler.shape,
            middle: ruler.length_at_middle,
        }
    }

    /// Where the marks start `along` pixels from the scale's origin, as a
    /// reach across the bar's box.
    fn base(&self, along: f32) -> f32 {
        let far = self.out > 0.0;
        match self.edges {
            Some(edges) if self.span > 0.0 => {
                let size = (self.span, self.across);
                edges.clear(self.vertical, far, along, size, self.offset)
            }
            _ if far => self.across + self.offset,
            _ => -self.offset,
        }
    }

    fn pixel(&self, along: f32, reach: f32) -> (f32, f32) {
        if let Some((bar, sweep)) = self.path {
            // Measured as a level bar's is, from the side of the band that
            // is below a path running rightwards.
            let ((x, y), (ox, oy)) = sweep.across(bar, along);
            let k = 1.0 - 2.0 * reach / self.across.max(1.0);
            return (x + ox * k, y + oy * k);
        }
        if self.vertical {
            (self.left + reach, self.bottom - along)
        } else {
            (self.left + along, self.bottom - reach)
        }
    }

    /// Fill the four-sided piece between `a0` and `a1` along the scale,
    /// from the reaches `from` at each end out to `to` at each.
    #[allow(clippy::too_many_arguments)] // The piece's four corners and its ink.
    fn piece<S: Surface + ?Sized>(
        &self,
        surface: &mut S,
        clip: Rect,
        (a0, a1): (f32, f32),
        from: (f32, f32),
        to: (f32, f32),
        color: Color,
        antialias: bool,
    ) {
        if color.is_transparent() {
            return;
        }
        let corners = [
            self.pixel(a0, from.0),
            self.pixel(a1, from.1),
            self.pixel(a1, to.1),
            self.pixel(a0, to.0),
        ];
        quad(surface, clip, corners, color, antialias);
    }

    /// Where the reach `reach` across the band is at a bend in the path
    /// `along` pixels from its start: on the mitre between the run before
    /// the bend and the run after, so that lines drawn along the two meet.
    fn mitre(&self, bar: Rect, sweep: &Sweep, along: f32, reach: f32) -> (f32, f32) {
        let ((x, y), a) = sweep.across(bar, along - BEND);
        let (_, b) = sweep.across(bar, along + BEND);
        let half = self.across.max(1.0) / 2.0;
        let turn = 1.0 + (a.0 * b.0 + a.1 * b.1) / (half * half);
        // A path that all but doubles back has no mitre worth reaching for.
        let (mx, my) = if turn > 0.2 {
            ((a.0 + b.0) / turn, (a.1 + b.1) / turn)
        } else {
            a
        };
        let k = 1.0 - reach / half;
        (x + mx * k, y + my * k)
    }
}

/// Where a mark was drawn, for the text that goes with it.
#[derive(Clone, Copy)]
struct Stood {
    /// Its middle, in pixels along the scale.
    along: f32,
    /// The reach across the scale its inner end stands at.
    from: f32,
    /// The reach its outer end stands at.
    to: f32,
    /// How thick it is along the scale.
    thick: f32,
}

/// Fill the four-sided piece through `corners`, given in pixels.
fn quad<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    corners: [(f32, f32); 4],
    color: Color,
    antialias: bool,
) {
    // Only the rows and columns the piece is in: most of a ruler's
    // pieces are nowhere near what is being repainted.
    let (mut lo, mut hi) = (corners[0], corners[0]);
    for &(x, y) in &corners[1..] {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    let (floor, ceil) = (crate::render::aa::floor_i, crate::render::aa::ceil_i);
    let (x, y) = (floor(lo.0), floor(lo.1));
    let (w, h) = (ceil(hi.0) - x, ceil(hi.1) - y);
    let Some(area) = Rect::new(x, y, w.max(0) as u32, h.max(0) as u32).intersection(clip) else {
        return;
    };
    fill_outline(surface, area, |k| corners[k], 4, color, antialias);
}

impl Lay<'_> {
    /// Draw the line the marks stand on, `thick` pixels wide.
    fn spine<S: Surface + ?Sized>(
        &self,
        surface: &mut S,
        clip: Rect,
        thick: u32,
        color: Color,
        antialias: bool,
    ) {
        // Beside a bar the end marks straddle the ends of the scale, and the
        // line runs out to their far sides so the corner they make is square.
        let (from, _) = self.sides(0.0, thick as f32);
        let (_, to) = self.sides(1.0, thick as f32);
        let (from, to) = if self.centred {
            (from, to)
        } else {
            (0.0, self.span)
        };
        let thick = self.out * thick as f32;
        let mut run = |a0: f32, a1: f32| {
            let (b0, b1) = (self.base(a0), self.base(a1));
            let (from, to) = ((b0, b1), (b0 + thick, b1 + thick));
            self.piece(surface, clip, (a0, a1), from, to, color, antialias);
        };
        if let Some((bar, sweep)) = self.path {
            if color.is_transparent() {
                return;
            }
            // One piece a straight run of the path, its ends on the mitres
            // of the bends it runs between.
            let inner = self.base(0.0);
            let ends = |along: f32| {
                (
                    self.mitre(bar, sweep, along, inner),
                    self.mitre(bar, sweep, along, inner + thick),
                )
            };
            let (mut bend, mut from) = (0.0, ends(0.0));
            for i in 1..sweep.points.len() {
                bend += sweep.leg(bar, i);
                let to = ends(bend);
                quad(
                    surface,
                    clip,
                    [from.0, to.0, to.1, from.1],
                    color,
                    antialias,
                );
                from = to;
            }
            return;
        }
        // One piece for a straight edge; short ones along a curved one.
        let step = match self.edges {
            Some(edges) if !edges.is_empty() => SPINE_STEP,
            _ => (to - from).max(1.0),
        };
        let mut a0 = from;
        while a0 < to {
            let a1 = (a0 + step).min(to);
            run(a0, a1);
            a0 = a1;
        }
    }
}

/// Draw `ruler` in `at`: its spine, its evenly spaced ticks with a number
/// at each major one, and its own marks with their text.
pub(in crate::render) fn printed<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    ruler: &Ruler,
    font: &Font<'_>,
    antialias: bool,
) {
    let Some(clip) = at.intersection(clip).filter(|c| !c.is_empty()) else {
        return;
    };
    let lay = Lay::of(at, ruler);
    // Floored to a pixel, so a zero length or width still leaves a mark.
    let (width, length) = (ruler.width.max(1), ruler.length.max(1));
    let major_length = length.saturating_mul(3) / 2;
    if ruler.spine {
        lay.spine(surface, clip, width, ruler.color, antialias);
    }
    let ticks = ruler.ticks.min(MAX_TICKS);
    for i in 0u32..ticks {
        let fraction = if ticks == 1 {
            0.0
        } else {
            i as f32 / (ticks - 1) as f32
        };
        let major = ruler.major_every > 0 && i.is_multiple_of(ruler.major_every);
        let (thick, long, color) = if major {
            (width + 1, major_length, ruler.major_color)
        } else {
            (width, length, ruler.color)
        };
        let look = Look {
            thick,
            length: long,
            color,
        };
        let mark = lay.tick(surface, clip, lay.seat(fraction), look, antialias);
        // Numbered at the major ticks, or at every tick when none is major.
        if ruler.label_scale == 0 || (ruler.major_every > 0 && !major) {
            continue;
        }
        let mut text = TextBuf::new();
        // A number too long for the buffer prints what fitted.
        let _ = write!(
            text,
            "{:.*}",
            usize::from(ruler.label_decimals),
            ruler.value_at(fraction)
        );
        // A long tick's number is level with a short one's neighbours:
        // measured from where a major tick ends, whichever this is.
        let mark = Stood {
            to: mark.to + lay.out * (major_length - long) as f32,
            ..mark
        };
        let print = Print {
            gap: ruler.label_gap,
            color: ruler.label_color,
            font,
            scale: ruler.label_scale,
            side: Default::default(),
            shift: (0, 0),
        };
        lay.label(surface, clip, text.as_str(), mark, &print, antialias);
    }
    for mark in &ruler.marks {
        let color = mark.color.unwrap_or(ruler.major_color);
        let long = mark.length.unwrap_or(major_length);
        // Beside a bar's straight length a mark may stand past either end
        // of it; a path has nowhere past its ends to stand, and a ruler of
        // its own would only be putting the mark outside its box.
        let fraction = if lay.centred && lay.path.is_none() {
            ruler.place(mark.value)
        } else {
            ruler.fraction(mark.value)
        };
        let look = Look {
            thick: width,
            length: long,
            color,
        };
        let placed = lay.tick(surface, clip, lay.seat(fraction), look, antialias);
        let print = Print {
            gap: ruler.label_gap,
            color: mark.text_color.or(mark.color).unwrap_or(ruler.label_color),
            font,
            scale: ruler.label_scale,
            side: mark.text_side.unwrap_or(ruler.text_side),
            shift: mark.text_shift.unwrap_or(ruler.text_shift),
        };
        lay.label(surface, clip, &mark.text, placed, &print, antialias);
    }
}
