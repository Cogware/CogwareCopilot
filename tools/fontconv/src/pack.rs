// SPDX-License-Identifier: MIT OR Apache-2.0
//! Packing glyph coverage into the CPFN atlas format, at either depth and
//! with or without an advance for each glyph.
//!
//! The exact inverse of `copilot::font::Font::parse`. The two are in
//! different crates because one runs on a developer's machine and the other
//! on a microcontroller; the round-trip test is what keeps them honest about
//! being the same format.

/// Widest cell the format can describe, in pixels.
pub const MAX_CELL_W: u8 = 32;

/// Widest cell of a proportional atlas, which has to hold the widest glyph
/// of the face and not a typical one.
pub const MAX_PROPORTIONAL_W: u8 = 64;

/// Tallest cell the format can describe, in pixels.
pub const MAX_CELL_H: u8 = 64;

/// Bytes before the first glyph: magic, version, cell, advance, line height,
/// first character and glyph count.
const HEADER_LEN: usize = 18;

/// The most a pixel can be covered, and so the largest value in a glyph.
pub const FULL: u8 = 15;

/// The least coverage that reads as ink where an edge cannot be blended.
pub const INK: u8 = 8;

/// How much of each pixel's coverage an atlas keeps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Depth {
    /// One bit a pixel, ink or not: format version 1.
    Mono,
    /// Four bits a pixel, so an edge can be blended: format version 2.
    Smooth,
}

impl Depth {
    /// The format version that stores this depth.
    fn version(self) -> u16 {
        match self {
            Depth::Mono => 1,
            Depth::Smooth => 2,
        }
    }

    /// Pixels packed into each byte of a row.
    fn per_byte(self) -> usize {
        match self {
            Depth::Mono => 8,
            Depth::Smooth => 2,
        }
    }
}

/// Why an atlas could not be built.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WriteError {
    /// cell_w or cell_h was outside the format's limits.
    BadCell,
    /// No glyphs were supplied.
    Empty,
    /// A glyph bitmap was not cell_w * cell_h entries.
    BadGlyph {
        /// Index of the offending glyph.
        index: usize,
    },
    /// There was not one advance for each glyph, or the pen was put outside
    /// the cell.
    BadSpacing,
}

/// What a proportional atlas says beyond its glyphs.
#[derive(Clone, Copy, Debug)]
pub struct Spacing<'a> {
    /// Pixels from the left edge of a cell to where the pen sits in it.
    pub origin: u8,
    /// Pixels the pen moves after each glyph, in glyph order.
    pub advances: &'a [u8],
}

/// Pack glyph coverage bitmaps into a CPFN atlas.
///
/// `glyphs` holds one entry per character starting at `first_char`, each of
/// which is `cell_w * cell_h` coverages from 0 to [`FULL`] in row-major order.
pub fn write_atlas(
    cell_w: u8,
    cell_h: u8,
    advance: u8,
    line_height: u8,
    first_char: u32,
    glyphs: &[Vec<u8>],
    depth: Depth,
) -> Result<Vec<u8>, WriteError> {
    let metrics = [cell_w, cell_h, advance, line_height];
    let mut out = header(depth.version(), MAX_CELL_W, metrics, first_char, glyphs)?;
    rows(&mut out, cell_w, glyphs, depth);
    Ok(out)
}

/// Pack glyph coverage bitmaps into a proportional CPFN atlas: format version
/// 3, which is [`Depth::Smooth`] with `spacing` ahead of the glyphs.
///
/// `advance` is what a character outside the atlas advances by.
pub fn write_proportional(
    cell_w: u8,
    cell_h: u8,
    advance: u8,
    line_height: u8,
    first_char: u32,
    glyphs: &[Vec<u8>],
    spacing: Spacing<'_>,
) -> Result<Vec<u8>, WriteError> {
    let metrics = [cell_w, cell_h, advance, line_height];
    let mut out = header(3, MAX_PROPORTIONAL_W, metrics, first_char, glyphs)?;
    if spacing.advances.len() != glyphs.len() || spacing.origin > cell_w {
        return Err(WriteError::BadSpacing);
    }
    out.push(spacing.origin);
    out.extend_from_slice(spacing.advances);
    rows(&mut out, cell_w, glyphs, Depth::Smooth);
    Ok(out)
}

/// The eighteen bytes every version starts with, once the cell and the
/// glyphs have been checked against each other.
fn header(
    version: u16,
    widest: u8,
    metrics: [u8; 4],
    first_char: u32,
    glyphs: &[Vec<u8>],
) -> Result<Vec<u8>, WriteError> {
    let [cell_w, cell_h, ..] = metrics;
    if !(1..=widest).contains(&cell_w) || !(1..=MAX_CELL_H).contains(&cell_h) {
        return Err(WriteError::BadCell);
    }
    if glyphs.is_empty() {
        return Err(WriteError::Empty);
    }
    let cell_len = usize::from(cell_w) * usize::from(cell_h);
    if let Some(index) = glyphs.iter().position(|g| g.len() != cell_len) {
        return Err(WriteError::BadGlyph { index });
    }

    let count = glyphs.len() as u32;
    let mut out = Vec::with_capacity(HEADER_LEN + glyphs.len() * (cell_len / 2 + 2));
    out.extend_from_slice(b"CPFN");
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&metrics);
    out.extend_from_slice(&first_char.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    Ok(out)
}

/// Append every glyph's rows to `out`, packed at `depth`.
fn rows(out: &mut Vec<u8>, cell_w: u8, glyphs: &[Vec<u8>], depth: Depth) {
    for glyph in glyphs {
        for row in glyph.chunks_exact(usize::from(cell_w)) {
            // Leftmost pixel in the high bits. A cell wider than a byte holds
            // spans several a row, and the unused bits of the last one must
            // stay clear or the parser reads them as ink.
            for pixels in row.chunks(depth.per_byte()) {
                let byte = pixels.iter().enumerate().fold(0u8, |acc, (i, &level)| {
                    acc | match depth {
                        Depth::Mono => u8::from(level >= INK) << (7 - i),
                        Depth::Smooth => level.min(FULL) << (4 - 4 * i),
                    }
                });
                out.push(byte);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A checkerboard, which is asymmetric in both axes -- a solid or striped
    /// pattern would pass even with the bit order or the stride wrong.
    fn checker(w: usize, h: usize) -> Vec<u8> {
        (0..w * h)
            .map(|i| {
                if (i % w + i / w).is_multiple_of(2) {
                    FULL
                } else {
                    0
                }
            })
            .collect()
    }

    /// Every level in turn, so a nibble landing in the wrong half of its
    /// byte or the wrong row shows up as the wrong value somewhere.
    fn ramp(w: usize, h: usize) -> Vec<u8> {
        (0..w * h).map(|i| (i * 7 % 16) as u8).collect()
    }

    #[test]
    fn the_header_says_what_was_asked_for() {
        let g = vec![checker(5, 7)];
        let out = write_atlas(5, 7, 6, 9, 32, &g, Depth::Mono).unwrap();
        assert_eq!(&out[..4], b"CPFN");
        assert_eq!(u16::from_le_bytes([out[4], out[5]]), 1);
        assert_eq!((out[6], out[7], out[8], out[9]), (5, 7, 6, 9));
        assert_eq!(u32::from_le_bytes([out[10], out[11], out[12], out[13]]), 32);
        assert_eq!(u32::from_le_bytes([out[14], out[15], out[16], out[17]]), 1);
    }

    #[test]
    fn the_length_matches_the_declared_geometry() {
        let g = vec![checker(9, 3); 4];
        let out = write_atlas(9, 3, 10, 5, 65, &g, Depth::Mono).unwrap();
        // 9 wide needs two bytes a row.
        assert_eq!(out.len(), 18 + 4 * 2 * 3);
    }

    #[test]
    fn bad_geometry_is_rejected() {
        let g = vec![checker(1, 1)];
        assert_eq!(
            write_atlas(0, 1, 1, 1, 0, &g, Depth::Mono),
            Err(WriteError::BadCell)
        );
        assert_eq!(
            write_atlas(33, 1, 1, 1, 0, &g, Depth::Mono),
            Err(WriteError::BadCell)
        );
        assert_eq!(
            write_atlas(1, 0, 1, 1, 0, &g, Depth::Mono),
            Err(WriteError::BadCell)
        );
        assert_eq!(
            write_atlas(1, 65, 1, 1, 0, &g, Depth::Mono),
            Err(WriteError::BadCell)
        );
    }

    #[test]
    fn an_empty_set_of_glyphs_is_rejected() {
        assert_eq!(
            write_atlas(5, 7, 6, 9, 32, &[], Depth::Smooth),
            Err(WriteError::Empty)
        );
    }

    #[test]
    fn a_wrongly_sized_glyph_names_its_index() {
        let g = vec![checker(5, 7), vec![0; 3], checker(5, 7)];
        assert_eq!(
            write_atlas(5, 7, 6, 9, 32, &g, Depth::Smooth),
            Err(WriteError::BadGlyph { index: 1 })
        );
    }

    #[test]
    fn what_is_written_is_what_copilot_reads_back() {
        // The property that actually matters: the writer here and the parser
        // in copilot are two implementations of one format, in two crates,
        // and nothing but this stops them drifting apart.
        let (w, h) = (5usize, 7usize);
        let glyphs: Vec<Vec<u8>> = (0..3).map(|_| checker(w, h)).collect();
        let bytes = write_atlas(w as u8, h as u8, 6, 9, 65, &glyphs, Depth::Mono).unwrap();

        let font = copilot::font::Font::parse(&bytes).expect("copilot must read it back");
        assert_eq!((font.cell_w, font.cell_h), (5, 7));
        assert_eq!(font.first_char, 65);
        assert_eq!(font.count, 3);
        for (n, ch) in ['A', 'B', 'C'].iter().enumerate() {
            for y in 0..h {
                for x in 0..w {
                    assert_eq!(
                        font.pixel(*ch, x as u32, y as u32),
                        glyphs[n][y * w + x] >= INK,
                        "glyph {n} pixel {x},{y}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_wide_cell_spans_multiple_bytes_per_row_correctly() {
        // The stride is ceil(w/8); getting it wrong shears every glyph wider
        // than a byte, which is invisible in a hex dump.
        let (w, h) = (17usize, 2usize);
        let mut g = vec![0; w * h];
        g[16] = FULL; // last pixel of row 0
        g[w] = FULL; // first pixel of row 1
        let bytes = write_atlas(w as u8, h as u8, 18, 4, 48, &[g], Depth::Mono).unwrap();
        let font = copilot::font::Font::parse(&bytes).unwrap();
        assert!(font.pixel('0', 16, 0));
        assert!(!font.pixel('0', 15, 0));
        assert!(font.pixel('0', 0, 1));
    }

    #[test]
    fn coverage_written_is_coverage_read_back() {
        // Odd widths on purpose: the last nibble of a row shares its byte
        // with padding, and the next row must start on a fresh one.
        for (w, h) in [(5usize, 7usize), (17, 3)] {
            let glyphs: Vec<Vec<u8>> = (0..3).map(|_| ramp(w, h)).collect();
            let bytes = write_atlas(w as u8, h as u8, 6, 9, 65, &glyphs, Depth::Smooth).unwrap();
            assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 2);
            assert_eq!(bytes.len(), 18 + 3 * w.div_ceil(2) * h);

            let font = copilot::font::Font::parse(&bytes).expect("copilot must read it back");
            assert!(font.has_coverage());
            for (n, ch) in ['A', 'B', 'C'].iter().enumerate() {
                for y in 0..h {
                    for x in 0..w {
                        let level = glyphs[n][y * w + x];
                        let got = font.coverage(*ch, x as u32, y as u32);
                        assert_eq!(got, level * 17, "glyph {n} pixel {x},{y}");
                        assert_eq!(font.pixel(*ch, x as u32, y as u32), level >= INK);
                    }
                }
            }
        }
    }

    #[test]
    fn both_depths_agree_on_what_is_ink() {
        let glyphs = vec![ramp(9, 4)];
        let mono = write_atlas(9, 4, 10, 6, 65, &glyphs, Depth::Mono).unwrap();
        let smooth = write_atlas(9, 4, 10, 6, 65, &glyphs, Depth::Smooth).unwrap();
        let (a, b) = (
            copilot::font::Font::parse(&mono).unwrap(),
            copilot::font::Font::parse(&smooth).unwrap(),
        );
        for y in 0..4 {
            for x in 0..9 {
                assert_eq!(a.pixel('A', x, y), b.pixel('A', x, y), "pixel {x},{y}");
            }
        }
    }

    #[test]
    fn a_proportional_atlas_carries_an_advance_for_each_glyph() {
        let (w, h) = (40usize, 3usize);
        let glyphs: Vec<Vec<u8>> = (0..3).map(|_| ramp(w, h)).collect();
        let spacing = Spacing {
            origin: 2,
            advances: &[7, 41, 12],
        };
        let bytes = write_proportional(w as u8, h as u8, 9, 5, 65, &glyphs, spacing).unwrap();
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 3);
        assert_eq!(bytes.len(), 18 + 1 + 3 + 3 * w.div_ceil(2) * h);

        let font = copilot::font::Font::parse(&bytes).expect("copilot must read it back");
        assert_eq!((font.advance, font.origin()), (9, 2));
        assert_eq!(
            ['A', 'B', 'C', 'D'].map(|ch| font.advance_of(ch)),
            [7, 41, 12, 9]
        );
        for (n, ch) in ['A', 'B', 'C'].iter().enumerate() {
            for y in 0..h {
                for x in 0..w {
                    let got = font.coverage(*ch, x as u32, y as u32);
                    assert_eq!(got, glyphs[n][y * w + x] * 17, "glyph {n} pixel {x},{y}");
                }
            }
        }
    }

    #[test]
    fn spacing_that_does_not_match_the_glyphs_is_rejected() {
        let g = vec![checker(5, 7); 2];
        let with = |origin, advances| Spacing { origin, advances };
        assert_eq!(
            write_proportional(5, 7, 6, 9, 32, &g, with(0, &[6])),
            Err(WriteError::BadSpacing)
        );
        assert_eq!(
            write_proportional(5, 7, 6, 9, 32, &g, with(6, &[6, 6])),
            Err(WriteError::BadSpacing)
        );
        assert_eq!(
            write_proportional(65, 1, 6, 9, 32, &[checker(65, 1)], with(0, &[6])),
            Err(WriteError::BadCell)
        );
    }
}
