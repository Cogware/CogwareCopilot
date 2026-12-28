// SPDX-License-Identifier: GPL-3.0-only
//! Hand-built streams: the smallest valid GIF, and headers that lie about size.

use super::*;

/// A header and logical screen of `w` x `h` with a red and blue global table.
fn screen_of(w: u16, h: u16) -> Vec<u8> {
    let mut v = b"GIF89a".to_vec();
    v.extend_from_slice(&w.to_le_bytes());
    v.extend_from_slice(&h.to_le_bytes());
    // A two-entry global colour table, background 0, no aspect ratio.
    v.extend_from_slice(&[0x80, 0, 0]);
    v.extend_from_slice(&[255, 0, 0, 0, 0, 255]);
    v
}

/// An image descriptor at the origin, `w` x `h`, followed by LZW `data`.
fn image_of(w: u16, h: u16, data: &[u8]) -> Vec<u8> {
    let mut v = alloc::vec![0x2c, 0, 0, 0, 0];
    v.extend_from_slice(&w.to_le_bytes());
    v.extend_from_slice(&h.to_le_bytes());
    // No local table, not interlaced; a minimum code size of two.
    v.extend_from_slice(&[0, 2]);
    if !data.is_empty() {
        v.push(data.len() as u8);
        v.extend_from_slice(data);
    }
    v.push(0);
    v
}

/// Clear, index 1, end: three 3-bit codes packed least-significant bit first.
const ONE_BLUE_PIXEL: [u8; 2] = [0x4c, 0x01];

#[test]
fn the_smallest_gif_decodes_to_its_one_pixel() {
    let mut gif = screen_of(1, 1);
    gif.extend(image_of(1, 1, &ONE_BLUE_PIXEL));
    gif.push(0x3b);
    let a = decode(&gif).expect("decode");
    assert_eq!((a.width, a.height, a.frames.len()), (1, 1, 1));
    assert_eq!(a.frames[0].pixels, [Color::rgb(0, 0, 255)]);
    assert_eq!(a.frames[0].delay_us, DEFAULT_DELAY_US, "no delay was given");
}

#[test]
fn a_screen_too_large_to_allocate_is_refused() {
    // Thirteen bytes must not be able to ask for a seventeen-gigabyte canvas.
    let mut gif = screen_of(u16::MAX, u16::MAX);
    gif.push(0x3b);
    assert_eq!(decode(&gif).unwrap_err(), GifError::BadHeader);
}

#[test]
fn a_frame_too_large_to_allocate_is_refused() {
    // The frame's own size is what the LZW output is allocated from, and it
    // need not fit the screen it is clipped to.
    let mut gif = screen_of(1, 1);
    gif.extend(image_of(u16::MAX, u16::MAX, &ONE_BLUE_PIXEL));
    gif.push(0x3b);
    assert_eq!(decode(&gif).unwrap_err(), GifError::BadHeader);
}

#[test]
fn a_gif_with_no_image_is_refused() {
    let mut gif = screen_of(1, 1);
    gif.push(0x3b);
    assert_eq!(decode(&gif).unwrap_err(), GifError::UnexpectedEnd);
}

#[test]
fn interlaced_rows_land_in_their_four_passes() {
    let rows: Vec<usize> = (0..8).map(|row| deinterlace(row, 8)).collect();
    assert_eq!(rows, [0, 4, 2, 6, 1, 3, 5, 7]);
}

#[test]
fn deinterlacing_visits_every_row_once_at_any_height() {
    for height in 1..=20 {
        let mut rows: Vec<usize> = (0..height).map(|row| deinterlace(row, height)).collect();
        rows.sort_unstable();
        assert!(rows.into_iter().eq(0..height), "height {height}");
    }
}

#[test]
fn lzw_refuses_a_code_size_no_palette_can_use() {
    for size in [0, 1, 9, 255] {
        assert_eq!(lzw::decode(size, &[], 1), Err(GifError::BadHeader));
    }
}

#[test]
fn lzw_refuses_a_code_the_dictionary_cannot_explain() {
    // Clear, then code 7 with nothing before it to build an entry from.
    assert_eq!(lzw::decode(2, &[0x3c], 4), Err(GifError::Corrupt));
}

#[test]
fn lzw_pads_a_stream_that_stops_early() {
    assert_eq!(lzw::decode(2, &[], 3), Ok(alloc::vec![0, 0, 0]));
    assert_eq!(lzw::decode(2, &ONE_BLUE_PIXEL, 3), Ok(alloc::vec![1, 0, 0]));
}
