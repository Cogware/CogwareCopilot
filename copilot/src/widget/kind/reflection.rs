// SPDX-License-Identifier: GPL-3.0-only
//! A shiny surface: which way it throws back what is beside it, and where
//! each pixel of that comes from.

use alloc::string::String;

use crate::widget::NodeId;
use crate::{Color, Rect};

/// The furthest a reflection is softened, in pixels.
pub const MAX_BLUR: u32 = 32;

/// How a surface throws an image back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// Turned over at the edge it meets, as in a glossy shelf.
    #[default]
    Mirror,
    /// The same way up and moved, as the second image in thick glass is.
    Double,
}

impl Style {
    /// The style a scene names, or `None` for a name that is not one.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "mirror" => Self::Mirror,
            "double" => Self::Double,
            _ => return None,
        })
    }

    /// The name a scene gives this style.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Mirror => "mirror",
            Self::Double => "double",
        }
    }
}

/// Which edge of the surface the image comes in at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// What is above, as a shelf under a cluster has.
    #[default]
    Above,
    /// What is below, as a hood over one has.
    Below,
    /// What is to the left.
    Left,
    /// What is to the right.
    Right,
}

impl Side {
    /// The side a scene names, or `None` for a name that is not one.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "above" => Self::Above,
            "below" => Self::Below,
            "left" => Self::Left,
            "right" => Self::Right,
            _ => return None,
        })
    }

    /// The name a scene gives this side.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Above => "above",
            Self::Below => "below",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// How a `reflection` looks and what it is of.
#[derive(Clone, Debug, PartialEq)]
pub struct Reflection {
    /// How the image is thrown back.
    pub style: Style,
    /// The edge it comes in at, which is also the edge it is brightest at.
    pub side: Side,
    /// How far the image is moved, across and down, in pixels.
    pub offset: (i32, i32),
    /// How much of the light comes back, 0.0..=1.0.
    pub strength: f32,
    /// How much of that is gone by the far edge, 0.0..=1.0.
    pub fade: f32,
    /// How far the image is softened, in pixels, up to [`MAX_BLUR`].
    pub blur: u32,
    /// What the light is coloured by on the way.
    pub tint: Color,
    /// The one widget reflected, by name, or `None` for all there is.
    pub of: Option<String>,
    /// That widget, once the scene is built.
    pub source: Option<NodeId>,
}

/// What `lo..hi` along one axis goes to, turned over about the line before
/// pixel `axis` when there is one and then moved by `by`.
fn thrown(lo: i32, hi: i32, axis: Option<i32>, by: i32) -> (i32, i32) {
    match axis {
        Some(a) => {
            let line = a.saturating_mul(2).saturating_add(by);
            (line.saturating_sub(hi), line.saturating_sub(lo))
        }
        None => (lo.saturating_add(by), hi.saturating_add(by)),
    }
}

impl Reflection {
    /// The lines the image is turned over about for a surface at `at`,
    /// across and down.
    pub(crate) fn axes(&self, at: Rect) -> (Option<i32>, Option<i32>) {
        match (self.style, self.side) {
            (Style::Double, _) => (None, None),
            (Style::Mirror, Side::Above) => (None, Some(at.top())),
            (Style::Mirror, Side::Below) => (None, Some(at.bottom())),
            (Style::Mirror, Side::Left) => (Some(at.left()), None),
            (Style::Mirror, Side::Right) => (Some(at.right()), None),
        }
    }

    /// The part of the screen a surface at `at` throws back.
    #[must_use]
    pub fn sees(&self, at: Rect) -> Rect {
        let (across, down) = self.axes(at);
        // Turning over is its own opposite; a move is undone by the other way.
        let back = |axis: Option<i32>, by: i32| if axis.is_some() { by } else { -by };
        self.throw(
            at,
            at,
            (back(across, self.offset.0), back(down, self.offset.1)),
        )
    }

    /// Where `part` of the screen shows in a surface at `at`, softening
    /// included, and whether or not that is inside it.
    pub(crate) fn shows(&self, at: Rect, part: Rect) -> Rect {
        self.throw(at, part, self.offset)
            .inset(-(self.blur.min(MAX_BLUR) as i32))
    }

    fn throw(&self, at: Rect, part: Rect, by: (i32, i32)) -> Rect {
        let (across, down) = self.axes(at);
        let (left, _) = thrown(part.left(), part.right(), across, by.0);
        let (top, _) = thrown(part.top(), part.bottom(), down, by.1);
        Rect::new(left, top, part.size.w, part.size.h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(style: Style, side: Side, offset: (i32, i32)) -> Reflection {
        Reflection {
            style,
            side,
            offset,
            strength: 1.0,
            fade: 0.0,
            blur: 0,
            tint: Color::WHITE,
            of: None,
            source: None,
        }
    }

    #[test]
    fn a_surface_sees_what_is_beside_it_and_shows_it_where_it_came_from() {
        let at = Rect::new(100, 200, 60, 30);
        for (style, side, offset, sees) in [
            (
                Style::Mirror,
                Side::Above,
                (0, 0),
                Rect::new(100, 170, 60, 30),
            ),
            (
                Style::Mirror,
                Side::Below,
                (0, 0),
                Rect::new(100, 230, 60, 30),
            ),
            (
                Style::Mirror,
                Side::Left,
                (0, 0),
                Rect::new(40, 200, 60, 30),
            ),
            (
                Style::Mirror,
                Side::Right,
                (0, 0),
                Rect::new(160, 200, 60, 30),
            ),
            // Moved five down the shelf, whose first five rows then see past
            // the edge.
            (
                Style::Mirror,
                Side::Above,
                (3, 5),
                Rect::new(97, 175, 60, 30),
            ),
            (
                Style::Double,
                Side::Above,
                (-4, 9),
                Rect::new(104, 191, 60, 30),
            ),
        ] {
            let look = look(style, side, offset);
            assert_eq!(look.sees(at), sees, "{style:?} {side:?}");
            assert_eq!(look.shows(at, sees), at, "{style:?} {side:?} back");
        }
        // The row against the edge lands against the edge.
        let shelf = look(Style::Mirror, Side::Above, (0, 0));
        let touching = Rect::new(110, 199, 5, 1);
        assert_eq!(shelf.shows(at, touching), Rect::new(110, 200, 5, 1));
    }

    #[test]
    fn a_scene_name_reads_back_as_itself() {
        for style in [Style::Mirror, Style::Double] {
            assert_eq!(Style::parse(style.name()), Some(style));
        }
        for side in [Side::Above, Side::Below, Side::Left, Side::Right] {
            assert_eq!(Side::parse(side.name()), Some(side));
        }
        assert!(Style::parse("glass").is_none() && Side::parse("up").is_none());
    }
}
