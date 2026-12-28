// SPDX-License-Identifier: GPL-3.0-only
//! The outline of a filled piece: its points, and what is done at each
//! corner.

use alloc::vec::Vec;

/// What is done to one corner of an outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Corner {
    /// Left as the two edges meet.
    #[default]
    Sharp,
    /// Rounded with an arc of this radius, in pixels.
    Fillet(u32),
    /// Cut straight across, this many pixels back along each edge.
    Chamfer(u32),
}

/// A closed outline and its corners.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Outline {
    /// The corners of the piece, each `(x, y)` in 0.0..=1.0 from the box's
    /// top-left. Fewer than three is the whole box.
    pub points: Vec<(f32, f32)>,
    /// The fillet every corner gets unless `corners` says otherwise, in
    /// pixels. 0 leaves them sharp.
    pub radius: u32,
    /// One entry a corner, in the order of `points`, or of the box's corners
    /// clockwise from its top-left. A corner past the end takes `radius`.
    pub corners: Vec<Corner>,
    /// Whether the outline curves through its points, whatever their
    /// corners say. The box itself does not.
    pub smooth: bool,
}

/// Join several closed outlines into one path that fills, by the even-odd
/// rule, as all of them drawn together would.
///
/// Each is walked and closed, then left for the next along a line that is
/// walked back again at the end, so the joins enclose nothing. Outline `i`
/// of `parts` is found again at the sum of the lengths before it, plus one
/// for each of them.
#[must_use]
pub fn joined(parts: &[Vec<(f32, f32)>]) -> Vec<(f32, f32)> {
    let mut path = Vec::with_capacity(parts.iter().map(|p| p.len() + 2).sum());
    for part in parts {
        path.extend_from_slice(part);
        path.extend(part.first());
    }
    // Back the way it came, short of the first outline: the path's own
    // closing edge is the last step home.
    if let Some((_, rest)) = parts.split_first() {
        let back = rest.iter().rev().skip(1);
        path.extend(back.filter_map(|part| part.first()));
    }
    path
}

impl Outline {
    /// The whole box, every corner filleted to `radius`.
    #[must_use]
    pub const fn boxed(radius: u32) -> Self {
        Outline {
            points: Vec::new(),
            radius,
            corners: Vec::new(),
            smooth: false,
        }
    }

    /// Whether the outline is the box itself, having no points of its own.
    #[must_use]
    pub fn is_box(&self) -> bool {
        self.points.len() < 3
    }

    /// How many corners the outline has.
    #[must_use]
    pub fn len(&self) -> usize {
        if self.is_box() { 4 } else { self.points.len() }
    }

    /// Whether the outline has no corners, which it never has: a box has
    /// four.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        false
    }

    /// What is done at corner `i`.
    #[must_use]
    pub fn corner(&self, i: usize) -> Corner {
        match self.corners.get(i) {
            Some(corner) => *corner,
            None if self.radius > 0 => Corner::Fillet(self.radius),
            None => Corner::Sharp,
        }
    }

    /// Whether any corner is anything but sharp.
    #[must_use]
    pub fn is_cut(&self) -> bool {
        self.smooth || (0..self.len()).any(|i| self.corner(i) != Corner::Sharp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outlines_are_joined_by_lines_walked_both_ways() {
        let a = alloc::vec![(0.0, 0.0), (0.4, 0.0), (0.2, 0.4)];
        let b = alloc::vec![(0.6, 0.0), (1.0, 0.0), (0.8, 0.4)];
        let c = alloc::vec![(0.3, 0.6), (0.7, 0.6), (0.5, 1.0)];
        let path = joined(&[a.clone(), b.clone(), c.clone()]);
        assert_eq!(&path[..3], &a[..]);
        assert_eq!(path[3], a[0], "the first is closed before it is left");
        assert_eq!(&path[4..7], &b[..]);
        assert_eq!(&path[8..11], &c[..]);
        // Home by way of the second outline's start; the closing edge
        // does the rest.
        assert_eq!(&path[11..], &[c[0], b[0]]);
        // Every edge between two outlines is there once each way.
        let edges: Vec<_> = (0..path.len())
            .map(|i| (path[i], path[(i + 1) % path.len()]))
            .collect();
        for (from, to) in [(a[0], b[0]), (b[0], c[0])] {
            assert!(edges.contains(&(from, to)) && edges.contains(&(to, from)));
        }
        assert_eq!(joined(core::slice::from_ref(&a)), [a[0], a[1], a[2], a[0]]);
        assert!(joined(&[]).is_empty());
    }

    #[test]
    fn a_corner_with_no_entry_of_its_own_takes_the_radius() {
        let o = Outline {
            points: Vec::new(),
            radius: 8,
            corners: alloc::vec![Corner::Chamfer(5), Corner::Sharp],
            smooth: false,
        };
        assert_eq!(o.len(), 4);
        assert_eq!(o.corner(0), Corner::Chamfer(5));
        assert_eq!(o.corner(1), Corner::Sharp);
        assert_eq!(o.corner(3), Corner::Fillet(8));
        assert!(o.is_cut());
        assert!(!Outline::boxed(0).is_cut());
    }
}
