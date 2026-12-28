// SPDX-License-Identifier: GPL-3.0-only
//! Fixtures shared by the drawing tests.

use crate::{MemorySurface, PixelFormat, Size};

pub fn surf(w: u32, h: u32) -> MemorySurface {
    MemorySurface::new(Size { w, h }, PixelFormat::Bgrx8888)
}

pub fn is_set(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    s.pixels()[o..o + 4] != [0, 0, 0, 0]
}
