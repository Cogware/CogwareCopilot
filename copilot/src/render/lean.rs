// SPDX-License-Identifier: GPL-3.0-only
//! A widget drawn leaning: each row moved sideways by how far it is from
//! the foot of the box.
//!
//! Nothing here knows what any widget looks like. The widget is drawn
//! upright, by the code that always draws it, into a surface that slides
//! its rows, so a bank of cells, a row of digits and a lamp all lean the
//! same way and a new kind of widget leans without being taught to. The
//! lean is taken out of the width, so the widget never leaves its box and
//! the damage it does is still the box's.

use crate::widget::Kind;
use crate::widget::lean::{FRAC, SEAM_ROWS, Slant};
use crate::{Color, PixelFormat, Rect, Size, Surface};

use super::{Resources, draw_kind};

pub use crate::widget::lean::MAX_LEAN;

/// The most pixels resampled in one call.
const RUN_LEN: usize = 64;

/// The fewest pixels a span is resampled in.
const SHORT_LEN: usize = 8;

/// A span slid part of a pixel along: one pixel longer than it was.
#[derive(Clone, Copy)]
struct Spread<'a> {
    /// The span as it was given.
    src: &'a [Color],
    /// What its first pixel comes to.
    head: Color,
    /// What the pixel past its last comes to.
    tail: Color,
    /// How far it slid, out of 256.
    part: u32,
}

impl Spread<'_> {
    /// Pixel `i` of it.
    fn pixel(&self, i: usize) -> Color {
        if i == 0 {
            return self.head;
        }
        match (self.src.get(i - 1), self.src.get(i)) {
            (Some(before), Some(after)) => between(*before, *after, self.part),
            _ => self.tail,
        }
    }
}

/// `color` as it lies over a pixel it covers `cover` out of 256 of.
fn faint(color: Color, cover: u32) -> Color {
    let alpha = (u32::from(color.a) * cover) >> FRAC;
    Color::rgba(color.r, color.g, color.b, alpha as u8)
}

/// What a pixel shows that is `part` out of 256 covered by `before` and
/// the rest by `after`, each as clear as its own alpha.
fn between(before: Color, after: Color, part: u32) -> Color {
    if before == after {
        return after;
    }
    let (b, a) = (
        u32::from(before.a) * part,
        u32::from(after.a) * (256 - part),
    );
    let all = b + a;
    if all == 0 {
        return Color::TRANSPARENT;
    }
    let alpha = ((all + 128) >> FRAC) as u8;
    if (before.r, before.g, before.b) == (after.r, after.g, after.b) {
        return Color::rgba(after.r, after.g, after.b, alpha);
    }
    // Each colour counts for as much of the pixel as it would have covered.
    let mixed = |before: u8, after: u8| {
        ((u32::from(before) * b + u32::from(after) * a + all / 2) / all) as u8
    };
    Color::rgba(
        mixed(before.r, after.r),
        mixed(before.g, after.g),
        mixed(before.b, after.b),
        alpha,
    )
}

/// A surface that slides each row it is asked to paint.
pub(super) struct Lean<'s, S: Surface + ?Sized> {
    inner: &'s mut S,
    /// What may be painted, in the surface's own coordinates.
    clip: Rect,
    /// How far each row slides.
    slant: Slant,
    /// Whether a row's part pixel is blended or rounded away.
    smooth: bool,
    /// The part pixel a run last ended in on each of the first rows: where,
    /// and the run's colour there.
    ///
    /// Two runs that abut each cover part of the pixel between them, and
    /// blending one over the other leaves a hairline of what was
    /// underneath. The run that starts where another ended finds it here
    /// and is added to it instead.
    ///
    /// Kept for the first [`SEAM_ROWS`] rows of the clip; a taller widget's
    /// lower rows are blended as they come.
    seams: [(i32, Color); SEAM_ROWS],
}

impl<'s, S: Surface + ?Sized> Lean<'s, S> {
    /// A surface leaning what is drawn in `at` by `degrees`, the narrower
    /// box to draw it upright in, and how much of that need be drawn to
    /// paint `clip`. `None` when there is no lean or no room for it.
    pub(super) fn new(
        inner: &'s mut S,
        at: Rect,
        clip: Rect,
        degrees: i8,
        smooth: bool,
    ) -> Option<(Self, Rect, Rect)> {
        let clip = at.intersection(clip)?;
        let slant = Slant::of(at, degrees)?;
        // A part of the box nothing slides into has nothing to draw, which
        // is not the same as no lean: the widget must not be drawn upright
        // there instead.
        let nothing = Rect::new(at.left(), at.top(), 0, 0);
        let within = slant.upright_of(clip).intersection(at).unwrap_or(nothing);
        Some((
            Self {
                inner,
                clip,
                slant,
                smooth,
                seams: [(i32::MIN, Color::TRANSPARENT); SEAM_ROWS],
            },
            slant.upright,
            within,
        ))
    }

    /// How far row `y` slides: whole pixels and the part pixel beyond them,
    /// out of 256. `None` for a row that may not be painted.
    fn shift(&self, y: i32) -> Option<(i32, u32)> {
        if y < self.clip.top() || y >= self.clip.bottom() {
            return None;
        }
        let slide = self.slant.slide(y);
        if self.smooth {
            Some((slide >> FRAC, (slide & ((1 << FRAC) - 1)) as u32))
        } else {
            Some(((slide + (1 << (FRAC - 1))) >> FRAC, 0))
        }
    }

    /// Paint `count` pixels from `x` on row `y`, kept to the clip.
    fn solid(&mut self, x: i32, y: i32, count: i64, color: Color) {
        let from = i64::from(x).max(i64::from(self.clip.left()));
        let to = (i64::from(x) + count).min(i64::from(self.clip.right()));
        if to > from {
            self.inner
                .fill_span(from as i32, y, (to - from) as u32, color);
        }
    }

    /// Blend `count` pixels from `x` on row `y`, kept to the clip.
    fn run(&mut self, x: i32, y: i32, count: i64, color: Color) {
        let from = i64::from(x).max(i64::from(self.clip.left()));
        let to = (i64::from(x) + count).min(i64::from(self.clip.right()));
        if to > from {
            self.inner
                .blend_run(from as i32, y, (to - from) as u32, color);
        }
    }

    /// The slot kept for the run that last ended on row `y`, if `x` on it
    /// may be painted and the row is one whose seams are closed.
    fn seam(&mut self, x: i32, y: i32) -> Option<&mut (i32, Color)> {
        if x < self.clip.left() || x >= self.clip.right() {
            return None;
        }
        let row = usize::try_from(y - self.clip.top()).ok()?;
        self.seams.get_mut(row)
    }

    /// The colour of the run that ended in pixel `x` of row `y`, for the
    /// one run that starts there.
    fn met(&mut self, x: i32, y: i32) -> Option<Color> {
        let seam = self.seam(x, y).filter(|seam| seam.0 == x)?;
        seam.0 = i32::MIN;
        Some(seam.1)
    }

    /// Blend `cover` out of 256 of `color` over the pixel past the end of a
    /// run, and keep it for a run that starts there.
    fn finish(&mut self, x: i32, y: i32, color: Color, cover: u32) {
        if let Some(seam) = self.seam(x, y) {
            *seam = (x, color);
        }
        let ink = faint(color, cover);
        if ink.a > 0 && x >= self.clip.left() && x < self.clip.right() {
            self.inner.blend_span(x, y, &[ink]);
        }
    }

    /// What to blend over a pixel already blended with the rest of it of
    /// `before` to add `cover` out of 256 of `after`, so the two lie side
    /// by side in it rather than one over the other.
    #[inline]
    fn joined(before: Color, after: Color, cover: u32) -> Color {
        // Two pieces of one shape, which nearly every seam is between.
        if before == after && after.is_opaque() {
            return after;
        }
        let under = (u32::from(before.a) * (256 - cover)) >> FRAC;
        let ink = super::gradient::mix(after, before, under as i32, 255);
        if before.is_opaque() && after.is_opaque() {
            return Color::rgb(ink.r, ink.g, ink.b);
        }
        // What the two come to, less what the first was rounded down to.
        let both = u32::from(before.a) * (256 - cover) + u32::from(after.a) * cover;
        let over = ((both + 128) >> FRAC).saturating_sub(under);
        // What is left showing of the pixel after the first is all the
        // second has to cover, so it is that much stronger. The first took
        // less than all of the pixel, so there is always some left.
        let a = (over * 255 / (255 - under).max(1)).min(255);
        Color::rgba(ink.r, ink.g, ink.b, a as u8)
    }

    /// What to blend over pixel `x` of row `y` for the first pixel of a
    /// run or span, of `color` and covering `cover` out of 256 of it.
    fn head(&mut self, x: i32, y: i32, color: Color, cover: u32) -> Color {
        match self.met(x, y) {
            Some(before) => Self::joined(before, color, cover),
            None => faint(color, cover),
        }
    }

    /// Paint the first pixel of a run of `color`, which it covers `cover`
    /// out of 256 of, and say how many pixels are left for the run to paint
    /// whole before the `count` after it: one where the pixel met more of
    /// the run's own colour, and so is whole after all.
    fn start(&mut self, x: i32, y: i32, color: Color, cover: u32) -> i32 {
        let ink = self.head(x, y, color, cover);
        if ink == color && color.is_opaque() {
            return 1;
        }
        if ink.a > 0 && x >= self.clip.left() && x < self.clip.right() {
            self.inner.blend_span(x, y, &[ink]);
        }
        0
    }

    /// Blend `src`, fewer than [`SHORT_LEN`] pixels and clear of the clip's
    /// sides, slid as [`resample`](Self::resample) slides it.
    ///
    /// Most spans a leaning widget blends are the pixel or two at the edge
    /// of a shape, and they are most of what it costs to lean one.
    fn edge(&mut self, x: i32, y: i32, src: &[Color], part: u32) {
        let mut run = [Color::TRANSPARENT; SHORT_LEN];
        let mut before = None;
        for (slot, color) in run.iter_mut().zip(src) {
            *slot = match before {
                Some(before) => between(before, *color, part),
                None => self.head(x, y, *color, 256 - part),
            };
            before = Some(*color);
        }
        let Some(last) = before else { return };
        let end = x + src.len() as i32;
        if let Some(seam) = self.seam(end, y) {
            *seam = (end, last);
        }
        run[src.len()] = faint(last, part);
        // Blending nothing is still a pixel written.
        let from = usize::from(run[0].a == 0);
        let to = src.len() + usize::from(run[src.len()].a > 0);
        if from < to {
            self.inner.blend_span(x + from as i32, y, &run[from..to]);
        }
    }

    /// Paint `src` from `x` on row `y` slid `part` out of 256 of a pixel
    /// further: each pixel takes that much of the one before it. Copied
    /// when `copy`, and otherwise blended.
    fn resample(&mut self, x: i32, y: i32, src: &[Color], part: u32, copy: bool) {
        let (Some(first), Some(last)) = (src.first(), src.last()) else {
            return;
        };
        let len = src.len() as i64;
        let inside = x >= self.clip.left() && i64::from(x) + len < i64::from(self.clip.right());
        if !copy && inside && src.len() < SHORT_LEN {
            return self.edge(x, y, src, part);
        }
        // One pixel more than it was given: the last spills into the next.
        let within = |edge: i32| (i64::from(edge) - i64::from(x)).clamp(0, len + 1);
        let (mut at, mut to) = (within(self.clip.left()), within(self.clip.right()));
        // The first pixel may have another run's last in it already, and
        // neither part pixel is ever copied: something shows through each.
        let head = self.head(x, y, *first, 256 - part);
        if at == 0 && to > 0 {
            // Blending nothing is still a pixel written.
            if copy || head.a == 0 {
                at = 1;
            }
            if copy && head.a > 0 {
                self.inner.blend_span(x, y, &[head]);
            }
        }
        let end = (i64::from(x) + len) as i32;
        if to > len {
            if copy {
                self.finish(end, y, *last, part);
                to = len;
            } else {
                if let Some(seam) = self.seam(end, y) {
                    *seam = (end, *last);
                }
                if faint(*last, part).a == 0 {
                    to = len;
                }
            }
        }
        let spread = Spread {
            src,
            head,
            tail: faint(*last, part),
            part,
        };
        let (at, to) = (at as usize, to as usize);
        // An edge is a pixel or two, and a buffer cleared for sixty-four
        // would cost more than blending them.
        if to - at.min(to) <= SHORT_LEN {
            self.spread(
                &mut [Color::TRANSPARENT; SHORT_LEN],
                x,
                y,
                spread,
                at..to,
                copy,
            );
        } else {
            self.spread(
                &mut [Color::TRANSPARENT; RUN_LEN],
                x,
                y,
                spread,
                at..to,
                copy,
            );
        }
    }

    /// Paint pixels `which` of `spread`, counted from `x` on row `y`, a
    /// `run` at a time.
    fn spread(
        &mut self,
        run: &mut [Color],
        x: i32,
        y: i32,
        spread: Spread<'_>,
        which: core::ops::Range<usize>,
        copy: bool,
    ) {
        let mut at = which.start;
        while at < which.end {
            let count = (which.end - at).min(run.len());
            for (slot, i) in run.iter_mut().zip(at..at + count) {
                *slot = spread.pixel(i);
            }
            let px = (i64::from(x) + at as i64) as i32;
            if copy {
                self.inner.blit_span(px, y, &run[..count]);
            } else {
                self.inner.blend_span(px, y, &run[..count]);
            }
            at += count;
        }
    }

    /// The part of `src`, placed at `x`, that the clip lets through, and
    /// where it starts.
    fn kept<'a>(&self, x: i32, src: &'a [Color]) -> Option<(i32, &'a [Color])> {
        let skip = (i64::from(self.clip.left()) - i64::from(x)).max(0);
        let end = (i64::from(self.clip.right()) - i64::from(x)).min(src.len() as i64);
        if end <= skip {
            return None;
        }
        Some((
            x.saturating_add(skip as i32),
            &src[skip as usize..end as usize],
        ))
    }
}

/// Draw `kind` at `at` leaning by `degrees`, or upright where it cannot
/// lean: a pointer swings outside its box, so it has no box to lean within.
pub(super) fn draw<S: Surface + ?Sized>(
    surface: &mut S,
    kind: &Kind,
    degrees: i8,
    at: Rect,
    clip: Rect,
    res: Resources<'_>,
    antialias: bool,
) {
    if !matches!(kind, Kind::Needle { .. })
        && let Some((mut leaned, upright, within)) =
            Lean::new(surface, at, clip, degrees, antialias)
    {
        return draw_kind(&mut leaned, kind, upright, within, res, antialias);
    }
    draw_kind(surface, kind, at, clip, res, antialias);
}

impl<S: Surface + ?Sized> Surface for Lean<'_, S> {
    fn size(&self) -> Size {
        self.inner.size()
    }

    fn format(&self) -> PixelFormat {
        self.inner.format()
    }

    // A group's haze is drawn through this surface, and asks whether a
    // blend reaches the glass.
    fn caps(&self) -> crate::surface::Caps {
        use crate::surface::Caps;
        if self.inner.caps().contains(Caps::READ_BACK) {
            Caps::READ_BACK
        } else {
            Caps::NONE
        }
    }

    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        let Some((whole, part)) = self.shift(y) else {
            return;
        };
        let x = x.saturating_add(whole);
        if part == 0 || count == 0 {
            return self.solid(x, y, i64::from(count), color);
        }
        // Slid part of a pixel along, the run covers that much less of its
        // first pixel and that much of the one past its last.
        let more = self.start(x, y, color, 256 - part);
        let whole = i64::from(count) - 1 + i64::from(more);
        self.solid(x.saturating_add(1 - more), y, whole, color);
        self.finish(x.saturating_add(count as i32), y, color, part);
    }

    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        let Some((whole, part)) = self.shift(y) else {
            return;
        };
        let x = x.saturating_add(whole);
        if part > 0 {
            return self.resample(x, y, src, part, true);
        }
        if let Some((x, src)) = self.kept(x, src) {
            self.inner.blit_span(x, y, src);
        }
    }

    fn blend_span(&mut self, x: i32, y: i32, src: &[Color]) {
        let Some((whole, part)) = self.shift(y) else {
            return;
        };
        let x = x.saturating_add(whole);
        if part > 0 {
            return self.resample(x, y, src, part, false);
        }
        if let Some((x, src)) = self.kept(x, src) {
            self.inner.blend_span(x, y, src);
        }
    }

    fn blend_run(&mut self, x: i32, y: i32, count: u32, color: Color) {
        let Some((whole, part)) = self.shift(y) else {
            return;
        };
        let x = x.saturating_add(whole);
        if part == 0 || count == 0 {
            return self.run(x, y, i64::from(count), color);
        }
        let more = self.start(x, y, color, 256 - part);
        let whole = i64::from(count) - 1 + i64::from(more);
        self.run(x.saturating_add(1 - more), y, whole, color);
        self.finish(x.saturating_add(count as i32), y, color, part);
    }

    fn present(&mut self, _damage: Option<Rect>) {}
}

#[cfg(test)]
mod tests;
