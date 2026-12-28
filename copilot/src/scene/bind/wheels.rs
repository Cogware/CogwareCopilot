// SPDX-License-Identifier: GPL-3.0-only
//! Putting a reading on a widget as text, and on a counter of wheels as far
//! as its last wheel has turned.
//!
//! A wheel shows the digits past it as travel towards its next figure, so a
//! counter is always given two more than it has wheels, whatever the binding
//! says. Its reading is worked in double precision from the gauge's count and
//! whatever is known past the count: an `f32` holds seven figures, which a
//! six-figure odometer rolling in hundredths of its last wheel runs out of.

use alloc::string::String;

use crate::textbuf::TextBuf;
use crate::widget::{Kind, Tree};

use super::Binding;

/// Digits past the last wheel that a wheel's travel can be told apart by.
const TRAVEL_DIGITS: u32 = 2;

impl Binding {
    /// Digits after the point the widget needs when it is a counter of
    /// wheels, or `None` when it is anything else.
    pub(super) fn wheel_places(&self, tree: &Tree) -> Option<u8> {
        match &tree.get(self.node)?.kind {
            Kind::Odometer(drum) => {
                Some(u8::try_from(drum.decimals.saturating_add(TRAVEL_DIGITS)).unwrap_or(u8::MAX))
            }
            _ => None,
        }
    }

    /// What [`current`](Self::current) answers, with the part of a count the
    /// gauge has gone past and without an `f32`'s rounding.
    pub(super) fn current_wide(&self) -> Option<f64> {
        let counts = cogware_can::odo::counts(self.gauge)?;
        let value = counts / f64::from(self.gauge.unit.scale);
        let reading = if self.unit == self.gauge.unit {
            value
        } else {
            self.gauge.unit.convert_f64(value, self.unit)?
        };
        Some(reading / f64::from(self.divide) + f64::from(self.offset))
    }

    /// Write `shown` with `places` digits after the point, padded to width.
    pub(super) fn write_text(
        &self,
        out: &mut impl core::fmt::Write,
        shown: f64,
        places: u8,
    ) -> core::fmt::Result {
        write!(
            out,
            "{shown:>w$.p$}",
            w = usize::from(self.pad),
            p = usize::from(places)
        )
    }

    /// Put `shown` on the widget as text with `places` digits after the
    /// point. `None` if the node has gone or shows no text.
    pub(super) fn put_text(&self, tree: &mut Tree, shown: f64, places: u8) -> Option<()> {
        // This runs every frame and the text is usually unchanged, so it is
        // formatted on the stack and the heap is only reached for a padding
        // or precision too wide for that.
        let mut short = TextBuf::new();
        if self.write_text(&mut short, shown, places).is_ok() {
            return tree.set_text(self.node, short.as_str());
        }
        let mut long = String::new();
        // Writing to a `String` cannot fail.
        let _ = self.write_text(&mut long, shown, places);
        tree.set_text(self.node, &long)
    }
}
