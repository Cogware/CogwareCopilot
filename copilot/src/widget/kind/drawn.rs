// SPDX-License-Identifier: GPL-3.0-only
//! What a line, a filled shape and a ruled grid are drawn with beyond one
//! colour and one thickness.

use crate::Color;

/// How a line runs through its points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pen {
    /// How long each dash is, in pixels. 0 for an unbroken line.
    pub dash: u32,
    /// Pixels left clear between dashes. 0 leaves the line unbroken.
    pub gap: u32,
    /// Whether the line curves through its points rather than turning at
    /// them.
    pub smooth: bool,
}

/// A line round a filled shape, centred on its edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rim {
    /// Its colour, or `None` for a shape with no line round it.
    pub color: Option<Color>,
    /// How thick it is, in pixels.
    pub width: u32,
}

/// The heavier lines of a ruled grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Major {
    /// Every how many lines one is heavy, counted from the first. 0 for
    /// none.
    pub every: u32,
    /// How thick a heavy line is, in pixels.
    pub width: u32,
    /// Its colour.
    pub color: Color,
}
