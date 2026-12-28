// SPDX-License-Identifier: GPL-3.0-only
//! A [`Surface`] over an ordinary heap buffer.
//!
//! This is the reference implementation of the trait and the one the tests and
//! the simulator draw into. It is also the worked example for anyone writing a
//! real backend: flat memory, so [`Surface::row_mut`] is implemented and the
//! renderer can bypass the per-span dispatch entirely.

use crate::{Caps, Color, PixelFormat, Rect, Size, Surface};
use alloc::vec;
use alloc::vec::Vec;

/// A Surface backed by an ordinary heap buffer.
pub struct MemorySurface {
    buf: Vec<u8>,
    size: Size,
    format: PixelFormat,
    /// A second buffer of the same size, when one was asked for.
    scratch: Option<Vec<u8>>,
}

impl MemorySurface {
    /// A zeroed surface of the given size and format.
    pub fn new(size: Size, format: PixelFormat) -> Self {
        let bpp = format.bytes_per_pixel();
        let len = size.w as usize * size.h as usize * bpp;
        Self {
            buf: vec![0u8; len],
            size,
            format,
            scratch: None,
        }
    }

    /// A zeroed surface of the given size and format, or `None` when there
    /// is not the memory for it: for a display whose frame would rather be
    /// drawn another way than not at all.
    #[must_use]
    pub fn try_new(size: Size, format: PixelFormat) -> Option<Self> {
        let len = (size.w as usize)
            .checked_mul(size.h as usize)?
            .checked_mul(format.bytes_per_pixel())?;
        let mut buf = Vec::new();
        buf.try_reserve_exact(len).ok()?;
        buf.resize(len, 0);
        Some(Self {
            buf,
            size,
            format,
            scratch: None,
        })
    }

    /// Row `y` from column `x`, as whole pixels of a format four bytes
    /// wide; `None` for any other format or a row that is not there.
    fn words(&mut self, x: i32, y: i32, count: usize) -> Option<&mut [[u8; 4]]> {
        if self.format.bytes_per_pixel() != 4 {
            return None;
        }
        let (start, len) = self.span_range(x, y, count)?;
        let row = self.buf.get_mut(start..start + len * 4)?;
        Some(row.as_chunks_mut::<4>().0)
    }

    /// The same surface with a second buffer, so a cross-fade can blend.
    ///
    /// Opt-in because it doubles the memory, and only a cross-fade uses it.
    #[must_use]
    pub fn with_scratch_buffer(mut self) -> Self {
        self.scratch = Some(vec![0u8; self.buf.len()]);
        self
    }

    /// The whole buffer, as the backend's own byte layout.
    pub fn pixels(&self) -> &[u8] {
        &self.buf
    }

    /// Bytes per row.
    #[must_use]
    pub fn stride(&self) -> usize {
        self.size.w as usize * self.format.bytes_per_pixel()
    }

    /// Overwrite every pixel with `color`. Not part of [`Surface`], where it
    /// would invite clearing a framebuffer that is about to be fully repainted;
    /// a host-side buffer does need resetting when its scene is replaced.
    pub fn clear(&mut self, color: Color) {
        let bpp = self.format.bytes_per_pixel();
        let (packed, sig) = color.pack(self.format);
        for px in self.buf.chunks_exact_mut(bpp) {
            px[..sig].copy_from_slice(&packed[..sig]);
        }
    }

    /// Byte offset and pixel count of the on-surface part of a span, or `None`
    /// when none of it lands. `Surface` is a public trait anyone may call
    /// directly, so an unclipped span must not panic.
    fn span_range(&self, x: i32, y: i32, count: usize) -> Option<(usize, usize)> {
        let x = usize::try_from(x).ok()?;
        let y = usize::try_from(y).ok()?;
        let (w, h) = (self.size.w as usize, self.size.h as usize);
        if x >= w || y >= h {
            return None;
        }
        let len = count.min(w - x);
        if len == 0 {
            return None;
        }
        Some((y * self.stride() + x * self.format.bytes_per_pixel(), len))
    }
}

/// Blend `src` into a surface of any format through its rows, as the
/// trait's own `blend_span` does.
fn blend_through_row(surface: &mut MemorySurface, x: i32, y: i32, src: &[Color]) {
    let format = surface.format;
    let bpp = format.bytes_per_pixel();
    let (Ok(start), Some(row)) = (usize::try_from(x), surface.row_mut(y)) else {
        return;
    };
    for (cell, color) in row.chunks_exact_mut(bpp).skip(start).zip(src) {
        let (packed, sig) = color.over(Color::unpack(cell, format)).pack(format);
        cell[..sig].copy_from_slice(&packed[..sig]);
    }
}

impl Surface for MemorySurface {
    fn size(&self) -> Size {
        self.size
    }

    fn format(&self) -> PixelFormat {
        self.format
    }

    /// Read-back and retained content, which a plain buffer has for free, plus
    /// scratch when a second buffer was asked for.
    fn caps(&self) -> Caps {
        let base = Caps::READ_BACK | Caps::RETAINS_CONTENT;
        if self.scratch.is_some() {
            base | Caps::SCRATCH
        } else {
            base
        }
    }

    fn with_scratch(&mut self, alpha: u8, draw: &mut dyn FnMut(&mut dyn Surface)) -> bool {
        let Some(buf) = self.scratch.take() else {
            return false;
        };
        // Drawn into a surface of its own so the renderer sees an ordinary
        // target, then blended back a pixel at a time.
        let mut into = Self {
            buf,
            size: self.size,
            format: self.format,
            scratch: None,
        };
        // Seeded with the front buffer: a pixel format with no alpha cannot
        // mark a pixel unpainted, and one that `draw` leaves alone must blend
        // to what is already there rather than to black.
        into.buf.copy_from_slice(&self.buf);
        draw(&mut into);

        let bpp = self.format.bytes_per_pixel();
        let format = self.format;
        for (front, over) in self
            .buf
            .chunks_exact_mut(bpp)
            .zip(into.buf.chunks_exact(bpp))
        {
            let under = Color::unpack(front, format);
            let mut top = Color::unpack(over, format);
            top.a = alpha;
            let (packed, sig) = top.over(under).pack(format);
            front[..sig].copy_from_slice(&packed[..sig]);
        }
        self.scratch = Some(into.buf);
        true
    }

    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        let bpp = self.format.bytes_per_pixel();
        let (packed, sig) = color.pack(self.format);
        // Whole pixels at a time where a pixel is a word: this is every
        // background, and most of what a frame writes.
        if let Some(row) = self.words(x, y, count as usize) {
            return row.fill(packed);
        }
        let Some((start, len)) = self.span_range(x, y, count as usize) else {
            return;
        };
        let Some(row) = self.buf.get_mut(start..start + len * bpp) else {
            return;
        };
        // One pass over the row rather than a bounds check per pixel: this is
        // the hot path for every solid background the renderer draws.
        for px in row.chunks_exact_mut(bpp) {
            px[..sig].copy_from_slice(&packed[..sig]);
        }
    }

    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        let bpp = self.format.bytes_per_pixel();
        let format = self.format;
        if let Some(row) = self.words(x, y, src.len()) {
            for (px, color) in row.iter_mut().zip(src) {
                *px = color.pack(format).0;
            }
            return;
        }
        let Some((start, len)) = self.span_range(x, y, src.len()) else {
            return;
        };
        let Some(row) = self.buf.get_mut(start..start + len * bpp) else {
            return;
        };
        for (px, color) in row.chunks_exact_mut(bpp).zip(src) {
            let (packed, sig) = color.pack(format);
            px[..sig].copy_from_slice(&packed[..sig]);
        }
    }

    // What the default does through `row_mut`, a word at a time and
    // without reading a pixel nothing shows through.
    fn blend_span(&mut self, x: i32, y: i32, src: &[Color]) {
        let format = self.format;
        let Some(row) = self.words(x, y, src.len()) else {
            return blend_through_row(self, x, y, src);
        };
        for (px, color) in row.iter_mut().zip(src) {
            let shown = match color.is_opaque() {
                true => *color,
                false => color.over(Color::unpack(px, format)),
            };
            *px = shown.pack(format).0;
        }
    }

    fn row_mut(&mut self, y: i32) -> Option<&mut [u8]> {
        let y = usize::try_from(y).ok()?;
        if y >= self.size.h as usize {
            return None;
        }
        let stride = self.stride();
        let start = y * stride;
        let end = start + stride;
        self.buf.get_mut(start..end)
    }

    fn present(&mut self, _damage: Option<Rect>) {
        // No-op: this is a plain memory buffer with no display backend to flip.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;
    use crate::{Rect, Size};

    fn surf(w: u32, h: u32) -> MemorySurface {
        MemorySurface::new(Size { w, h }, PixelFormat::Bgrx8888)
    }

    #[test]
    fn spans_written_a_word_at_a_time_are_the_spans_written_a_byte_at_a_time() {
        // A format two bytes wide takes the general path, and one four wide
        // the quick one; read back, both must hold what was blended.
        let inks = [
            Color::rgb(200, 100, 50),
            Color::rgba(10, 250, 90, 128),
            Color::rgba(255, 255, 255, 1),
            Color::TRANSPARENT,
        ];
        for format in [PixelFormat::Bgrx8888, PixelFormat::Rgbx8888] {
            let mut s = MemorySurface::new(Size { w: 8, h: 2 }, format);
            let under = Color::rgb(40, 80, 160);
            s.fill_span(1, 1, 6, under);
            s.blit_span(2, 1, &inks[..2]);
            s.blend_span(4, 1, &inks);
            let px = |s: &MemorySurface, x: usize| {
                Color::unpack(&s.pixels()[s.stride() + x * 4..][..4], format)
            };
            let opaque = |c: Color| Color::rgb(c.r, c.g, c.b);
            assert_eq!(px(&s, 0), Color::rgb(0, 0, 0), "{format:?}");
            assert_eq!((px(&s, 1), px(&s, 2)), (under, inks[0]));
            assert_eq!(px(&s, 3), opaque(inks[1]), "a copied span keeps no alpha");
            assert_eq!(px(&s, 4), inks[0]);
            assert_eq!(px(&s, 5), opaque(inks[1].over(under)));
            assert_eq!(px(&s, 6), opaque(inks[2].over(under)));
            // Past the end of the row is dropped, not wrapped to the next.
            assert_eq!(&s.pixels()[..s.stride()], &[0; 32][..]);
            assert_eq!(
                s.pixels()[s.stride() + 7 * 4 + 3],
                0xff,
                "blended, so written"
            );
        }
        // And against the same thing done a byte at a time, for a few
        // thousand colours over a few thousand others.
        let mut seed = 0x2545_f491u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let [r, g, b, a] = seed.to_le_bytes();
            // Clear and solid often enough to meet both.
            Color::rgba(r, g, b, [0, 255, a, a][(seed >> 9) as usize % 4])
        };
        for format in [PixelFormat::Bgrx8888, PixelFormat::Rgbx8888] {
            let mut s = MemorySurface::new(Size { w: 64, h: 64 }, format);
            let mut slow = vec![0u8; 64 * 64 * 4];
            for y in 0..64 {
                let (under, over): (Vec<Color>, Vec<Color>) =
                    (0..64).map(|_| (next(), next())).unzip();
                s.blit_span(0, y, &under);
                s.blend_span(0, y, &over);
                let row = &mut slow[y as usize * 256..][..256];
                for ((px, under), over) in
                    row.as_chunks_mut::<4>().0.iter_mut().zip(under).zip(over)
                {
                    px.copy_from_slice(&under.pack(format).0);
                    let shown = over.over(Color::unpack(px, format));
                    px.copy_from_slice(&shown.pack(format).0);
                }
            }
            assert!(s.pixels() == &slow[..], "{format:?}");
        }
        assert!(MemorySurface::try_new(Size { w: 4, h: 4 }, PixelFormat::Rgb565).is_some());
        let vast = Size {
            w: u32::MAX,
            h: u32::MAX,
        };
        assert!(MemorySurface::try_new(vast, PixelFormat::Bgrx8888).is_none());
    }

    #[test]
    fn it_advertises_what_a_plain_buffer_can_actually_do() {
        // `frame` reads RETAINS_CONTENT to decide whether repainting only the
        // damage is even correct, so getting this wrong here would show up as
        // fragments of an older frame rather than as a failing assertion.
        let c = surf(1, 1).caps();
        assert!(c.contains(Caps::READ_BACK | Caps::RETAINS_CONTENT));
        assert!(!c.contains(Caps::ACCELERATED));
    }

    #[test]
    fn a_new_surface_is_zeroed_and_correctly_sized() {
        let s = surf(4, 3);
        assert_eq!(s.stride(), 16);
        assert_eq!(s.pixels().len(), 48);
        assert!(s.pixels().iter().all(|b| *b == 0));
    }

    #[test]
    fn a_fill_lands_in_bgrx_order() {
        let mut s = surf(2, 1);
        s.fill_span(0, 0, 2, Color::rgb(1, 2, 3));
        // B, G, R, X -- red and blue swapped relative to the constructor.
        assert_eq!(&s.pixels()[..4], &[3, 2, 1, 255]);
        assert_eq!(&s.pixels()[4..8], &[3, 2, 1, 255]);
    }

    #[test]
    fn a_span_is_clamped_to_the_row_it_starts_on() {
        // Running off the right edge must not wrap onto the next row, which is
        // the classic stride bug and looks like a diagonal smear.
        let mut s = surf(2, 2);
        s.fill_span(1, 0, 99, Color::WHITE);
        assert_eq!(&s.pixels()[4..8], &[255, 255, 255, 255]);
        assert_eq!(&s.pixels()[8..16], &[0; 8], "row 1 was touched");
    }

    #[test]
    fn negative_coordinates_are_ignored_not_wrapped() {
        // `-1 as usize` is enormous; relying on that to fail a bounds check is
        // luck, and under overflow-checks the next addition would panic.
        let mut s = surf(4, 4);
        s.fill_span(-1, 0, 4, Color::WHITE);
        s.fill_span(0, -1, 4, Color::WHITE);
        s.blit_span(-5, 0, &[Color::WHITE; 4]);
        assert!(s.pixels().iter().all(|b| *b == 0));
        assert!(s.row_mut(-1).is_none());
    }

    #[test]
    fn an_out_of_range_row_yields_nothing() {
        let mut s = surf(4, 4);
        assert!(s.row_mut(4).is_none());
        assert!(s.row_mut(0).is_some());
    }

    #[test]
    fn a_blit_writes_each_source_pixel_once() {
        let mut s = surf(3, 1);
        s.blit_span(0, 0, &[Color::rgb(9, 0, 0), Color::rgb(0, 9, 0)]);
        assert_eq!(&s.pixels()[..4], &[0, 0, 9, 255]);
        assert_eq!(&s.pixels()[4..8], &[0, 9, 0, 255]);
        assert_eq!(&s.pixels()[8..12], &[0, 0, 0, 0], "third pixel untouched");
    }

    #[test]
    fn rgb565_writes_two_bytes_per_pixel() {
        let mut s = MemorySurface::new(Size { w: 2, h: 1 }, PixelFormat::Rgb565);
        assert_eq!(s.stride(), 4);
        s.fill_span(0, 0, 2, Color::WHITE);
        assert_eq!(s.pixels(), &[0xff, 0xff, 0xff, 0xff]);
    }

    #[test]
    fn the_rasteriser_draws_through_it_end_to_end() {
        // The integration that matters: clip, span, pack, store.
        let mut s = surf(4, 4);
        render::fill_rect(&mut s, Rect::new(-1, -1, 3, 3), Color::WHITE);
        // A 2x2 block at the origin survives the clip.
        assert_eq!(&s.pixels()[0..8], &[255; 8]);
        assert_eq!(&s.pixels()[8..16], &[0; 8], "column 2 should be clear");
        assert_eq!(&s.pixels()[32..40], &[0; 8], "row 2 should be clear");
    }
}
