// SPDX-License-Identifier: GPL-3.0-only
//! Tests for where a leaning widget's pixels land.

use super::*;

#[test]
fn a_part_slides_no_further_than_its_own_rows() {
    let at = Rect::new(100, 50, 300, 100);
    for degrees in [-45, -17, -1, 1, 12, 17, 45] {
        let slant = Slant::of(at, degrees).expect("room to lean");
        assert_eq!(slant.upright.left(), at.left());
        assert!(slant.upright.size.w < at.size.w);
        // The whole of it, slid, is the box it was given and no more than
        // the pixel a part pixel spills into.
        let all = slant.slid(slant.upright);
        assert!(all.left() >= at.left() && all.right() <= at.right() + 1);
        assert!(all.right() >= at.right() - 1, "{degrees}: {all:?}");
        // One row of one cell lands on that row, slid as the row is.
        for y in [50, 77, 149] {
            let cell = Rect::new(140, y, 20, 1);
            let whole = slant.slide(y) >> FRAC;
            let slid = slant.slid(cell);
            assert_eq!((slid.top(), slid.size.h), (y, 1));
            assert_eq!((slid.left(), slid.right()), (140 + whole, 160 + whole + 1));
        }
    }
}

#[test]
fn no_lean_and_no_room_are_no_slant() {
    assert_eq!(Slant::of(Rect::new(0, 0, 100, 40), 0), None);
    assert_eq!(Slant::of(Rect::new(0, 0, 10, 40), 45), None);
    let empty = Rect::new(5, 5, 0, 0);
    let slant = Slant::of(Rect::new(0, 0, 100, 40), 10).expect("room to lean");
    assert_eq!(slant.slid(empty), empty);
}
