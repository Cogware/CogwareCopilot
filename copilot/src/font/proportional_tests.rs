// SPDX-License-Identifier: GPL-3.0-only
//! Version 3 of the atlas: an advance for each glyph.

use alloc::vec::Vec;

use super::*;

/// A version 3 atlas of `A`, `B` and `C` in a 4x1 cell, advancing 2, 5 and 3
/// with the pen one pixel into the cell; glyph `n` inks its pixel `n`.
fn atlas() -> Vec<u8> {
    let mut bytes = b"CPFN".to_vec();
    bytes.extend_from_slice(&3u16.to_le_bytes());
    bytes.extend_from_slice(&[4, 1, 6, 3]);
    bytes.extend_from_slice(&65u32.to_le_bytes());
    bytes.extend_from_slice(&3u32.to_le_bytes());
    bytes.push(1);
    bytes.extend_from_slice(&[2, 5, 3]);
    bytes.extend_from_slice(&[0xF0, 0x00, 0x0F, 0x00, 0x00, 0xF0]);
    bytes
}

#[test]
fn each_glyph_has_its_own_advance() {
    let bytes = atlas();
    let f = Font::parse(&bytes).unwrap();
    assert_eq!(f.advance, 6, "the default is still the header's");
    assert_eq!(f.origin(), 1);
    assert_eq!(['A', 'B', 'C'].map(|ch| f.advance_of(ch)), [2, 5, 3]);
    assert_eq!(f.advance_of('@'), 6, "below the font");
    assert_eq!(f.advance_of('D'), 6, "above the font");
}

#[test]
fn the_table_does_not_move_the_glyphs() {
    // Read one place early or late and every glyph is its neighbour's.
    let bytes = atlas();
    let f = Font::parse(&bytes).unwrap();
    assert!(f.has_coverage());
    for (n, ch) in ['A', 'B', 'C'].into_iter().enumerate() {
        for x in 0..4 {
            assert_eq!(f.coverage(ch, x, 0), if x as usize == n { 255 } else { 0 });
        }
    }
}

#[test]
fn a_proportional_run_is_as_wide_as_its_advances() {
    let bytes = atlas();
    let f = Font::parse(&bytes).unwrap();
    assert_eq!(f.width_of(""), 0);
    assert_eq!(f.width_of("B"), 5);
    assert_eq!(f.width_of("ABC"), 10);
    assert_eq!(f.width_of("A?"), 8, "a stranger advances by the default");
}

#[test]
fn a_fixed_run_ends_with_its_last_cell() {
    let f = default_font();
    assert_eq!(f.origin(), 0);
    assert_eq!(f.advance_of('1'), f.advance);
    assert_eq!(f.advance_of('\u{2028}'), f.advance);
    assert_eq!(f.width_of(""), 0);
    assert_eq!(f.width_of("8"), 5);
    assert_eq!(f.width_of("888"), 2 * 6 + 5);
}

#[test]
fn a_truncated_proportional_atlas_is_rejected() {
    // Cut inside the header's tail, the table and the glyphs in turn.
    let bytes = atlas();
    for n in [18, 19, 21, bytes.len() - 1] {
        assert_eq!(
            Font::parse(&bytes[..n]).unwrap_err(),
            FontError::Truncated,
            "{n} bytes"
        );
    }
}

#[test]
fn a_wide_cell_is_only_for_a_proportional_atlas() {
    let wide = |version: u16| {
        let mut bytes = b"CPFN".to_vec();
        bytes.extend_from_slice(&version.to_le_bytes());
        bytes.extend_from_slice(&[40, 1, 6, 3]);
        bytes.extend_from_slice(&65u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.resize(bytes.len() + 22, 0);
        bytes
    };
    assert_eq!(Font::parse(&wide(2)).unwrap_err(), FontError::BadHeader);
    assert!(Font::parse(&wide(3)).is_ok());
    let mut bad = wide(3);
    bad[6] = 65;
    assert_eq!(Font::parse(&bad).unwrap_err(), FontError::BadHeader);
}

#[test]
fn a_pen_outside_the_cell_is_rejected() {
    let mut bytes = atlas();
    bytes[18] = 5;
    assert_eq!(Font::parse(&bytes).unwrap_err(), FontError::BadHeader);
}
