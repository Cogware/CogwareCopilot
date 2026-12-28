// SPDX-License-Identifier: GPL-3.0-only
//! Reading and replacing what a kind shows: its reading, text, page and
//! second axis, and which of them a binding may aim at.

use super::{BindTarget, Kind};
use crate::Color;

impl Kind {
    /// The fraction this kind displays, if it has one: `value` of a bar, arc,
    /// needle or segbar, `level` of a led. `None` for everything else.
    #[must_use]
    pub fn reading(&self) -> Option<f32> {
        match self {
            Kind::Bar { value, .. }
            | Kind::Arc { value, .. }
            | Kind::Needle { value, .. }
            | Kind::SegBar { value, .. } => Some(*value),
            Kind::Sweep(sweep) => Some(sweep.value),
            Kind::Led { level, .. } => Some(*level),
            // The newest sample, which is what a chart's reading means: the
            // rest of it is the history of readings gone by.
            Kind::Chart {
                values, history, ..
            } if *history > 0 => values.last().copied(),
            _ => None,
        }
    }

    /// This kind with its reading replaced by `v`, or `None` if it has none.
    #[must_use]
    pub fn with_reading(&self, v: f32) -> Option<Kind> {
        let mut k = self.clone();
        k.put_reading(v).then_some(k)
    }

    /// Take `v` as the reading in place, returning whether this kind has one.
    /// Marks no damage; [`super::Tree::set_reading`] is what a caller wants.
    pub(in crate::widget) fn put_reading(&mut self, v: f32) -> bool {
        match self {
            Kind::Bar { value, .. }
            | Kind::Arc { value, .. }
            | Kind::Needle { value, .. }
            | Kind::SegBar { value, .. } => *value = v,
            Kind::Sweep(sweep) => sweep.value = v,
            Kind::Led { level, .. } => *level = v,
            Kind::Chart {
                values,
                history,
                period_ms,
                ..
            } => {
                if *history == 0 {
                    return false;
                }
                // On its own clock the newest point follows the gauge and
                // `tick_charts` opens the next slot; otherwise each reading
                // is a sample of its own.
                match values.last_mut() {
                    Some(last) if *period_ms > 0 => *last = v,
                    _ => values.push(v),
                }
                // One at a time rather than truncating, so a scene that
                // listed more samples than its window keeps the newest.
                while values.len() > *history as usize {
                    values.remove(0);
                }
            }
            _ => return false,
        }
        true
    }

    /// Which page this kind is showing, if it is a pager.
    #[must_use]
    pub fn page(&self) -> Option<u32> {
        match self {
            Kind::Pager { page, .. } => Some(*page),
            _ => None,
        }
    }

    /// This kind turned to page `p`, or `None` if it is not a pager.
    #[must_use]
    pub fn with_page(&self, p: u32) -> Option<Kind> {
        let mut k = self.clone();
        match &mut k {
            Kind::Pager { page, .. } => *page = p,
            _ => return None,
        }
        Some(k)
    }

    /// The second axis this kind displays, if it has one. Only a segbar does.
    #[must_use]
    pub fn height(&self) -> Option<f32> {
        match self {
            Kind::SegBar { height, .. } => Some(*height),
            _ => None,
        }
    }

    /// This kind with its second axis replaced, or `None` if it has none.
    #[must_use]
    pub fn with_height(&self, v: f32) -> Option<Kind> {
        let mut k = self.clone();
        k.put_height(v).then_some(k)
    }

    /// Take `v` as the second axis in place, returning whether there is one.
    pub(in crate::widget) fn put_height(&mut self, v: f32) -> bool {
        match self {
            Kind::SegBar { height, .. } => *height = v,
            _ => return false,
        }
        true
    }

    /// Whether this kind can take a binding aimed at `target`.
    #[must_use]
    pub fn accepts(&self, target: BindTarget) -> bool {
        match target {
            // What the kind *can* take, not what it happens to hold: a chart
            // keeping a window has no newest sample until a reading arrives.
            BindTarget::Reading => self.reading().is_some() || self.tracks(),
            BindTarget::Text => self.text().is_some(),
            BindTarget::Height => self.height().is_some(),
            // Including a panel with children, which is how a whole group
            // of widgets appears together on one lamp.
            BindTarget::Visible => true,
            BindTarget::Lit => self.ink().is_some(),
        }
    }

    /// How far past its box this kind paints, in pixels: a line is centred
    /// on its path, as the one round a polygon is on its edge, so half its
    /// width and a soft edge overhang.
    #[must_use]
    pub fn overhang(&self) -> u32 {
        match self {
            Kind::Line { width, .. } => (width / 2).saturating_add(1).min(i32::MAX as u32),
            Kind::Polygon { rim, .. } if rim.color.is_some() => {
                (rim.width / 2).saturating_add(1).min(i32::MAX as u32)
            }
            _ => 0,
        }
    }

    /// The colour this kind is printed in and the colour its ramp ends on,
    /// if it is print: a label, a line, a polygon or a panel. Only a line
    /// has a ramp, and the rest give their one colour twice.
    #[must_use]
    pub fn ink(&self) -> Option<(Color, Color)> {
        match self {
            Kind::Label { color, .. } | Kind::Polygon { color, .. } => Some((*color, *color)),
            Kind::Line {
                color, color_to, ..
            } => Some((*color, *color_to)),
            Kind::Panel { background } | Kind::RoundRect { background, .. } => {
                Some((*background, *background))
            }
            _ => None,
        }
    }

    /// This kind printed in `ink`, or `None` if it is not print.
    #[must_use]
    pub fn with_ink(&self, ink: (Color, Color)) -> Option<Kind> {
        let mut k = self.clone();
        k.put_ink(ink).then_some(k)
    }

    /// Take `ink` as the colours in place, returning whether this is print.
    pub(in crate::widget) fn put_ink(&mut self, ink: (Color, Color)) -> bool {
        match self {
            Kind::Label { color, .. } | Kind::Polygon { color, .. } => *color = ink.0,
            Kind::Line {
                color, color_to, ..
            } => (*color, *color_to) = ink,
            Kind::Panel { background } | Kind::RoundRect { background, .. } => *background = ink.0,
            _ => return false,
        }
        true
    }

    /// Whether this kind keeps a window of readings rather than one, which a
    /// tracking chart does from the moment it is built.
    #[must_use]
    pub fn tracks(&self) -> bool {
        matches!(self, Kind::Chart { history, .. } if *history > 0)
    }

    /// The text this kind shows, if it shows any: a label, a readout or a
    /// counter.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Kind::Label { text, .. } | Kind::SevenSeg { text, .. } | Kind::Fps { text, .. } => {
                Some(text.as_str())
            }
            Kind::Odometer(drum) => Some(drum.text.as_str()),
            _ => None,
        }
    }

    /// This kind with its text replaced by `t`, or `None` if it shows none.
    #[must_use]
    pub fn with_text(&self, t: &str) -> Option<Kind> {
        let mut k = self.clone();
        k.put_text(t).then_some(k)
    }

    /// Take `t` as the text in place, returning whether this kind shows any.
    pub(in crate::widget) fn put_text(&mut self, t: &str) -> bool {
        match self {
            Kind::Label { text, .. }
            | Kind::SevenSeg { text, .. }
            | Kind::Fps { text, .. }
            | Kind::Odometer(super::mech::Drum { text, .. }) => {
                // Reuses the buffer, so a readout whose width has settled
                // stops allocating.
                text.clear();
                text.push_str(t);
            }
            _ => return false,
        }
        true
    }

    /// Where a bound gauge's value would land on this kind, or `None` for a
    /// kind that shows neither a reading nor text.
    #[must_use]
    pub fn bind_target(&self) -> Option<BindTarget> {
        if self.reading().is_some() || self.tracks() {
            Some(BindTarget::Reading)
        } else if self.text().is_some() {
            Some(BindTarget::Text)
        } else {
            None
        }
    }
}
