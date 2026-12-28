// SPDX-License-Identifier: GPL-3.0-only
//! Fixed-cell bitmap fonts.
//!
//! Bitmap rather than outline because rasterising an outline needs floating
//! point, a scanline fill and a cache, where a cell lookup is a shift and a
//! mask. Every glyph has the same cell so its address is a multiplication;
//! version 3 of the atlas adds an advance for each glyph, which is all a
//! proportional face needs on top of that. Version 1 holds one bit a pixel
//! and versions 2 and 3 four bits of coverage, which is what lets an edge be
//! blended; `docs/widgets.md` has the layout.

/// Bytes before the first glyph: magic, version, cell metrics, first character
/// and glyph count.
const HEADER_LEN: usize = 18;

/// Widest cell of an atlas whose glyphs all advance alike.
const MAX_FIXED_W: u8 = 32;

/// Widest cell of a proportional atlas, whose cell is its widest glyph and
/// not its typical one.
const MAX_PROPORTIONAL_W: u8 = 64;

/// Why a font atlas could not be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontError {
    /// The first four bytes were not `CPFN`.
    BadMagic,
    /// The version field named a format this build cannot read.
    BadVersion,
    /// A header field held an impossible value.
    BadHeader,
    /// The glyph data was shorter than the header said.
    Truncated,
}

/// A fixed-cell bitmap font.
#[derive(Clone, Debug)]
pub struct Font<'a> {
    /// Width of one glyph cell in pixels.
    pub cell_w: u8,
    /// Height of one glyph cell in pixels.
    pub cell_h: u8,
    /// Pixels to advance after drawing a glyph, where the atlas does not give
    /// that glyph an advance of its own; see [`Self::advance_of`].
    pub advance: u8,
    /// Pixels between baselines.
    pub line_height: u8,
    /// Unicode scalar of glyph index 0.
    pub first_char: u32,
    /// Number of glyphs.
    pub count: u32,
    /// Bits stored for each pixel: 1, or 4 in an atlas that carries coverage.
    bits: u8,
    /// Where the pen sits in a proportional atlas's cell, from its left edge.
    origin: u8,
    /// One advance for each glyph, or empty where they all advance alike.
    advances: &'a [u8],
    /// Raw glyph bitmaps, borrowed from the input.
    glyphs: &'a [u8],
}

impl<'a> Font<'a> {
    /// Parse an atlas from bytes, borrowing the glyph data.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, FontError> {
        if bytes.len() < HEADER_LEN {
            return Err(FontError::Truncated);
        }

        if bytes[0..4] != *b"CPFN" {
            return Err(FontError::BadMagic);
        }

        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        let (bits, proportional) = match version {
            1 => (1, false),
            2 => (4, false),
            3 => (4, true),
            _ => return Err(FontError::BadVersion),
        };

        let cell_w = bytes[6];
        let cell_h = bytes[7];
        let advance = bytes[8];
        let line_height = bytes[9];

        let widest = if proportional {
            MAX_PROPORTIONAL_W
        } else {
            MAX_FIXED_W
        };
        if !(1..=widest).contains(&cell_w) {
            return Err(FontError::BadHeader);
        }
        if !(1..=64).contains(&cell_h) {
            return Err(FontError::BadHeader);
        }

        let first_char = u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]);
        let count = u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);

        if count < 1 {
            return Err(FontError::BadHeader);
        }

        let row_bytes = (cell_w as usize * bits as usize).div_ceil(8);
        let bytes_per_glyph = row_bytes * cell_h as usize;
        let glyph_count = usize::try_from(count).map_err(|_| FontError::Truncated)?;
        let body = &bytes[HEADER_LEN..];
        // The pen's place in the cell and then the advances sit ahead of the
        // glyphs, so a glyph's address stays a multiplication.
        let (origin, advances, body) = if proportional {
            let (&origin, rest) = body.split_first().ok_or(FontError::Truncated)?;
            let (advances, rest) = rest
                .split_at_checked(glyph_count)
                .ok_or(FontError::Truncated)?;
            (origin, advances, rest)
        } else {
            (0, &body[..0], body)
        };
        if origin > cell_w {
            return Err(FontError::BadHeader);
        }
        // Checked, because `count` is the file's word for it and on a 32-bit
        // target a large one overflows the multiply.
        let glyphs = glyph_count
            .checked_mul(bytes_per_glyph)
            .and_then(|len| body.get(..len))
            .ok_or(FontError::Truncated)?;

        Ok(Font {
            cell_w,
            cell_h,
            advance,
            line_height,
            first_char,
            count,
            bits,
            origin,
            advances,
            glyphs,
        })
    }

    /// Pixels the pen moves after the glyph for `ch`: its own advance in a
    /// proportional atlas, and [`Self::advance`] in any other or for a
    /// character outside the font.
    #[must_use]
    pub fn advance_of(&self, ch: char) -> u8 {
        (ch as u32)
            .checked_sub(self.first_char)
            .and_then(|index| self.advances.get(usize::try_from(index).ok()?))
            .copied()
            .unwrap_or(self.advance)
    }

    /// Whether each glyph has an advance of its own.
    #[must_use]
    pub fn is_proportional(&self) -> bool {
        !self.advances.is_empty()
    }

    /// How far right of a cell's left edge the pen sits when its glyph is
    /// drawn; zero unless the atlas is proportional.
    #[must_use]
    pub fn origin(&self) -> u8 {
        self.origin
    }

    /// Width of `text` set in one line at scale 1, in pixels.
    ///
    /// Fixed cells are measured to the end of the last cell, without the gap
    /// an advance would leave after it; a proportional run is the sum of its
    /// advances, whose side bearings are that gap already.
    #[must_use]
    pub fn width_of(&self, text: &str) -> u32 {
        if !self.is_proportional() {
            let gaps = (text.chars().count() as u32).saturating_sub(1);
            let cell = if text.is_empty() { 0 } else { self.cell_w };
            return gaps
                .saturating_mul(u32::from(self.advance))
                .saturating_add(u32::from(cell));
        }
        text.chars().fold(0u32, |w, ch| {
            w.saturating_add(u32::from(self.advance_of(ch)))
        })
    }

    /// Bytes per glyph row.
    pub fn row_bytes(&self) -> usize {
        (self.cell_w as usize * self.bits as usize).div_ceil(8)
    }

    /// Whether the atlas carries coverage, rather than one bit a pixel.
    #[must_use]
    pub fn has_coverage(&self) -> bool {
        self.bits != 1
    }

    /// Whether the pixel at (x, y) of the glyph for `ch` is ink: at least
    /// half covered, in an atlas that carries coverage.
    ///
    /// Returns false for any character outside the font, and for any (x, y)
    /// outside the cell, so callers never need to range check.
    pub fn pixel(&self, ch: char, x: u32, y: u32) -> bool {
        self.coverage(ch, x, y) >= 128
    }

    /// How much of the pixel at (x, y) of the glyph for `ch` is ink, from 0
    /// to 255; a one-bit atlas answers only with those two.
    ///
    /// Zero for any character outside the font and any (x, y) outside the
    /// cell, as [`Self::pixel`] is false there.
    #[must_use]
    pub fn coverage(&self, ch: char, x: u32, y: u32) -> u8 {
        let Some(index) = (ch as u32).checked_sub(self.first_char) else {
            return 0;
        };
        if index >= self.count || x >= self.cell_w as u32 || y >= self.cell_h as u32 {
            return 0;
        }

        let row_bytes = self.row_bytes();
        let row = index as usize * row_bytes * self.cell_h as usize + y as usize * row_bytes;
        // The leftmost pixel is in the high bits of its byte at either depth.
        if self.bits == 1 {
            let byte = self.glyphs.get(row + (x / 8) as usize).copied();
            return byte.map_or(0, |b| if (b >> (7 - x % 8)) & 1 != 0 { 255 } else { 0 });
        }
        let byte = self.glyphs.get(row + (x / 2) as usize).copied();
        // A nibble times seventeen spreads 0..=15 over exactly 0..=255.
        byte.map_or(0, |b| ((b >> (4 - 4 * (x % 2))) & 0x0F) * 17)
    }
}

/// The font compiled into the crate: a 5x7 cell covering printable ASCII,
/// authored for this project. A real panel is expected to ship its own atlas
/// built by `fontconv`.
pub const DEFAULT: &[u8] = include_bytes!("default.cpfn");

/// The faces compiled in beside the default, by the name a scene asks for
/// them with: Hack, regular and bold, at four pixel sizes.
///
/// Hack is MIT licensed over the Bitstream Vera licence; both texts are in
/// `LICENSE-HACK.md` beside this file and travel with anything built from it.
pub const BUILTIN: &[(&str, &[u8])] = &[
    ("hack-16", include_bytes!("hack-16.cpfn")),
    ("hack-24", include_bytes!("hack-24.cpfn")),
    ("hack-32", include_bytes!("hack-32.cpfn")),
    ("hack-48", include_bytes!("hack-48.cpfn")),
    ("hack-bold-16", include_bytes!("hack-bold-16.cpfn")),
    ("hack-bold-24", include_bytes!("hack-bold-24.cpfn")),
    ("hack-bold-32", include_bytes!("hack-bold-32.cpfn")),
    ("hack-bold-48", include_bytes!("hack-bold-48.cpfn")),
];

/// The name a scene gives the host's own font, which is font number 0.
pub const HOST: &str = "default";

/// What a scene calls the font file at `path`: its name without directories
/// or extension, so `fonts/din.cpfn` is asked for as `din`.
#[must_use]
pub fn stem(path: &str) -> &str {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    file.rsplit_once('.').map_or(file, |(name, _)| name)
}

/// The number a widget holds for the font called `name`: 0 for the host's,
/// then the [`BUILTIN`] faces, then the scene's own `files` in the order it
/// lists them. `None` for a name that is none of those.
#[must_use]
pub fn id_of<S: AsRef<str>>(name: &str, files: &[S]) -> Option<u32> {
    let place = if name == HOST {
        0
    } else if let Some(i) = BUILTIN.iter().position(|(n, _)| *n == name) {
        1 + i
    } else {
        1 + BUILTIN.len() + files.iter().position(|f| stem(f.as_ref()) == name)?
    };
    u32::try_from(place).ok()
}

/// The name [`id_of`] turns into `id`, or `None` for a number past the end.
#[must_use]
pub fn name_of<S: AsRef<str>>(id: u32, files: &[S]) -> Option<&str> {
    let place = usize::try_from(id).ok()?;
    match place.checked_sub(1) {
        None => Some(HOST),
        Some(i) if i < BUILTIN.len() => Some(BUILTIN[i].0),
        Some(i) => files.get(i - BUILTIN.len()).map(|f| stem(f.as_ref())),
    }
}

/// The font numbered `id`, given the host's own and the ones it loaded for
/// the scene. A number with no font behind it draws in the host's, so a file
/// that failed to load costs a label its face and not its text.
#[must_use]
pub fn pick<'a>(id: u32, host: &Font<'a>, loaded: &[Font<'a>]) -> Font<'a> {
    let Some(i) = usize::try_from(id).ok().and_then(|n| n.checked_sub(1)) else {
        return host.clone();
    };
    let found = match BUILTIN.get(i) {
        Some((_, bytes)) => Font::parse(bytes).ok(),
        None => loaded.get(i - BUILTIN.len()).cloned(),
    };
    found.unwrap_or_else(|| host.clone())
}

/// The built-in font, parsed.
#[must_use]
pub fn default_font() -> Font<'static> {
    // The atlas is compiled in and a test parses it, so this cannot fail.
    Font::parse(DEFAULT).expect("the compiled-in atlas must parse")
}

#[cfg(test)]
mod proportional_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_atlas_parses() {
        let f = default_font();
        assert_eq!((f.cell_w, f.cell_h), (5, 7));
        assert_eq!(f.first_char, 32);
        assert_eq!(f.count, 95, "printable ASCII, space through tilde");
    }

    #[test]
    fn every_compiled_in_face_parses_and_has_ink() {
        for (name, bytes) in BUILTIN {
            let f = Font::parse(bytes).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!((f.first_char, f.count), (32, 95), "{name}");
            assert!(
                (0..u32::from(f.cell_h))
                    .any(|y| (0..u32::from(f.cell_w)).any(|x| f.pixel('8', x, y))),
                "{name}"
            );
        }
    }

    #[test]
    fn a_font_is_numbered_host_then_compiled_in_then_the_scenes_own() {
        let files = ["fonts/din.cpfn", "big.cpfn"];
        assert_eq!(id_of(HOST, &files), Some(0));
        assert_eq!(id_of("hack-16", &files), Some(1));
        let own = 1 + BUILTIN.len() as u32;
        assert_eq!(id_of("din", &files), Some(own));
        assert_eq!(id_of("big", &files), Some(own + 1));
        assert_eq!(id_of("din.cpfn", &files), None);
        for id in 0..own + 2 {
            assert_eq!(id_of(name_of(id, &files).unwrap(), &files), Some(id));
        }
        assert_eq!(name_of(own + 2, &files), None);
    }

    #[test]
    fn a_number_with_no_font_behind_it_draws_in_the_hosts() {
        let host = default_font();
        let own = 1 + BUILTIN.len() as u32;
        assert_eq!(pick(0, &host, &[]).cell_h, 7);
        assert_eq!(pick(1, &host, &[]).cell_h, 15);
        assert_eq!(pick(own, &host, &[]).cell_h, 7, "a file that did not load");
        let loaded = [Font::parse(BUILTIN[3].1).unwrap()];
        assert_eq!(pick(own, &host, &loaded).cell_h, 43);
        assert_eq!(pick(u32::MAX, &host, &loaded).cell_h, 7);
    }

    #[test]
    fn a_space_is_blank_and_a_digit_is_not() {
        let f = default_font();
        let ink =
            |ch| (0..f.cell_h as u32).any(|y| (0..f.cell_w as u32).any(|x| f.pixel(ch, x, y)));
        assert!(!ink(' '), "space must be empty");
        for ch in "0123456789".chars() {
            assert!(ink(ch), "{ch} has no ink");
        }
    }

    #[test]
    fn the_glyph_for_one_has_its_stem_where_it_was_drawn() {
        // Pins the bit order: bit 7 of a row byte is the LEFTMOST pixel. Get
        // that backwards and every glyph is mirrored, which is obvious on a
        // screen and invisible in a hex dump.
        let f = default_font();
        assert!(f.pixel('1', 2, 0), "top of the stem");
        assert!(f.pixel('1', 1, 1), "the flag on the left");
        assert!(!f.pixel('1', 4, 0), "nothing on the right");
    }

    #[test]
    fn characters_outside_the_font_are_blank_rather_than_wrapping() {
        // A char below first_char would make the index subtraction underflow;
        // one above count would read another glyph's bits.
        let f = default_font();
        assert!(!f.pixel('\u{1}', 0, 0));
        assert!(!f.pixel('\u{2028}', 0, 0));
        assert!(!f.pixel('~', 99, 0), "out of cell horizontally");
        assert!(!f.pixel('~', 0, 99), "out of cell vertically");
    }

    #[test]
    fn a_truncated_atlas_is_rejected() {
        for n in [0, 4, 17, DEFAULT.len() - 1] {
            assert!(Font::parse(&DEFAULT[..n]).is_err(), "{n} bytes should fail");
        }
    }

    #[test]
    fn a_foreign_or_future_atlas_is_rejected() {
        let mut bad = DEFAULT.to_vec();
        bad[0] = b'X';
        assert_eq!(Font::parse(&bad).unwrap_err(), FontError::BadMagic);

        let mut bad = DEFAULT.to_vec();
        bad[4] = 99;
        assert_eq!(Font::parse(&bad).unwrap_err(), FontError::BadVersion);
    }

    /// A version 2 atlas of one 3x2 glyph, `A`, whose nibbles count up from 1.
    fn coverage_atlas() -> alloc::vec::Vec<u8> {
        let mut bytes = b"CPFN".to_vec();
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&[3, 2, 4, 3]);
        bytes.extend_from_slice(&65u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&[0x12, 0x30, 0x7F, 0x80]);
        bytes
    }

    #[test]
    fn a_coverage_atlas_gives_each_pixel_its_nibble() {
        let bytes = coverage_atlas();
        let f = Font::parse(&bytes).unwrap();
        assert!(f.has_coverage());
        assert_eq!(f.row_bytes(), 2);
        let row = |y| [0, 1, 2].map(|x| f.coverage('A', x, y));
        assert_eq!(row(0), [17, 34, 51]);
        assert_eq!(row(1), [7 * 17, 255, 8 * 17]);
        // Ink is half covered or more, so a one-bit reader of this atlas
        // sees what a threshold at a half would have written.
        assert_eq!([0, 1, 2].map(|x| f.pixel('A', x, 1)), [false, true, true]);
        assert_eq!(f.coverage('A', 3, 0), 0, "past the cell");
        assert_eq!(f.coverage('B', 0, 0), 0, "past the font");
    }

    #[test]
    fn a_truncated_coverage_atlas_is_rejected() {
        let bytes = coverage_atlas();
        let short = &bytes[..bytes.len() - 1];
        assert_eq!(Font::parse(short).unwrap_err(), FontError::Truncated);
    }

    #[test]
    fn a_one_bit_atlas_is_all_or_nothing() {
        let f = default_font();
        assert!(!f.has_coverage());
        for y in 0..7 {
            for x in 0..5 {
                let want = if f.pixel('8', x, y) { 255 } else { 0 };
                assert_eq!(f.coverage('8', x, y), want);
            }
        }
    }

    #[test]
    fn an_impossible_cell_size_is_rejected() {
        let mut bad = DEFAULT.to_vec();
        bad[6] = 0;
        assert_eq!(Font::parse(&bad).unwrap_err(), FontError::BadHeader);
        let mut bad = DEFAULT.to_vec();
        bad[7] = 200;
        assert_eq!(Font::parse(&bad).unwrap_err(), FontError::BadHeader);
    }
}
