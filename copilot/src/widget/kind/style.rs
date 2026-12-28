// SPDX-License-Identifier: GPL-3.0-only
//! The small choices a [`Kind`](super::Kind) is configured with: alignment,
//! colour bands, which cells light, and which side of a widget a binding
//! lands on.

use crate::Color;

/// Where a label's text sits in its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// Against the left edge.
    #[default]
    Left,
    /// Centred between the edges.
    Center,
    /// Against the right edge.
    Right,
}

/// Where a label's text sits between the top and bottom of its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VAlign {
    /// Against the top edge.
    #[default]
    Top,
    /// Centred between the edges.
    Middle,
    /// Against the bottom edge.
    Bottom,
}

/// A band of a gauge's scale, and the colour a reading takes inside it.
///
/// A list rather than two thresholds, because an oil pressure gauge is
/// dangerous low and dangerous again high. A band colours the reading; the
/// cells of a bank that are not lit keep the bank's track unless the band
/// names an unlit colour of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    /// Where the band starts, as a fraction of the scale.
    pub at: f32,
    /// The colour a reading takes from here up to wherever the next begins.
    pub color: Color,
    /// The colour the marker takes inside this band, or `None` for the
    /// band's own, in which the marker cannot be told from the band.
    pub cursor: Option<Color>,
    /// The colour a cell of a bank is inside this band while it is not lit,
    /// or `None` for the bank's own track.
    pub track: Option<Color>,
}

impl Zone {
    /// What a cell that is not lit looks like at `frac` of the scale: the
    /// unlit colour of the band it is in, or else `track`.
    #[must_use]
    pub fn unlit(zones: &[Zone], frac: f32, track: Color) -> Color {
        Self::pick(zones, frac)
            .and_then(|z| z.track)
            .unwrap_or(track)
    }

    /// The band `frac` falls in, or `None` below the first one.
    ///
    /// `zones` must be in ascending order, as the builder holds them.
    #[must_use]
    pub fn pick(zones: &[Zone], frac: f32) -> Option<Zone> {
        zones.iter().take_while(|z| frac >= z.at).last().copied()
    }

    /// What the marker looks like inside this band.
    #[must_use]
    pub const fn mark(self) -> Color {
        match self.cursor {
            Some(c) => c,
            None => self.color,
        }
    }
}

/// A second colour on every Nth cell of a bank, the way a printed scale
/// picks out its graduations.
///
/// Fixed to the cells rather than to the reading, like a band, so a mark
/// stays where it is as the gauge fills past it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Accent {
    /// The colour a marked cell lights in.
    pub color: Color,
    /// The colour a marked cell is while unlit, or `None` for the bank's own
    /// track. The lit colour here makes a mark that never goes out.
    pub track: Option<Color>,
    /// Every how many cells one is marked. Never zero.
    pub every: u32,
    /// The first marked cell, counting from 0 at the origin end.
    pub from: u32,
}

impl Accent {
    /// Whether cell `i` is one of the marked ones.
    #[must_use]
    pub fn marks(self, i: u32) -> bool {
        i >= self.from && (i - self.from).is_multiple_of(self.every.max(1))
    }

    /// What `accent` makes of cell `i`'s colour, lit or not: its own for a
    /// marked cell, and `otherwise` for the rest and for a bank without one.
    #[must_use]
    pub fn paint(accent: Option<Self>, i: u32, lit: bool, otherwise: Color) -> Color {
        match accent {
            Some(a) if a.marks(i) && lit => a.color,
            Some(a) if a.marks(i) => a.track.unwrap_or(otherwise),
            _ => otherwise,
        }
    }
}

/// Which end of a [`Kind::Chart`](super::Kind::Chart) the newest sample is
/// at, with the older ones running away from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Newest {
    /// The newest sample is at the right edge and the history runs left.
    #[default]
    Right,
    /// The newest sample is at the left edge and the history runs right.
    Left,
}

impl Newest {
    /// Parse the name a scene file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "right" => Some(Self::Right),
            "left" => Some(Self::Left),
            _ => None,
        }
    }

    /// The name a scene file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
        }
    }
}

/// Which cells of a [`Kind::SegBar`](super::Kind::SegBar) or segments of a
/// [`Kind::Arc`](super::Kind::Arc) the reading lights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lights {
    /// The cells up to the reading, and none past it.
    #[default]
    Bar,
    /// Every cell, with the reading only saying which one is marked. This
    /// leaves the second axis free to read across the whole bank.
    All,
    /// Only the cell at the reading.
    One,
}

impl Lights {
    /// Parse the name a scene file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "bar" => Some(Self::Bar),
            "all" => Some(Self::All),
            "one" => Some(Self::One),
            _ => None,
        }
    }

    /// The name a scene file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::All => "all",
            Self::One => "one",
        }
    }
}

/// How much of its cell a [`Kind::SegBar`](super::Kind::SegBar) cell paints
/// unlit: the cells past the reading, and the part of a lit cell above where
/// its `height` stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrackShape {
    /// Exactly what the cell would be if it were lit, `profile` and `height`
    /// both, so a lit cell has no remainder to draw.
    #[default]
    Lit,
    /// The whole envelope `profile` cuts, whatever `height` says, so the
    /// curve the lit cells are climbing still shows.
    Envelope,
    /// The whole cell, ignoring both `profile` and `height`: a row of empty
    /// boxes that fill up.
    Box,
}

impl TrackShape {
    /// Parse the name a scene file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "lit" => Some(Self::Lit),
            "envelope" => Some(Self::Envelope),
            "box" => Some(Self::Box),
            _ => None,
        }
    }

    /// The name a scene file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lit => "lit",
            Self::Envelope => "envelope",
            Self::Box => "box",
        }
    }
}

/// Which side of a widget a bound gauge lands on.
///
/// The widget's kind decides which of these it accepts, so a binding cannot
/// ask a bar for text or a label for a fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindTarget {
    /// A 0.0..=1.0 fraction: a bar's fill, a needle's position, a lamp's level.
    Reading,
    /// A string: a label or a seven-segment readout.
    Text,
    /// A [`Kind::SegBar`](super::Kind::SegBar)'s second axis: how tall its
    /// lit cells stand.
    Height,
    /// Whether the widget is on the screen at all: a fraction at or past
    /// halfway shows it.
    ///
    /// The only target every kind accepts, and the one a tell-tale wants,
    /// since a warning lamp is usually an image that appears.
    Visible,
    /// Which of its two colours a piece of print shows: a fraction at or
    /// past halfway lights it.
    Lit,
}

impl BindTarget {
    /// The name a scene file's `bind.property` uses.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Reading => "value",
            Self::Text => "text",
            Self::Height => "height",
            Self::Visible => "visible",
            Self::Lit => "lit",
        }
    }

    /// Parse that name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "value" => Some(Self::Reading),
            "text" => Some(Self::Text),
            "height" => Some(Self::Height),
            "visible" => Some(Self::Visible),
            "lit" => Some(Self::Lit),
            _ => None,
        }
    }
}

/// What a [`Kind::Needle`](super::Kind::Needle) is drawn as.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NeedleShape {
    /// A stroke of one width with round ends.
    #[default]
    Bar,
    /// A blade narrowing from its width at the pivot end to `tip` at the far
    /// one.
    Taper,
    /// The outline the scene lists in `points`.
    Points,
    /// A picture from the scene's image table, turned about the pivot.
    Image,
}

impl NeedleShape {
    /// Parse the name a scene file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "bar" => Some(Self::Bar),
            "taper" => Some(Self::Taper),
            "points" => Some(Self::Points),
            "image" => Some(Self::Image),
            _ => None,
        }
    }

    /// The name a scene file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Taper => "taper",
            Self::Points => "points",
            Self::Image => "image",
        }
    }
}

/// The unlit colour of a lamp that names a `glow` and no `off`: `color`
/// scaled towards black by `glow`.
///
/// The alpha is left alone, because a surface fill overwrites rather than
/// blends: a dimmed lamp has to be a darker colour, not a more transparent one.
#[must_use]
pub fn unlit(color: Color, glow: f32) -> Color {
    let f = if glow.is_nan() {
        0.0
    } else {
        glow.clamp(0.0, 1.0)
    };
    // No glow at all means invisible when off, not black: scaling to zero
    // would paint a lamp-shaped hole.
    if f <= 0.0 {
        return Color::TRANSPARENT;
    }
    let scale = |v: u8| (f32::from(v) * f) as u8;
    Color::rgba(scale(color.r), scale(color.g), scale(color.b), color.a)
}
