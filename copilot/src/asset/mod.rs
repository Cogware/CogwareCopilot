// SPDX-License-Identifier: GPL-3.0-only
//! Decoding the images a scene refers to.
//!
//! Every decoder here takes a `&[u8]` the caller has already fetched. The core
//! crate cannot open a path, so "load this background" is always
//! two steps: the host reads the bytes, this module turns them into pixels.

pub mod gif;
pub mod qoi;
pub mod table;

pub use table::{AnimTable, Image, ImageTable, Scene};

/// Largest image a decoder will attempt, in pixels.
///
/// `checked_mul` alone is not enough: `u32::MAX * u32::MAX` fits a 64-bit
/// `usize`, and the allocation a malformed header asks for then aborts.
const MAX_PIXELS: usize = 1 << 28;
