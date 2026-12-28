// SPDX-License-Identifier: GPL-3.0-only
//! GIF decoding.
//!
//! GIF rather than a video codec because it is the one animated format small
//! enough to own outright: a palette, a block structure, and LZW. Everything
//! after that is bookkeeping.

pub mod lzw;

use alloc::vec::Vec;

use super::MAX_PIXELS;
use crate::Color;

#[cfg(test)]
mod tests;

/// Why a GIF could not be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GifError {
    /// The signature was not GIF87a or GIF89a.
    BadMagic,
    /// The file ended inside a structure.
    UnexpectedEnd,
    /// A header field held an impossible value.
    BadHeader,
    /// A feature this decoder does not implement.
    Unsupported,
    /// The compressed data could not be decoded.
    Corrupt,
}

/// A GIF's logical screen, and its global palette if it has one.
#[derive(Clone, Debug)]
pub struct Screen {
    /// Logical screen width in pixels.
    pub width: u16,
    /// Logical screen height in pixels.
    pub height: u16,
    /// Index into the global palette used for pixels no frame covers.
    pub background: u8,
    /// The global colour table, empty if the file has none.
    pub palette: Vec<Color>,
}

/// Read the header, logical screen descriptor and global colour table,
/// returning the screen and the byte offset just past them.
pub fn screen(bytes: &[u8]) -> Result<(Screen, usize), GifError> {
    let magic = bytes.get(0..6).ok_or(GifError::UnexpectedEnd)?;
    if magic != b"GIF87a" && magic != b"GIF89a" {
        return Err(GifError::BadMagic);
    }

    let lsd_start = 6;
    let lsd = bytes
        .get(lsd_start..lsd_start + 7)
        .ok_or(GifError::UnexpectedEnd)?;

    let width = u16::from_le_bytes([lsd[0], lsd[1]]);
    let height = u16::from_le_bytes([lsd[2], lsd[3]]);

    if width == 0 || height == 0 {
        return Err(GifError::BadHeader);
    }

    let packed = lsd[4];
    let has_gct = packed & 0x80 != 0;
    let n = packed & 0x07;
    let background = lsd[5];

    let mut offset = lsd_start + 7;

    let palette = if has_gct {
        let entry_count = 1usize << (n + 1);
        let table_len = entry_count * 3;
        let table = bytes
            .get(offset..offset + table_len)
            .ok_or(GifError::UnexpectedEnd)?;

        offset += table_len;
        colors(table)
    } else {
        Vec::new()
    };

    Ok((
        Screen {
            width,
            height,
            background,
            palette,
        },
        offset,
    ))
}

/// A colour table's RGB triples as colours.
fn colors(table: &[u8]) -> Vec<Color> {
    table
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| Color::rgb(c[0], c[1], c[2]))
        .collect()
}

/// One frame of an animation, already composited onto the logical screen.
#[derive(Clone, Debug)]
pub struct Frame {
    /// Full-screen RGBA pixels, row-major from the top left.
    pub pixels: Vec<Color>,
    /// How long to show this frame, in microseconds.
    pub delay_us: u64,
}

/// A decoded animation.
#[derive(Clone, Debug)]
pub struct Animation {
    /// Logical screen width.
    pub width: u16,
    /// Logical screen height.
    pub height: u16,
    /// Frames in playback order. Never empty on success.
    pub frames: Vec<Frame>,
}

/// What to do with a frame's area before the next one is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Disposal {
    /// Leave it; the next frame draws on top.
    Keep,
    /// Clear it to the background.
    Background,
    /// Restore whatever was there before this frame.
    Previous,
}

/// Longest animation this decoder will assemble, in frames. Each frame costs a
/// full screen of RGBA, and the cap is what stops a file exhausting a fixed
/// heap.
pub const MAX_FRAMES: usize = 512;

/// How long a frame with a zero or absent delay is shown, in microseconds.
///
/// It means "as fast as sensible"; browsers settled on 100 ms, and anything
/// shorter runs the animation at frame rate.
pub(crate) const DEFAULT_DELAY_US: u64 = 100_000;

/// Decode a whole GIF into full-screen frames with disposal already applied, so
/// showing frame *n* is an index rather than a replay. No input panics.
pub fn decode(bytes: &[u8]) -> Result<Animation, GifError> {
    let (scr, mut at) = screen(bytes)?;
    let px = pixel_count(scr.width as usize, scr.height as usize)?;

    // The canvas frames are composited onto, and the copy kept for
    // Disposal::Previous.
    let mut canvas = alloc::vec![Color::TRANSPARENT; px];
    let mut saved = canvas.clone();
    let mut frames: Vec<Frame> = Vec::new();

    // Values from the most recent Graphic Control Extension. They apply to the
    // next image descriptor and are reset after it, which is the part of the
    // spec most decoders get wrong by making them sticky.
    let mut delay_cs = 0u16;
    let mut transparent: Option<u8> = None;
    let mut disposal = Disposal::Keep;

    while frames.len() < MAX_FRAMES {
        let block = *bytes.get(at).ok_or(GifError::UnexpectedEnd)?;
        at += 1;
        match block {
            // Trailer.
            0x3b => break,
            // Extension.
            0x21 => {
                let label = *bytes.get(at).ok_or(GifError::UnexpectedEnd)?;
                at += 1;
                if label == 0xf9 {
                    let size = *bytes.get(at).ok_or(GifError::UnexpectedEnd)? as usize;
                    let body = bytes
                        .get(at + 1..at + 1 + size)
                        .ok_or(GifError::UnexpectedEnd)?;
                    if size >= 4 {
                        let packed = body[0];
                        disposal = match (packed >> 2) & 0x07 {
                            2 => Disposal::Background,
                            3 => Disposal::Previous,
                            _ => Disposal::Keep,
                        };
                        delay_cs = u16::from_le_bytes([body[1], body[2]]);
                        transparent = (packed & 1 != 0).then_some(body[3]);
                    }
                    at += 1 + size;
                }
                at = skip_blocks(bytes, at)?;
            }
            // Image descriptor.
            0x2c => {
                at = image(
                    bytes,
                    at,
                    &scr,
                    &mut canvas,
                    &mut saved,
                    &mut frames,
                    delay_cs,
                    transparent,
                    disposal,
                )?;
                // Control values apply to one image only.
                delay_cs = 0;
                transparent = None;
                disposal = Disposal::Keep;
            }
            _ => return Err(GifError::Unsupported),
        }
    }

    if frames.is_empty() {
        return Err(GifError::UnexpectedEnd);
    }
    Ok(Animation {
        width: scr.width,
        height: scr.height,
        frames,
    })
}

/// `w * h`, refused when it is more than a decoder should allocate for.
fn pixel_count(w: usize, h: usize) -> Result<usize, GifError> {
    w.checked_mul(h)
        .filter(|n| *n <= MAX_PIXELS)
        .ok_or(GifError::BadHeader)
}

/// Walk a chain of length-prefixed sub-blocks, returning the offset past it.
fn skip_blocks(bytes: &[u8], mut at: usize) -> Result<usize, GifError> {
    loop {
        let n = *bytes.get(at).ok_or(GifError::UnexpectedEnd)? as usize;
        at += 1;
        if n == 0 {
            return Ok(at);
        }
        at = at.checked_add(n).ok_or(GifError::UnexpectedEnd)?;
        if at > bytes.len() {
            return Err(GifError::UnexpectedEnd);
        }
    }
}

/// Concatenate a chain of sub-blocks, returning the data and the offset past it.
fn gather(bytes: &[u8], mut at: usize) -> Result<(Vec<u8>, usize), GifError> {
    let mut out = Vec::new();
    loop {
        let n = *bytes.get(at).ok_or(GifError::UnexpectedEnd)? as usize;
        at += 1;
        if n == 0 {
            return Ok((out, at));
        }
        let chunk = bytes.get(at..at + n).ok_or(GifError::UnexpectedEnd)?;
        out.extend_from_slice(chunk);
        at += n;
    }
}

/// Decode the image at `at` onto the canvas and push the composited frame,
/// returning the offset just past it.
// Every argument is a distinct GIF concept; bundling them into a struct would
// only move the list somewhere else.
#[allow(clippy::too_many_arguments)]
fn image(
    bytes: &[u8],
    mut at: usize,
    scr: &Screen,
    canvas: &mut [Color],
    saved: &mut Vec<Color>,
    frames: &mut Vec<Frame>,
    delay_cs: u16,
    transparent: Option<u8>,
    disposal: Disposal,
) -> Result<usize, GifError> {
    let d = bytes.get(at..at + 9).ok_or(GifError::UnexpectedEnd)?;
    let fx = u16::from_le_bytes([d[0], d[1]]) as usize;
    let fy = u16::from_le_bytes([d[2], d[3]]) as usize;
    let fw = u16::from_le_bytes([d[4], d[5]]) as usize;
    let fh = u16::from_le_bytes([d[6], d[7]]) as usize;
    let packed = d[8];
    at += 9;

    let local = packed & 0x80 != 0;
    let interlaced = packed & 0x40 != 0;
    let local_palette;
    let palette: &[Color] = if local {
        let n = 2usize << (packed & 0x07);
        let raw = bytes.get(at..at + n * 3).ok_or(GifError::UnexpectedEnd)?;
        at += n * 3;
        local_palette = colors(raw);
        &local_palette
    } else {
        &scr.palette
    };
    if palette.is_empty() {
        return Err(GifError::BadHeader);
    }

    let min_code_size = *bytes.get(at).ok_or(GifError::UnexpectedEnd)?;
    at += 1;
    let (data, next) = gather(bytes, at)?;

    let count = pixel_count(fw, fh)?;
    let indices = lzw::decode(min_code_size, &data, count)?;

    if disposal == Disposal::Previous {
        saved.clear();
        saved.extend_from_slice(canvas);
    }

    let sw = scr.width as usize;
    for (i, &idx) in indices.iter().enumerate() {
        // An interlaced frame's rows arrive in four passes; without this the
        // image decodes correctly but appears shredded into bands.
        let row = if interlaced {
            deinterlace(i / fw.max(1), fh)
        } else {
            i / fw.max(1)
        };
        let col = i % fw.max(1);
        let (x, y) = (fx + col, fy + row);
        if x >= sw || y >= scr.height as usize {
            continue;
        }
        if Some(idx) == transparent {
            // Transparent means "leave what is underneath", not "write
            // nothing" -- the distinction only shows up on the second frame.
            continue;
        }
        if let Some(c) = palette.get(idx as usize) {
            canvas[y * sw + x] = *c;
        }
    }

    frames.push(Frame {
        pixels: canvas.to_vec(),
        delay_us: if delay_cs == 0 {
            DEFAULT_DELAY_US
        } else {
            u64::from(delay_cs) * 10_000
        },
    });

    match disposal {
        Disposal::Keep => {}
        Disposal::Background => {
            for y in fy..(fy + fh).min(scr.height as usize) {
                for x in fx..(fx + fw).min(sw) {
                    canvas[y * sw + x] = Color::TRANSPARENT;
                }
            }
        }
        Disposal::Previous => canvas.copy_from_slice(saved),
    }

    Ok(next)
}

/// Map an interlaced row index to its position on the screen.
fn deinterlace(row: usize, height: usize) -> usize {
    let p1 = height.div_ceil(8);
    let g2 = if height > 4 {
        (height - 4).div_ceil(8)
    } else {
        0
    };
    let g3 = if height > 2 {
        (height - 2).div_ceil(4)
    } else {
        0
    };
    if row < p1 {
        row * 8
    } else if row < p1 + g2 {
        4 + (row - p1) * 8
    } else if row < p1 + g2 + g3 {
        2 + (row - p1 - g2) * 4
    } else {
        1 + (row - p1 - g2 - g3) * 2
    }
}
