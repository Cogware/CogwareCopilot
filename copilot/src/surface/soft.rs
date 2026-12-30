// SPDX-License-Identifier: GPL-3.0-only
//! A light with no edges of its own, given as a picture smaller than what it
//! covers.
//!
//! A haze or a pool of light changes so slowly from pixel to pixel that a
//! cell every few of them says all there is to say. Hardware that can sample
//! between the cells of a texture draws one as a single quad; the renderer
//! works out every pixel of it otherwise.

use crate::Rect;

/// One cell of a [`Soft`]: red, green, blue and alpha, each already
/// multiplied by the alpha.
pub type Cell = [u8; 4];

/// A soft light to be blended over a surface.
///
/// The colour of a pixel is taken from between the centres of the four cells
/// round its own centre, and it is laid over what is there: a cell's colour
/// is added to what its alpha leaves of the pixel under it.
#[non_exhaustive]
pub struct Soft<'a> {
    /// Where on the surface the top left corner of cell (0, 0) lies.
    pub origin: (i32, i32),
    /// How many pixels a cell is across and down, never zero.
    pub scale: u32,
    /// The pixels to paint, already clipped to the surface.
    pub area: Rect,
    /// Writes the cells of a row, the first argument, from a column, the
    /// second. Every cell can be asked for: one past the picture is clear.
    pub row: &'a dyn Fn(i32, i32, &mut [Cell]),
}

impl<'a> Soft<'a> {
    /// The light whose cells `row` writes, lying from `origin` with `scale`
    /// pixels to a cell, to be painted within `area`.
    pub fn new(
        origin: (i32, i32),
        scale: u32,
        area: Rect,
        row: &'a dyn Fn(i32, i32, &mut [Cell]),
    ) -> Self {
        Self {
            origin,
            scale: scale.max(1),
            area,
            row,
        }
    }

    /// The cells a pixel of the area is taken from: the first column and
    /// row, and how many of each.
    #[must_use]
    pub fn cells(&self) -> (i32, i32, u32, u32) {
        let scale = i64::from(self.scale);
        // The cell whose centre is at or before the centre of a pixel, in
        // half pixels.
        let before = |pixel: i32, origin: i32| {
            let centre = 2 * (i64::from(pixel) - i64::from(origin)) + 1;
            (centre - scale).div_euclid(2 * scale) as i32
        };
        let (left, top) = (
            before(self.area.left(), self.origin.0),
            before(self.area.top(), self.origin.1),
        );
        // One more than the cell the last pixel starts from.
        let right = before(self.area.right() - 1, self.origin.0) + 2;
        let bottom = before(self.area.bottom() - 1, self.origin.1) + 2;
        (left, top, (right - left) as u32, (bottom - top) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(origin: (i32, i32), scale: u32, area: Rect) -> (i32, i32, u32, u32) {
        Soft::new(origin, scale, area, &|_, _, _| {}).cells()
    }

    #[test]
    fn a_picture_with_a_cell_to_the_pixel_is_asked_for_those_and_one_more() {
        let area = Rect::new(12, 25, 8, 3);
        assert_eq!(cells((10, 20), 1, area), (2, 5, 9, 4));
    }

    #[test]
    fn a_pixel_before_the_first_centre_is_taken_from_the_clear_cell_before_it() {
        // Cells of four: the first centre is two pixels in.
        assert_eq!(cells((0, 0), 4, Rect::new(0, 0, 1, 1)), (-1, -1, 2, 2));
        assert_eq!(cells((0, 0), 4, Rect::new(2, 2, 1, 1)), (0, 0, 2, 2));
        assert_eq!(cells((0, 0), 4, Rect::new(0, 0, 8, 8)), (-1, -1, 4, 4));
    }

    #[test]
    fn cells_are_counted_the_same_way_before_the_origin() {
        assert_eq!(cells((40, 40), 4, Rect::new(30, 38, 4, 4)).0, -3);
    }
}
