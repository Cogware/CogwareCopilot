// SPDX-License-Identifier: GPL-3.0-only
//! Pulling a dragged widget onto the lines its neighbours already sit on.
//!
//! Geometry only, like [`crate::handle`]: no egui, no mouse, no scene text.
//! It adjusts the drag offset rather than the resulting rectangle, so that
//! [`crate::handle::resize`] stays the one place that knows which edge a
//! given handle moves.

use copilot::Rect;

use crate::handle::Handle;

/// The lines a drag snapped to, for drawing guides.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Guides {
    /// The vertical line snapped to, or `None` when nothing was close enough.
    pub x: Option<i32>,
    /// The horizontal line snapped to, or `None` when nothing was close enough.
    pub y: Option<i32>,
}

/// The near edge, centre and far edge of a span from `lo` to `hi`.
fn lines(lo: i32, hi: i32, len: u32) -> [i32; 3] {
    [lo, lo.saturating_add(len as i32 / 2), hi]
}

/// The smallest adjustment within `tol` that puts one of `moving` on one of
/// the `targets` lines, with the line it lands on.
///
/// The first candidate found wins a tie, so the order of `moving` decides
/// between two equally near lines.
fn nearest(
    moving: &[i32],
    targets: impl Iterator<Item = [i32; 3]>,
    tol: i32,
) -> Option<(i32, i32)> {
    let mut best = None;
    let mut best_abs = tol.saturating_add(1);
    for target in targets {
        for &m in moving {
            for line in target {
                let adj = line.saturating_sub(m);
                let abs = adj.saturating_abs();
                if abs <= tol && abs < best_abs {
                    best_abs = abs;
                    best = Some((adj, line));
                }
            }
        }
    }
    best
}

/// Adjust a drag offset so an edge the handle moves lands on a target line
/// no more than `tol` away, returning the offset and the lines used.
///
/// A body drag offers both edges and the centre; a resize offers only the
/// edges that handle moves.
pub fn snap_delta(
    start: Rect,
    handle: Handle,
    dx: i32,
    dy: i32,
    targets: &[Rect],
    tol: i32,
) -> (i32, i32, Guides) {
    if tol <= 0 || targets.is_empty() {
        return (dx, dy, Guides::default());
    }

    let xs = lines(start.left(), start.right(), start.size.w).map(|l| l.saturating_add(dx));
    let ys = lines(start.top(), start.bottom(), start.size.h).map(|l| l.saturating_add(dy));
    let x_moving: &[i32] = match handle {
        Handle::Body => &xs,
        Handle::Left | Handle::TopLeft | Handle::BottomLeft => &xs[..1],
        Handle::Right | Handle::TopRight | Handle::BottomRight => &xs[2..],
        Handle::Top | Handle::Bottom => &[],
    };
    let y_moving: &[i32] = match handle {
        Handle::Body => &ys,
        Handle::Top | Handle::TopLeft | Handle::TopRight => &ys[..1],
        Handle::Bottom | Handle::BottomLeft | Handle::BottomRight => &ys[2..],
        Handle::Left | Handle::Right => &[],
    };

    let x = nearest(
        x_moving,
        targets.iter().map(|t| lines(t.left(), t.right(), t.size.w)),
        tol,
    );
    let y = nearest(
        y_moving,
        targets.iter().map(|t| lines(t.top(), t.bottom(), t.size.h)),
        tol,
    );
    (
        dx.saturating_add(x.map_or(0, |(adj, _)| adj)),
        dy.saturating_add(y.map_or(0, |(adj, _)| adj)),
        Guides {
            x: x.map(|(_, line)| line),
            y: y.map(|(_, line)| line),
        },
    )
}

/// Pull a drag onto a grid of `step` pixels, on the axes `already` has not
/// settled.
///
/// The neighbour snap goes first and wins: lining a widget up with another
/// is the more specific request, and the grid would undo it.
#[must_use]
pub fn snap_to_grid(
    start: Rect,
    handle: Handle,
    dx: i32,
    dy: i32,
    step: i32,
    already: Guides,
) -> (i32, i32) {
    if step <= 1 {
        return (dx, dy);
    }

    // The edge a grid should align is the one the hand is moving. A body drag
    // has no single edge, so its top-left is used: it is the corner a person
    // reads a widget's position from, and the one the inspector shows.
    let (mx, my) = match handle {
        Handle::Body | Handle::TopLeft | Handle::Top | Handle::Left => (start.left(), start.top()),
        Handle::TopRight | Handle::Right => (start.right(), start.top()),
        Handle::BottomLeft | Handle::Bottom => (start.left(), start.bottom()),
        Handle::BottomRight => (start.right(), start.bottom()),
    };

    let pull = |m: i32, d: i32| -> i32 {
        let at = m.saturating_add(d);
        // Rounded to the nearest line rather than floored, or every drag would
        // drift towards the origin by up to a step. Euclidean, so a negative
        // coordinate rounds the same way a positive one does.
        let down = at.div_euclid(step).saturating_mul(step);
        let landed = if at.rem_euclid(step) >= step / 2 {
            down.saturating_add(step)
        } else {
            down
        };
        d.saturating_add(landed.saturating_sub(at))
    };

    let out_x = if already.x.is_some() || matches!(handle, Handle::Top | Handle::Bottom) {
        dx
    } else {
        pull(mx, dx)
    };
    let out_y = if already.y.is_some() || matches!(handle, Handle::Left | Handle::Right) {
        dy
    } else {
        pull(my, dy)
    };
    (out_x, out_y)
}

#[cfg(test)]
mod tests;
