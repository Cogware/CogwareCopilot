// SPDX-License-Identifier: GPL-3.0-only
//! Putting a widget somewhere exact in its parent.
//!
//! Dragging with snapping gets a widget onto a line it can see; this is for
//! when the position has to be exact by construction, such as a centred
//! readout. Geometry only, so it can be tested without a window.

use copilot::{Rect, Size};

/// Where to put a widget inside its parent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placement {
    /// Against the parent's left edge.
    Left,
    /// Centred horizontally.
    CenterX,
    /// Against the parent's right edge.
    Right,
    /// Against the parent's top edge.
    Top,
    /// Centred vertically.
    CenterY,
    /// Against the parent's bottom edge.
    Bottom,
    /// Spanning the parent's full width.
    FillX,
    /// Spanning the parent's full height.
    FillY,
}

/// Place `rect` inside a parent of `parent` size; a size because a child's
/// rect is already parent-relative.
///
/// A widget wider than its parent centres to a negative left edge rather than
/// being clamped, which would turn "centre this" into "put this at the left".
#[must_use]
pub fn place(rect: Rect, parent: Size, how: Placement) -> Rect {
    // In i64 and saturated: a size is a `u32`, and narrowing one to `i32`
    // before the subtraction turns a huge parent into a negative one.
    let gap = |outer: u32, inner: u32, share: i64| {
        ((i64::from(outer) - i64::from(inner)) / share)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    };
    let (mut x, mut y) = (rect.left(), rect.top());
    let (mut nw, mut nh) = (rect.size.w, rect.size.h);

    match how {
        Placement::Left => x = 0,
        Placement::CenterX => x = gap(parent.w, rect.size.w, 2),
        Placement::Right => x = gap(parent.w, rect.size.w, 1),
        Placement::Top => y = 0,
        Placement::CenterY => y = gap(parent.h, rect.size.h, 2),
        Placement::Bottom => y = gap(parent.h, rect.size.h, 1),
        Placement::FillX => {
            x = 0;
            nw = parent.w;
        }
        Placement::FillY => {
            y = 0;
            nh = parent.h;
        }
    }

    Rect::new(x, y, nw, nh)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 40x20 widget loose inside a 100x60 parent.
    const R: Rect = Rect::new(7, 3, 40, 20);
    const P: Size = Size { w: 100, h: 60 };

    #[test]
    fn centring_horizontally_leaves_equal_margins() {
        let out = place(R, P, Placement::CenterX);
        assert_eq!(out.left(), 30);
        assert_eq!(out.left(), P.w as i32 - out.right());
    }

    #[test]
    fn centring_vertically_leaves_equal_margins() {
        let out = place(R, P, Placement::CenterY);
        assert_eq!(out.top(), 20);
        assert_eq!(out.top(), P.h as i32 - out.bottom());
    }

    #[test]
    fn centring_on_one_axis_leaves_the_other_alone() {
        assert_eq!(place(R, P, Placement::CenterX).top(), R.top());
        assert_eq!(place(R, P, Placement::CenterY).left(), R.left());
    }

    #[test]
    fn placing_never_changes_the_size() {
        for how in [
            Placement::Left,
            Placement::CenterX,
            Placement::Right,
            Placement::Top,
            Placement::CenterY,
            Placement::Bottom,
        ] {
            assert_eq!(place(R, P, how).size, R.size, "{how:?} resized it");
        }
    }

    #[test]
    fn the_edges_land_flush() {
        assert_eq!(place(R, P, Placement::Left).left(), 0);
        assert_eq!(place(R, P, Placement::Top).top(), 0);
        assert_eq!(place(R, P, Placement::Right).right(), P.w as i32);
        assert_eq!(place(R, P, Placement::Bottom).bottom(), P.h as i32);
    }

    #[test]
    fn filling_spans_the_parent_and_starts_at_its_edge() {
        let out = place(R, P, Placement::FillX);
        assert_eq!((out.left(), out.size.w), (0, P.w));
        assert_eq!((out.top(), out.size.h), (R.top(), R.size.h), "y changed");
        let out = place(R, P, Placement::FillY);
        assert_eq!((out.top(), out.size.h), (0, P.h));
        assert_eq!((out.left(), out.size.w), (R.left(), R.size.w), "x changed");
    }

    #[test]
    fn centring_is_idempotent() {
        // Applying it twice must not creep, or repeated use walks a widget
        // off the panel one pixel at a time.
        let once = place(R, P, Placement::CenterX);
        assert_eq!(place(once, P, Placement::CenterX), once);
    }

    #[test]
    fn an_odd_margin_favours_the_left_by_one() {
        // 100 - 41 is 59, which cannot split evenly. The rule has to be
        // stated so it is the same every time rather than merely whatever
        // integer division happened to do.
        let odd = Rect::new(0, 0, 41, 20);
        let out = place(odd, P, Placement::CenterX);
        assert_eq!(out.left(), 29);
        assert_eq!(P.w as i32 - out.right(), 30);
    }

    #[test]
    fn a_widget_wider_than_its_parent_centres_to_a_negative_edge() {
        // Not clamped: clamping turns "centre this" into "put this at the
        // left", and the overflow would then be entirely on one side.
        let big = Rect::new(0, 0, 140, 20);
        let out = place(big, P, Placement::CenterX);
        assert_eq!(out.left(), -20);
        assert_eq!(out.right(), 120);
    }

    #[test]
    fn a_parent_with_no_area_does_not_panic() {
        let none = Size { w: 0, h: 0 };
        for how in [
            Placement::Left,
            Placement::CenterX,
            Placement::Right,
            Placement::Top,
            Placement::CenterY,
            Placement::Bottom,
            Placement::FillX,
            Placement::FillY,
        ] {
            let _ = place(R, none, how);
        }
        // Forty wide in nothing at all: twenty hangs off either side.
        assert_eq!(place(R, none, Placement::CenterX).left(), -20);
        assert_eq!(place(R, none, Placement::Right).left(), -40);
        assert_eq!(place(R, none, Placement::FillX).size.w, 0);
    }

    #[test]
    fn an_enormous_parent_does_not_overflow() {
        let huge = Size {
            w: u32::MAX,
            h: u32::MAX,
        };
        // (4294967295 - 40) / 2, which still fits a coordinate.
        assert_eq!(place(R, huge, Placement::CenterX).left(), 2_147_483_627);
        assert!(
            place(R, huge, Placement::Right).left() > 0,
            "the right edge of an enormous parent is not to the left of it"
        );
        let filled = place(R, huge, Placement::FillX);
        assert_eq!((filled.left(), filled.size.w), (0, u32::MAX));
    }
}
