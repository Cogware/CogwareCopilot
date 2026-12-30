// SPDX-License-Identifier: GPL-3.0-only
//! A haze, or the soft edge of a shadow, as the widget's own light blurred.
//!
//! The widget is drawn once, by the code that always draws it, into a small
//! picture of what it lights; the picture is blurred and kept beside the
//! tree, and every repaint until the widget changes is that picture
//! stretched back and blended. It is made smaller than the widget by about
//! a quarter of the spread, which the blur hides and which is what keeps a
//! wide haze as cheap as a narrow one. A change the tree can place within
//! the widget redraws only that much of the picture, which is what keeps a
//! large widget with a small moving part cheap.

use crate::surface::Soft;
use crate::widget::shadow::glow::{Cell, Effect, Layout, Span, Work};
use crate::widget::{Node, NodeId, Tree};
use crate::{Color, Rect, Surface};

use super::Resources;

mod mask;

use mask::{FULL, Mask};

/// The most pixels blended in one call.
const RUN_LEN: usize = 64;

/// What a picture is of.
#[derive(Clone, Copy)]
pub(super) struct Light {
    /// Which of the widget's pictures it is.
    pub effect: Effect,
    /// How far it spreads, in pixels.
    pub spread: u32,
    /// The colour it is cast in. A haze keeps the widget's own colours and
    /// takes only its strength from the alpha, unless it is `recast`.
    pub color: Color,
    /// Whether a haze is cast in `color` in place of the widget's colours.
    pub recast: bool,
    /// How far the light is gathered in against what casts it, 0 to 255.
    pub core: u8,
}

/// Blend the light of node `id` as it would lie round the widget drawn at
/// `at`, clipped to `clip`.
#[allow(clippy::too_many_arguments)] // The widget, where it is, and the light.
pub(super) fn glow<S: Surface + ?Sized>(
    surface: &mut S,
    tree: &Tree,
    id: NodeId,
    at: Rect,
    clip: Rect,
    res: Resources<'_>,
    antialias: bool,
    light: Light,
) {
    let Some(node) = tree.get(id) else { return };
    let Some(layout) = Layout::of(node.rect.size, light.spread) else {
        return;
    };
    let lit = at.inset(-(light.spread as i32)).intersection(clip);
    let Some(area) = lit.and_then(|a| super::clip(surface, a)) else {
        return;
    };
    // A tree with no picture for it, for want of memory, draws no haze.
    let Some(mut store) = tree.glows() else {
        return;
    };
    let Some(picture) = store.open(id, light.effect, layout.cells()) else {
        return;
    };
    let mut develop = |part: Option<Span>| {
        let draw = Draw {
            node,
            light,
            res,
            antialias,
        };
        develop(picture.work, picture.cells, layout, draw, part);
    };
    // Each part is worked out with three times the blur's reach round it,
    // and past the cost of the whole picture the whole is the cheaper.
    let part = |span: &Span| {
        let [x0, x1, y0, y1] = layout.around(*span, 3 * layout.reach);
        (x1 + 1 - x0) as usize * (y1 + 1 - y0) as usize
    };
    let parts = picture.stale.spans();
    if *picture.fresh != Some(antialias) || parts.iter().map(part).sum::<usize>() >= layout.cells()
    {
        develop(None);
    } else {
        parts.iter().for_each(|span| develop(Some(*span)));
    }
    *picture.fresh = Some(antialias);
    picture.stale.clear();
    let (dx, dy) = layout.inset(node.rect.size);
    let row = |y: i32, x: i32, out: &mut [Cell]| cells_of(picture.cells, layout, (x, y), out);
    let origin = (at.left() - dx, at.top() - dy);
    if surface.draw_soft(&Soft::new(origin, layout.scale, area, &row)) {
        return;
    }
    // Where in the picture the area starts, which is never before its
    // first cell: the padding is at least the spread.
    let within = |area: i32, at: i32, inset: i32| {
        usize::try_from(i64::from(area) - i64::from(at) + i64::from(inset)).ok()
    };
    let (Some(x), Some(y)) = (
        within(area.left(), at.left(), dx),
        within(area.top(), at.top(), dy),
    ) else {
        return;
    };
    if layout.scale == 1 {
        copy(surface, picture.cells, layout, (x, y), area);
    } else {
        stretch(surface, picture.cells, layout, (x, y), area);
    }
}

/// Write to `out` the cells of a picture from column and row `from` on, clear
/// past any edge of it.
fn cells_of(cells: &[Cell], layout: Layout, from: (i32, i32), out: &mut [Cell]) {
    out.fill([0; 4]);
    let row = usize::try_from(from.1)
        .ok()
        .and_then(|y| cells.chunks_exact(layout.w as usize).nth(y));
    let Some(row) = row else { return };
    // Columns before the first are skipped in what is written, and columns
    // past it in what is read.
    let skip = usize::try_from(-i64::from(from.0)).unwrap_or(0);
    let start = usize::try_from(from.0).unwrap_or(0);
    let (Some(out), Some(row)) = (out.get_mut(skip..), row.get(start..)) else {
        return;
    };
    for (to, from) in out.iter_mut().zip(row) {
        *to = *from;
    }
}

/// What a picture is drawn from.
#[derive(Clone, Copy)]
struct Draw<'a> {
    node: &'a Node,
    light: Light,
    res: Resources<'a>,
    antialias: bool,
}

/// Draw a widget's light into `work`, blur it, and leave the picture in
/// `cells`: all of it, or only what the widget changing within `part` can
/// have changed, which must then hold the rest already.
fn develop(
    work: &mut [Work],
    cells: &mut [Cell],
    layout: Layout,
    draw: Draw<'_>,
    part: Option<Span>,
) {
    let Draw { node, light, .. } = draw;
    let w = layout.w as usize;
    let all = [0, layout.w.saturating_sub(1), 0, layout.h.saturating_sub(1)];
    // A cell is lit by those within the blur's reach of it, so what changed
    // changes that much further out, and is worked out from as much further
    // again. The blur runs its reach past what it is given, over cells that
    // have to be dark.
    let around = |times: u32| {
        layout
            .around(part.unwrap_or(all), times * layout.reach)
            .map(|v| v as usize)
    };
    let (changed, drawn, dark) = (around(1), around(2), around(3));
    mask::rows(work, w, dark).for_each(|row| row.fill([0; 4]));
    mask::rows(cells, w, changed).for_each(|row| row.fill([0; 4]));
    let mut mask = Mask::new(work, layout);
    let (x, y) = layout.inset(node.rect.size);
    let at = Rect::new(x, y, node.rect.size.w, node.rect.size.h);
    // Whole cells, so none is lit by only some of its pixels.
    let scale = layout.scale as usize;
    let pixels = |from: usize, to: usize| ((from * scale) as i32, ((to + 1 - from) * scale) as u32);
    let ((left, width), (top, height)) = (pixels(drawn[0], drawn[1]), pixels(drawn[2], drawn[3]));
    let clip = Rect::new(left, top, width, height);
    let Color { r, g, b, a } = light.color;
    let haze = light.effect == Effect::Haze;
    let core = u32::from(light.core);
    // At full strength, so a faint haze is blurred as finely as a strong
    // one; the strength goes on afterwards.
    let mut ink = super::shadow::tint(&mut mask, Color::rgb(r, g, b), haze).recast(light.recast);
    super::lean::draw(
        &mut ink,
        &node.kind,
        node.lean,
        at,
        clip,
        draw.res,
        draw.antialias,
    );
    let Some(lit) = mask.finish() else { return };
    let lit = mask::blur(work, layout, lit);
    let (x0, x1) = (lit[0].max(changed[0]), lit[1].min(changed[1]));
    let (y0, y1) = (lit[2].max(changed[2]), lit[3].min(changed[3]));
    if x0 > x1 || y0 > y1 {
        return;
    }
    let rows = work.chunks_exact(w).zip(cells.chunks_exact_mut(w));
    for (from, to) in rows.skip(y0).take(y1 + 1 - y0) {
        let (Some(from), Some(to)) = (from.get(x0..=x1), to.get_mut(x0..=x1)) else {
            continue;
        };
        for (cell, out) in from.iter().zip(to) {
            // Lifted as three layers of it would be, one over another: a
            // thin stroke keeps a haze worth having, a solid is all but
            // full at its edge, and neither gains a corner the eye could
            // find.
            let light = u32::from(cell[3]).min(FULL);
            let lift = 3 * FULL - 3 * light + ((light * light) >> 14);
            // With no core there is nothing to gather, and the lift is all
            // a cell costs: this runs for every cell a moving readout blurs.
            if core == 0 {
                *out = cell.map(|v| {
                    ((((u32::from(v) * lift) >> 14) * u32::from(a) + FULL / 2) >> 14) as u8
                });
                continue;
            }
            // Gathered in: the faint outer part is held down to what the
            // core leaves of it, and the part against the shape is kept,
            // which is a bright edge with a long dim tail.
            let near = ((light * lift) >> 14).min(FULL);
            let kept = ((255 - core) * FULL + core * ((near * near) >> 14)) / 255;
            *out = cell.map(|v| {
                let lifted = (((u32::from(v) * lift) >> 14) * kept) >> 14;
                ((lifted * u32::from(a) + FULL / 2) >> 14) as u8
            });
        }
    }
}

/// One column of the picture, taken between the two rows a row of pixels
/// lies between: `fy` out of 256 of the way from row `cy` to the next.
/// Past any edge of the picture is dark.
fn column(cells: &[Cell], layout: Layout, cx: usize, cy: usize, fy: u32) -> [u32; 4] {
    let (w, h) = (layout.w as usize, layout.h as usize);
    // Both are counted from one cell before the picture's first.
    let cell = |cy: usize| -> Cell {
        if cx == 0 || cy == 0 || cx > w || cy > h {
            return [0; 4];
        }
        let found = cells.get((cy - 1) * w + cx - 1);
        found.copied().unwrap_or([0; 4])
    };
    let (above, below) = (cell(cy), cell(cy + 1));
    core::array::from_fn(|i| u32::from(above[i]) * (256 - fy) + u32::from(below[i]) * fy)
}

/// What a channel in sixteen bits is multiplied by to divide it by each
/// alpha out of 255, with sixteen fractional bits. A division for every
/// pixel of every haze is most of what a haze would cost.
const PER: [u32; 256] = {
    let mut per = [0; 256];
    let mut alpha = 1;
    while alpha < 256 {
        per[alpha] = (255 << 8) / alpha as u32;
        alpha += 1;
    }
    per
};

/// The colour a surface is given for `v`, sixteen bits a channel and
/// multiplied by its alpha, at `alpha` out of 255.
///
/// Multiplied is what may be blurred and stretched, and divided back out is
/// what a surface blends. Divided by the alpha as it is given, so that
/// blending puts back what was multiplied in.
fn straight(v: [u32; 4], alpha: u32) -> Color {
    let per = PER[alpha.min(255) as usize];
    let whole = |c: u32| ((c.min(0xff00) * per + (1 << 15)) >> 16).min(255) as u8;
    Color::rgba(whole(v[0]), whole(v[1]), whole(v[2]), alpha as u8)
}

/// Blend `run` at (`x`, `y`) unless there is nothing in it.
fn lay<S: Surface + ?Sized>(surface: &mut S, x: i32, y: i32, run: &[Color]) {
    if run.iter().any(|c| c.a != 0) {
        surface.blend_span(x, y, run);
    }
}

/// Blend over `area` a picture with a cell to the pixel, starting from
/// the cell at `from`.
fn copy<S: Surface + ?Sized>(
    surface: &mut S,
    cells: &[Cell],
    layout: Layout,
    from: (usize, usize),
    area: Rect,
) {
    let mut run = [Color::TRANSPARENT; RUN_LEN];
    let rows = cells.chunks_exact(layout.w as usize).skip(from.1);
    for (y, row) in (area.top()..area.bottom()).zip(rows) {
        let Some(row) = row.get(from.0..) else {
            return;
        };
        let row = &row[..row.len().min(area.size.w as usize)];
        // Most rows of a sparse picture are dark at both ends, and many
        // throughout.
        let Some(first) = row.iter().position(|c| c[3] != 0) else {
            continue;
        };
        let last = row.iter().rposition(|c| c[3] != 0).unwrap_or(first);
        let mut x = area.left() + first as i32;
        for chunk in row[first..=last].chunks(RUN_LEN) {
            for (slot, cell) in run.iter_mut().zip(chunk) {
                *slot = straight(cell.map(|c| u32::from(c) << 8), u32::from(cell[3]));
            }
            lay(surface, x, y, &run[..chunk.len()]);
            x += chunk.len() as i32;
        }
    }
}

/// Blend over `area` a picture smaller than what it is of, starting from
/// the pixel of it at `from`, each pixel taken from between the four cells
/// round it.
fn stretch<S: Surface + ?Sized>(
    surface: &mut S,
    cells: &[Cell],
    layout: Layout,
    from: (usize, usize),
    area: Rect,
) {
    let scale = layout.scale as usize;
    // Measured between cell centres, in half pixels, so a pixel's place in
    // the picture is a whole number: `period` of them from one cell to the
    // next. Counted from the centre of a cell before the first, so it is
    // never negative.
    let period = 2 * scale;
    let place = |pixel: usize| 2 * pixel + 1 + scale;
    // How far between two cells, out of 256, by a multiplication: this is
    // asked for every pixel.
    let unit = (256 << 16) / period as u32;
    let part = |within: usize| (within as u32 * unit + (1 << 15)) >> 16;
    let mut run = [Color::TRANSPARENT; RUN_LEN];
    for (row, y) in (area.top()..area.bottom()).enumerate() {
        let down = place(from.1 + row);
        let (cy, fy) = (down / period, part(down % period));
        let across = place(from.0);
        let (mut cx, mut within) = (across / period, across % period);
        let mut near = column(cells, layout, cx, cy, fy);
        let mut far = column(cells, layout, cx + 1, cy, fy);
        let mut x = area.left();
        while x < area.right() {
            let count = ((area.right() - x) as usize).min(RUN_LEN);
            for slot in &mut run[..count] {
                if within >= period {
                    (cx, within) = (cx + 1, within - period);
                    near = far;
                    far = column(cells, layout, cx + 1, cy, fy);
                }
                let fx = part(within);
                within += 2;
                if near[3] == 0 && far[3] == 0 {
                    *slot = Color::TRANSPARENT;
                    continue;
                }
                let v: [u32; 4] =
                    core::array::from_fn(|i| (near[i] * (256 - fx) + far[i] * fx) >> 8);
                *slot = straight(v, (v[3] + 128) >> 8);
            }
            lay(surface, x, y, &run[..count]);
            x += count as i32;
        }
    }
}

#[cfg(test)]
mod tests;
