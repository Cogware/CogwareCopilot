// SPDX-License-Identifier: GPL-3.0-only
//! A bargraph made of discrete cells, the way a vacuum-fluorescent panel
//! shows a reading.
//!
//! Distinct from [`super::draw`]'s smooth bar, and not a refinement of it. A
//! solid bar says "about this much"; a row of cells says "this many", and a
//! driver counts them without looking away from the road. It is also what the
//! instrument being replicated actually has.

use crate::widget::bank::{self, Bank, Columns, Edges};
use crate::widget::{Accent, Lights, MAX_SEGMENTS, TrackShape, Zone};
use crate::{Color, Rect, Surface};

use super::draw::clamp01;

mod edged;

/// Draw a segmented bar gauge, clipped to the damage region and the widget
/// box.
///
/// Cells are coloured by their position on the scale, and the number of lit
/// cells is the fractional reading rounded up.
#[allow(clippy::too_many_arguments)] // Every one is a distinct gauge property.
pub fn seg_bar<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    value: f32,
    height: f32,
    segments: u32,
    gap: u32,
    fill: Color,
    fill_to: Color,
    track: Color,
    track_shape: TrackShape,
    zones: &[Zone],
    cursor: Option<Color>,
    cursor_size: u32,
    lights: Lights,
    vertical: bool,
    profile: &[f32],
    divisions: u32,
    div_gap: u32,
    antialias: bool,
) {
    seg_bar_accented(
        surface,
        at,
        clip,
        value,
        height,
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
        divisions,
        div_gap,
        None,
        antialias,
    );
}

/// [`seg_bar`] with every Nth cell picked out in a colour of its own.
#[allow(clippy::too_many_arguments)] // Every one is a distinct gauge property.
pub fn seg_bar_accented<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    value: f32,
    height: f32,
    segments: u32,
    gap: u32,
    fill: Color,
    fill_to: Color,
    track: Color,
    track_shape: TrackShape,
    zones: &[Zone],
    cursor: Option<Color>,
    cursor_size: u32,
    lights: Lights,
    vertical: bool,
    profile: &[f32],
    divisions: u32,
    div_gap: u32,
    accent: Option<Accent>,
    antialias: bool,
) {
    seg_bar_edged(
        surface,
        at,
        clip,
        value,
        height,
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
        divisions,
        div_gap,
        accent,
        &Edges::default(),
        antialias,
    );
}

/// [`seg_bar_accented`] with the bank's long sides cut to `edges`.
#[allow(clippy::too_many_arguments)] // Every one is a distinct gauge property.
pub fn seg_bar_edged<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    value: f32,
    height: f32,
    segments: u32,
    gap: u32,
    fill: Color,
    fill_to: Color,
    track: Color,
    track_shape: TrackShape,
    zones: &[Zone],
    cursor: Option<Color>,
    cursor_size: u32,
    lights: Lights,
    vertical: bool,
    profile: &[f32],
    divisions: u32,
    div_gap: u32,
    accent: Option<Accent>,
    edges: &Edges,
    antialias: bool,
) {
    seg_bar_columns(
        surface,
        at,
        clip,
        value,
        height,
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
        divisions,
        div_gap,
        accent,
        edges,
        &Columns::default(),
        antialias,
    );
}

/// [`seg_bar_edged`] with each cell's dashes and the least it stands taken
/// from `columns`.
#[allow(clippy::too_many_arguments)] // Every one is a distinct gauge property.
pub fn seg_bar_columns<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    value: f32,
    height: f32,
    segments: u32,
    gap: u32,
    fill: Color,
    fill_to: Color,
    track: Color,
    track_shape: TrackShape,
    zones: &[Zone],
    cursor: Option<Color>,
    cursor_size: u32,
    lights: Lights,
    vertical: bool,
    profile: &[f32],
    divisions: u32,
    div_gap: u32,
    accent: Option<Accent>,
    edges: &Edges,
    columns: &Columns,
    antialias: bool,
) {
    let Some(clip) = at.intersection(clip) else {
        return;
    };
    if clip.is_empty() {
        return;
    }
    let Some(bank) = Bank::new(at, segments, gap, divisions, div_gap, vertical)
        .and_then(|bank| bank.grouped(columns.group, columns.group_gap))
    else {
        return;
    };
    let n = bank.cells;
    let across = bank.across;
    let divided = bank.divided || columns.patterned();
    // Cells that touch are not antialiased. Two blended edges meeting in one
    // pixel leave it a fifth short of solid, and a faint seam between every
    // pair of cells is worse than the pixel of unevenness it would replace.
    let antialias = antialias && bank.gap > 0.0 && (!divided || bank.dash_gap > 0.0);

    // Both clamped: a gauge fed nonsense should read empty, not draw
    // somewhere off the box.
    let v = clamp01(value);
    let tall = clamp01(height);
    // Shared with the dial and with the damage check, so a bank cannot light
    // one number of cells while something else decides whether that counts as
    // a change.
    let lit = crate::widget::lit_segments(v, segments) as i32;

    // How many cells the mark covers, counting back from the reading. Zero
    // and one both mean the single cell it stands on.
    let marked = cursor_size.clamp(1, MAX_SEGMENTS) as i32;

    let edged = !edges.is_empty();

    for i in 0..n {
        // Where this cell starts and ends along the axis, from the origin end.
        let (c0, c1) = bank.cell(i);
        // A repaint of a few cells is the ordinary case, and a cell wholly
        // outside it has nothing to draw: skipped here rather than left for
        // every one of its dashes to find out separately.
        if bank
            .pixels(i, i + 1, 0.0, across)
            .intersection(clip)
            .is_none()
        {
            continue;
        }
        // What the reading does to this cell. A bargraph fills up to it; a
        // bank showing a second reading across the whole block lights every
        // cell and lets the reading only say which one is marked.
        let is_lit = bank::lights(lights, i, lit);
        // The band colour comes from where the cell sits on the scale, not
        // from the reading, so the thresholds stay put as the gauge fills.
        let at_frac = (i + 1) as f32 / n as f32;
        // Whether this is one of the cells the reading is standing on, which
        // is the line that moves across the bank.
        let is_mark = cursor.is_some() && is_lit && lit > 0 && i > lit - 1 - marked && i < lit;
        let marked_cell = accent.is_some_and(|a| a.marks(i as u32));
        let colour = if marked_cell && !is_mark {
            // A graduation is a place on the scale rather than something the
            // reading means, so it shows through a band; only the marker,
            // which is the reading itself, is drawn over it.
            Accent::paint(accent, i as u32, true, fill)
        } else if let Some(z) = Zone::pick(zones, at_frac) {
            // A band wins over the ramp, and over the marker's own colour: a
            // redline either could cover would be a redline that disappears
            // at exactly the revs it is there for. The band says what the
            // marker looks like inside it instead, so both survive.
            if is_mark { z.mark() } else { z.color }
        } else if let Some(c) = cursor
            && is_mark
        {
            c
        } else if fill == fill_to {
            fill
        } else {
            // Across the whole bank, not across the lit part of it, so a cell
            // keeps its colour as the reading passes it. A ramp measured
            // against the reading would repaint every lit cell on every
            // change, which is both wrong to look at and the most expensive
            // thing this widget could do.
            super::gradient::mix(fill, fill_to, i, n - 1)
        };

        // The two axes meet here: `profile` is the envelope printed on the
        // lens, and `height` is how far up it the reading stands. On the
        // instrument this replicates the columns light with the revs and
        // their height is boost, so the top row is full boost.
        let unlit = Zone::unlit(zones, at_frac, track);
        let unlit = Accent::paint(accent, i as u32, false, unlit);
        let cuts = columns.cuts(i);
        if edged {
            // The same two extents, as fractions of the way between the
            // edges rather than as reaches across the box.
            let envelope = bank::shaped(profile, i);
            let (near, far) = bank.sides(edges, (c0 + c1) / 2.0);
            let tall = columns.stand((far - near) * envelope, tall);
            let lit_to = if is_lit { envelope * tall } else { 0.0 };
            let drawn_to = match track_shape {
                TrackShape::Lit => envelope * tall,
                TrackShape::Envelope => envelope,
                TrackShape::Box => 1.0,
            };
            edged::cell(
                surface, clip, &bank, edges, cuts, i, lit_to, drawn_to, colour, unlit, antialias,
            );
            continue;
        }
        let envelope = bank.envelope(profile, i);
        let tall = columns.stand(envelope, tall);
        let lit_to = if is_lit { envelope * tall } else { 0.0 };
        // How much of the cell is drawn at all, lit or not. The part above
        // `lit_to` is the cell's unlit remainder, and drawing it is what makes
        // a column that is only part full read as a full column part lit
        // rather than as a shorter column.
        let drawn_to = match track_shape {
            TrackShape::Lit => envelope * tall,
            TrackShape::Envelope => envelope,
            TrackShape::Box => across,
        };

        // Both edges land on a dash boundary when the cell is cut into dashes.
        // A dash is lit or it is not: half of one is a segment nothing on the
        // instrument can show, and a row of them reads as a mask laid over a
        // smooth bar rather than as a bank of segments lighting up.
        let lit_to = bank.snapped(cuts, lit_to);
        let drawn_to = bank.snapped(cuts, drawn_to);

        // The lit part and the unlit remainder above it. They do not overlap,
        // so an antialiased edge between them is blended once, not twice.
        let cell = (c0, c1);
        paint(
            surface, clip, &bank, cuts, cell, 0.0, lit_to, colour, antialias,
        );
        paint(
            surface, clip, &bank, cuts, cell, lit_to, drawn_to, unlit, antialias,
        );
    }
}

/// Paint the cell `c0..c1` between `lo` and `hi` across the box, in the
/// dashes `cuts` or the bank's grid gives it.
#[allow(clippy::too_many_arguments)] // The cell's geometry, and it has a lot.
fn paint<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    bank: &Bank,
    cuts: &[f32],
    (c0, c1): (f32, f32),
    lo: f32,
    hi: f32,
    colour: Color,
    antialias: bool,
) {
    if hi <= lo || colour.is_transparent() {
        return;
    }
    let (vertical, left, bottom) = (bank.vertical, bank.left, bank.bottom);
    // Cells stack from the bottom for a vertical gauge and run from the left
    // for a horizontal one; a profile is cut from the bottom, the edge a
    // bargraph is read from and a printed envelope drawn against.
    let (x0, y0, x1, y1) = if vertical {
        (left + lo, bottom - c1, left + hi, bottom - c0)
    } else {
        (left + c0, bottom - hi, left + c1, bottom - lo)
    };

    let dashes = bank.dashes_of(cuts);
    if dashes == 0 {
        super::aa::frac_rect(surface, clip, x0, y0, x1, y1, colour, antialias);
        return;
    }
    for j in 0..dashes {
        let (b0, b1) = bank.dash_at(cuts, j);
        // The band's extent across, cut down to what this piece covers. A
        // band wholly outside it comes back inside out and is skipped.
        let (bx0, by0, bx1, by1) = if vertical {
            ((left + b0).max(x0), y0, (left + b1).min(x1), y1)
        } else {
            (x0, (bottom - b1).max(y0), x1, (bottom - b0).min(y1))
        };
        if bx1 <= bx0 || by1 <= by0 {
            continue;
        }
        super::aa::frac_rect(surface, clip, bx0, by0, bx1, by1, colour, antialias);
    }
}

#[cfg(test)]
mod accent_tests;
#[cfg(test)]
mod bounds_tests;
#[cfg(test)]
mod column_tests;
#[cfg(test)]
mod division_tests;
#[cfg(test)]
mod edge_tests;
#[cfg(test)]
mod marker_tests;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod segbar_tests;
#[cfg(test)]
mod track_tests;
