// SPDX-License-Identifier: MIT OR Apache-2.0
#![deny(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

//! Cutting a bitmap atlas out of a TrueType face, for whoever needs one: the
//! `fontconv` command and the scene editor both call [`convert`].
//!
//! Each pixel keeps four bits of how much of it the outline covers, so an
//! edge can be blended. The cell is sized from the glyphs actually requested
//! rather than from the font's declared ascent and descent, which reserve
//! space the glyphs do not use.

pub mod pack;

use ab_glyph::{Font, FontRef, ScaleFont};

/// How an atlas is cut from a face.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// Pixel size the glyphs are rasterised at.
    pub size: f32,
    /// How wide the glyphs are drawn for their height, 1.0 being the
    /// typeface's own proportions.
    pub width: f32,
    /// How many pixels every stroke is thickened by.
    pub bold: u8,
    /// The first codepoint of the range.
    pub first: u32,
    /// The last codepoint of the range, inclusive.
    pub last: u32,
    /// Coverage at and above which a pixel is ink where text is not blended.
    pub threshold: f32,
    /// How much of each pixel's coverage is kept; ignored when proportional.
    pub depth: pack::Depth,
    /// Whether each glyph carries the advance the font gives it.
    pub proportional: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            size: 16.0,
            width: 1.0,
            bold: 0,
            first: 32,
            last: 126,
            threshold: 0.5,
            depth: pack::Depth::Smooth,
            proportional: false,
        }
    }
}

/// Why a face could not be cut into an atlas.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConvertError {
    /// The bytes are not a font the rasteriser can read.
    NotAFont,
    /// The range holds no characters.
    EmptyRange,
    /// No glyph in the range has an outline.
    NoOutlines,
    /// The glyphs could not be packed.
    Pack(pack::WriteError),
}

impl core::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotAFont => f.write_str("not a font this build can read"),
            Self::EmptyRange => f.write_str("the requested range contains no characters"),
            Self::NoOutlines => f.write_str("no glyph in the range has an outline"),
            Self::Pack(e) => write!(f, "cannot pack the atlas: {e:?}"),
        }
    }
}

/// An atlas and what was measured while cutting it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Atlas {
    /// The file, as `copilot::font::Font::parse` reads it.
    pub bytes: Vec<u8>,
    /// How many glyphs it holds.
    pub glyphs: usize,
    /// The cell's width and height in pixels.
    pub cell: (u8, u8),
    /// Pixels the pen moves for a glyph with no advance of its own.
    pub advance: u8,
    /// Pixels from one line of text to the next.
    pub line_height: u8,
    /// How many glyphs were larger than the largest cell and lost ink.
    pub clipped: usize,
}

/// Thicken every stroke in `cell` by `by` pixels, rightwards and downwards:
/// each pixel takes the most ink of those up to `by` to its left, then of
/// those up to `by` above it.
fn thicken(cell: &mut [u8], cell_w: usize, by: usize) {
    if by == 0 || cell_w == 0 {
        return;
    }
    let rows = cell.len() / cell_w;
    for y in 0..rows {
        for x in (0..cell_w).rev() {
            let from = x.saturating_sub(by);
            let most = (from..=x).map(|k| cell[y * cell_w + k]).max().unwrap_or(0);
            cell[y * cell_w + x] = most;
        }
    }
    for y in (0..rows).rev() {
        for x in 0..cell_w {
            let from = y.saturating_sub(by);
            let most = (from..=y).map(|k| cell[k * cell_w + x]).max().unwrap_or(0);
            cell[y * cell_w + x] = most;
        }
    }
}

/// A pixel's coverage as one of the sixteen levels an atlas stores.
///
/// Rounded to the nearest, then held to the side of [`pack::INK`] that
/// `threshold` puts it on, so the pixels that are ink without blending are
/// the same ones whichever depth is written.
fn level(coverage: f32, threshold: f32) -> u8 {
    let nearest = (coverage.clamp(0.0, 1.0) * f32::from(pack::FULL) + 0.5) as u8;
    if coverage >= threshold {
        nearest.max(pack::INK)
    } else {
        nearest.min(pack::INK - 1)
    }
}

/// The whole pixels the pen moves for a glyph the font advances `px` for.
///
/// Never none, so a run of a glyph the font gives no width cannot pile up on
/// one spot.
fn glyph_advance(px: f32) -> u8 {
    // Clamped as an integer: a float clamp would pass a NaN through.
    (px.round() as i32).clamp(1, 255) as u8
}

/// Cut the glyphs `args` asks for out of the TrueType or OpenType file `ttf`.
///
/// A glyph too large for the format's cell is cropped and counted in
/// [`Atlas::clipped`], which is for the caller to report or refuse.
pub fn convert(ttf: &[u8], args: &Settings) -> Result<Atlas, ConvertError> {
    let font = FontRef::try_from_slice(ttf).map_err(|_| ConvertError::NotAFont)?;
    // Narrowed or widened in the outline, before any pixel is decided, so a
    // condensed face is as sharp as the one it was made from.
    let scaled = font.as_scaled(ab_glyph::PxScale {
        x: args.size * args.width,
        y: args.size,
    });

    let chars: Vec<char> = (args.first..=args.last)
        .filter_map(char::from_u32)
        .collect();
    if chars.is_empty() {
        return Err(ConvertError::EmptyRange);
    }

    // First pass: measure. The cell has to hold every glyph in the range, and
    // that is not knowable until all of them have been outlined.
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    let mut any = false;
    for ch in &chars {
        let g = scaled.scaled_glyph(*ch);
        if let Some(outline) = font.outline_glyph(g) {
            let b = outline.px_bounds();
            min_x = min_x.min(b.min.x.floor() as i32);
            min_y = min_y.min(b.min.y.floor() as i32);
            max_x = max_x.max(b.max.x.ceil() as i32);
            max_y = max_y.max(b.max.y.ceil() as i32);
            any = true;
        }
    }
    if !any {
        return Err(ConvertError::NoOutlines);
    }
    // A thickened stroke grows right and down, so the cell does too.
    max_x += i32::from(args.bold);
    max_y += i32::from(args.bold);
    let widest = if args.proportional {
        // The pen has to be in the cell for its place there to be recorded,
        // which it is not when every glyph starts to the right of it.
        min_x = min_x.min(0);
        pack::MAX_PROPORTIONAL_W
    } else {
        pack::MAX_CELL_W
    };

    let cell_w = (max_x - min_x).clamp(1, i32::from(widest)) as u8;
    let cell_h = (max_y - min_y).clamp(1, i32::from(pack::MAX_CELL_H)) as u8;

    // Second pass: rasterise into the cell that was just measured.
    let mut glyphs: Vec<Vec<u8>> = Vec::with_capacity(chars.len());
    let mut clipped = 0usize;
    for ch in &chars {
        let mut cell = vec![0u8; cell_w as usize * cell_h as usize];
        let g = scaled.scaled_glyph(*ch);
        if let Some(outline) = font.outline_glyph(g) {
            let b = outline.px_bounds();
            let ox = b.min.x.floor() as i32 - min_x;
            let oy = b.min.y.floor() as i32 - min_y;
            let mut lost = false;
            outline.draw(|gx, gy, coverage| {
                let x = ox + gx as i32;
                let y = oy + gy as i32;
                if x < 0 || y < 0 || x >= cell_w as i32 || y >= cell_h as i32 {
                    // A glyph that will not fit is reported rather than
                    // silently cropped: a clipped descender is the kind of
                    // thing nobody notices until it ships.
                    if coverage >= args.threshold {
                        lost = true;
                    }
                    return;
                }
                if let Some(slot) = cell.get_mut(y as usize * cell_w as usize + x as usize) {
                    *slot = level(coverage, args.threshold);
                }
            });
            if lost {
                clipped += 1;
            }
        }
        thicken(&mut cell, cell_w as usize, args.bold as usize);
        glyphs.push(cell);
    }

    // The advance a monospace face declares, falling back to the cell width
    // plus a pixel of tracking when the font does not say.
    let advance = {
        let a = scaled.h_advance(font.glyph_id('0')).round() as i32 + i32::from(args.bold);
        if a > 0 { a } else { i32::from(cell_w) + 1 }
    }
    .clamp(1, 255) as u8;
    let line_height = (i32::from(cell_h) + 2).clamp(1, 255) as u8;

    let bytes = if args.proportional {
        let advances: Vec<u8> = chars
            .iter()
            .map(|ch| glyph_advance(scaled.h_advance(font.glyph_id(*ch)) + f32::from(args.bold)))
            .collect();
        let spacing = pack::Spacing {
            origin: (-min_x).clamp(0, i32::from(cell_w)) as u8,
            advances: &advances,
        };
        pack::write_proportional(
            cell_w,
            cell_h,
            advance,
            line_height,
            args.first,
            &glyphs,
            spacing,
        )
    } else {
        pack::write_atlas(
            cell_w,
            cell_h,
            advance,
            line_height,
            args.first,
            &glyphs,
            args.depth,
        )
    }
    .map_err(ConvertError::Pack)?;
    Ok(Atlas {
        bytes,
        glyphs: glyphs.len(),
        cell: (cell_w, cell_h),
        advance,
        line_height,
        clipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thickened_stroke_grows_right_and_down_and_nowhere_else() {
        let mut cell = vec![0u8; 25];
        cell[6] = 9;
        thicken(&mut cell, 5, 2);
        let inked: Vec<usize> = (0..25).filter(|i| cell[*i] == 9).collect();
        assert_eq!(inked, [6, 7, 8, 11, 12, 13, 16, 17, 18]);
        let mut same = vec![0u8, 3, 0, 0];
        thicken(&mut same, 2, 0);
        assert_eq!(same, [0, 3, 0, 0]);
    }

    #[test]
    fn a_level_never_crosses_the_threshold_it_was_measured_against() {
        // 0.49 rounds to 7 and 0.5 to 8 on their own; a threshold elsewhere
        // has to pull the level to its own side of ink.
        assert_eq!(level(0.0, 0.5), 0);
        assert_eq!(level(1.0, 0.5), pack::FULL);
        assert_eq!(level(0.49, 0.5), pack::INK - 1);
        assert_eq!(level(0.5, 0.5), pack::INK);
        assert_eq!(level(0.3, 0.25), pack::INK);
        assert_eq!(level(0.7, 0.75), pack::INK - 1);
        assert_eq!(level(f32::NAN, 0.5), 0);
    }

    #[test]
    fn an_advance_is_a_whole_pixel_and_never_none() {
        assert_eq!(glyph_advance(7.4), 7);
        assert_eq!(glyph_advance(7.5), 8);
        assert_eq!(glyph_advance(0.0), 1);
        assert_eq!(glyph_advance(-3.0), 1);
        assert_eq!(glyph_advance(900.0), 255);
        assert_eq!(glyph_advance(f32::NAN), 1);
    }
}
