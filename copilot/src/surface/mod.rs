// SPDX-License-Identifier: GPL-3.0-only
//! The boundary between the toolkit and whatever actually owns the pixels.
//!
//! [`Surface::size`], [`Surface::format`], [`Surface::fill_span`],
//! [`Surface::blit_span`] and [`Surface::present`] make a working backend;
//! every other method defaults to declining, so a driver accelerates what its
//! hardware has and the software rasteriser draws the rest. The trait hands
//! out rows rather than one buffer because an SPI panel has no memory to lend
//! and a flipped framebuffer is a different buffer each frame. Call order is
//! [`Surface::upload`] when a scene loads, then per frame
//! [`Surface::begin_frame`], the drawing methods and [`Surface::present`];
//! `docs/backends.md` is the long form.
//!
//! ```
//! use copilot::{Caps, Color, PixelFormat, Rect, Size, Surface};
//!
//! struct Blitter;
//!
//! impl Surface for Blitter {
//!     fn size(&self) -> Size { Size { w: 480, h: 480 } }
//!     fn format(&self) -> PixelFormat { PixelFormat::Rgb565 }
//!     fn fill_span(&mut self, _x: i32, _y: i32, _n: u32, _c: Color) { /* one row */ }
//!     fn blit_span(&mut self, _x: i32, _y: i32, _src: &[Color]) { /* one row */ }
//!     fn present(&mut self, _damage: Option<Rect>) { /* flip */ }
//!
//!     // Everything below here is optional.
//!     fn caps(&self) -> Caps { Caps::ACCELERATED | Caps::RETAINS_CONTENT }
//!     fn draw_rect(&mut self, rect: Rect, _color: Color) -> bool {
//!         // Hardware that only fills narrow rectangles declines the rest,
//!         // and the renderer emits spans for them instead.
//!         rect.size.w <= 2048
//!     }
//! }
//! ```

use crate::render::Damage;
use crate::{Color, Rect, Size};

pub mod caps;
pub mod outline;
pub mod primitive;
pub mod soft;
pub mod texture;

pub use caps::Caps;
pub use primitive::Primitive;
pub use soft::Soft;
pub use texture::TextureId;

/// How a backend expects a pixel to be laid out in memory.
///
/// The renderer composites in [`Color`] and converts once, at the surface
/// boundary, so no drawing code anywhere else in the crate needs to know which
/// of these it is talking to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum PixelFormat {
    /// 32 bits per pixel, byte order B, G, R, X. What the VideoCore hands back
    /// on a Raspberry Pi in the mode digidash asks for.
    Bgrx8888,
    /// 32 bits per pixel, byte order R, G, B, X.
    Rgbx8888,
    /// 16 bits per pixel, 5 red, 6 green, 5 blue, packed little-endian. The
    /// common format for small SPI panels.
    Rgb565,
}

impl PixelFormat {
    /// Bytes one pixel occupies in this format.
    #[must_use]
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Bgrx8888 | Self::Rgbx8888 => 4,
            Self::Rgb565 => 2,
        }
    }
}

/// The least alpha a surface that cannot be read back paints, and paints
/// solid: anything fainter it leaves alone.
pub(crate) const HALF_COVERED: u8 = 128;

/// The most pixels such a surface is handed in one call.
const SOLID_RUN: usize = 64;

/// Composite `count` pixels of `color` from (`x`, `y`) as blended spans.
pub(crate) fn blend_in_spans<S: Surface + ?Sized>(
    surface: &mut S,
    x: i32,
    y: i32,
    count: u32,
    color: Color,
) {
    let run = [color; SOLID_RUN];
    let mut done = 0;
    while done < count {
        let n = (count - done).min(SOLID_RUN as u32);
        let at = x.saturating_add(done as i32);
        surface.blend_span(at, y, &run[..n as usize]);
        done += n;
    }
}

/// A destination the renderer can draw into. Coordinates passed to these
/// methods are already clipped to [`Surface::size`], so an implementation may
/// treat every span as in bounds.
pub trait Surface {
    /// Dimensions of the drawable area, in pixels.
    fn size(&self) -> Size;

    /// The pixel layout this surface expects.
    fn format(&self) -> PixelFormat;

    /// Fill `count` pixels starting at (`x`, `y`) with a single colour.
    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color);

    /// Copy `src.len()` pixels starting at (`x`, `y`).
    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]);

    /// What this backend can do beyond the required methods; [`Caps::NONE`] is
    /// the conservative default.
    fn caps(&self) -> Caps {
        Caps::NONE
    }

    /// Borrow row `y` as raw pixels, if this surface is flat memory. `None`,
    /// the default, sends the renderer to the span methods.
    fn row_mut(&mut self, _y: i32) -> Option<&mut [u8]> {
        None
    }

    /// Composite `src` over the pixels starting at (`x`, `y`). The default
    /// blends through [`Self::row_mut`]; a surface that cannot be read back
    /// gets the pixels at least half covered written opaque and the rest left
    /// alone.
    fn blend_span(&mut self, x: i32, y: i32, src: &[Color]) {
        let format = self.format();
        let bpp = format.bytes_per_pixel();
        let Ok(start) = usize::try_from(x) else {
            return;
        };
        if let Some(row) = self.row_mut(y) {
            let px = row.chunks_exact_mut(bpp).skip(start);
            for (cell, color) in px.zip(src) {
                let under = Color::unpack(cell, format);
                let (packed, sig) = color.over(under).pack(format);
                cell[..sig].copy_from_slice(&packed[..sig]);
            }
            return;
        }
        // A run at a time: a call for every pixel costs a framebuffer far
        // more than the pixels do.
        let mut run = [Color::BLACK; SOLID_RUN];
        let (mut from, mut len) = (x, 0);
        for (i, color) in src.iter().enumerate() {
            let solid = color.a >= HALF_COVERED;
            if solid {
                if len == 0 {
                    from = x.saturating_add(i as i32);
                }
                run[len] = Color::rgb(color.r, color.g, color.b);
                len += 1;
            }
            if len == run.len() || (!solid && len > 0) {
                self.blit_span(from, y, &run[..len]);
                len = 0;
            }
        }
        if len > 0 {
            self.blit_span(from, y, &run[..len]);
        }
    }

    /// Composite `count` pixels of the one `color` starting at (`x`, `y`):
    /// what [`Self::blend_span`] makes of that many, which for a colour with
    /// nothing showing through it is a fill. A surface that passes what it
    /// is given on to another, moved or measured, must send this the way it
    /// sends a blended span.
    fn blend_run(&mut self, x: i32, y: i32, count: u32, color: Color) {
        if color.is_opaque() {
            return self.fill_span(x, y, count, color);
        }
        blend_in_spans(self, x, y, count, color);
    }

    /// Open a frame that is about to repaint `damage`, paired with
    /// [`Self::present`].
    ///
    /// Wait for the previous flip here rather than in `present`, so the
    /// renderer composes during the gap instead of blocking after it.
    fn begin_frame(&mut self, _damage: &Damage) {}

    /// Draw a solid rectangle, returning whether the backend did.
    ///
    /// `rect` is already clipped to the damage rectangle and the surface.
    /// `false`, the default, sends it to the software rasteriser.
    fn draw_rect(&mut self, _rect: Rect, _color: Color) -> bool {
        false
    }

    /// Draw a `src_w` x `src_h` image scaled to `dst`, painting only `area`.
    ///
    /// `dst` fixes the scale and `area`, already clipped, bounds the painting.
    /// Sampling is nearest-neighbour; `src` is row-major and may be short.
    fn draw_image(
        &mut self,
        _dst: Rect,
        _area: Rect,
        _src: &[Color],
        _src_w: u32,
        _src_h: u32,
    ) -> bool {
        false
    }

    /// Fill `dst` with a ramp from `from` to `to`, painting only `area`.
    ///
    /// `vertical` runs it top to bottom, otherwise left to right. The ramp
    /// spans `dst`, so a partial repaint produces the same pixels as a full one.
    fn draw_gradient(
        &mut self,
        _dst: Rect,
        _area: Rect,
        _from: Color,
        _to: Color,
        _vertical: bool,
    ) -> bool {
        false
    }

    /// Draw a curved or diagonal shape, returning whether the backend did.
    ///
    /// `area` is already clipped; the shape's own coordinates are not. Decline
    /// when `antialias` is set and the hardware cannot blend, so that the
    /// software path draws what the scene asked for.
    fn draw_primitive(
        &mut self,
        _prim: Primitive,
        _area: Rect,
        _color: Color,
        _antialias: bool,
    ) -> bool {
        false
    }

    /// Fill the outline through `points`, in pixels, by the even-odd rule,
    /// returning whether the backend did.
    ///
    /// `area` is already clipped and bounds the painting.
    /// [`outline::triangles`] cuts one into triangles for hardware that
    /// draws nothing else.
    fn draw_outline(
        &mut self,
        _points: &[(f32, f32)],
        _area: Rect,
        _color: Color,
        _antialias: bool,
    ) -> bool {
        false
    }

    /// Blend a haze or a pool of light, returning whether the backend did.
    ///
    /// It is given as a few cells to be sampled between, which hardware does
    /// in one quad and the renderer otherwise does a pixel at a time.
    fn draw_soft(&mut self, _soft: &Soft<'_>) -> bool {
        false
    }

    /// Offer `id`'s pixels for the backend to keep, returning whether it did.
    ///
    /// Called when a scene loads, never during a frame. `true` promises that a
    /// later [`Self::draw_texture`] with this `id` draws these pixels.
    fn upload(&mut self, _id: TextureId, _pixels: &[Color], _width: u32, _height: u32) -> bool {
        false
    }

    /// Draw resident texture `id` scaled to `dst`, painting only `area`.
    ///
    /// The rectangles mean exactly what they do in [`Self::draw_image`]. A
    /// backend must answer `false` for an `id` it never took, and the renderer
    /// then falls back to scaling and blitting the pixels itself.
    fn draw_texture(&mut self, _id: TextureId, _dst: Rect, _area: Rect) -> bool {
        false
    }

    /// Draw into a second full-size buffer, then composite it over this surface
    /// at `alpha`, returning whether the backend did. Only a cross-fade asks,
    /// and only of a backend claiming [`Caps::SCRATCH`]; declining gets a cut
    /// instead.
    fn with_scratch(&mut self, _alpha: u8, _draw: &mut dyn FnMut(&mut dyn Surface)) -> bool {
        false
    }

    /// Drop any memory held for `id`. Releasing one that was never taken is not
    /// an error.
    fn release(&mut self, _id: TextureId) {}

    /// Announce that `damage` has been redrawn and should reach the display,
    /// closing the frame [`Self::begin_frame`] opened. `damage` is `None` when
    /// nothing changed, which a backend that must flip unconditionally has to
    /// notice itself.
    fn present(&mut self, damage: Option<Rect>);
}
