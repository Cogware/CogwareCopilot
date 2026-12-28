// SPDX-License-Identifier: GPL-3.0-only
//! A binding that turns its widget on and off rather than moving it.

use crate::scene::build::BuildError;

/// The shown values a binding counts as on, both ends included.
///
/// A lamp bound to a count of satellites has no scale to dim along: it is
/// lit from some number up, and that number is all the scene should need to
/// say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Switch {
    /// On at or above this. `None` has no lower end.
    pub from: Option<f32>,
    /// On at or below this. `None` has no upper end.
    pub to: Option<f32>,
}

impl Switch {
    /// The switch a block's `on_from` and `on_to` describe, or `None` when it
    /// names neither. A range that ends before it starts is refused.
    pub(super) fn read(from: Option<f32>, to: Option<f32>) -> Result<Option<Self>, BuildError> {
        match (from, to) {
            (None, None) => Ok(None),
            (Some(f), Some(t)) if t < f => Err(BuildError::BadField { field: "on_to" }),
            _ => Ok(Some(Self { from, to })),
        }
    }

    /// Whether `shown` is in the range. A NaN is off.
    #[must_use]
    pub fn on(&self, shown: f32) -> bool {
        self.from.is_none_or(|f| shown >= f) && self.to.is_none_or(|t| shown <= t)
    }

    /// A shown value that reads as `lit`, for whoever drives the binding
    /// without a bus.
    #[must_use]
    pub fn example(&self, lit: bool) -> f32 {
        match (lit, self.from, self.to) {
            (true, Some(f), _) => f,
            (true, None, Some(t)) => t,
            (false, Some(f), _) => f - 1.0,
            (false, None, Some(t)) => t + 1.0,
            (lit, None, None) => f32::from(u8::from(lit)),
        }
    }

    /// Ends for a sweep that passes through both states: as far into on as
    /// off is from it.
    pub(super) fn sweep(&self) -> (f32, f32) {
        let (off, on) = (self.example(false), self.example(true));
        let far = on + (on - off);
        (off.min(far), off.max(far))
    }
}
