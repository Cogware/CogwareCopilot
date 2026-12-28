// SPDX-License-Identifier: GPL-3.0-only
//! A binding as the Bind rows hold it while it is being edited, and how it
//! is written back into the scene.

use copilot::cogware_can::indicators::Indicator;
use copilot::cogware_can::{GaugeData, Quantity, Unit};
use copilot::scene::Binding;
use copilot::scene::bind::Switch;
use copilot::scene::bind::indicator_bank;
use copilot::widget::BindTarget;

use super::Pick;

/// A binding as the rows edit it: the fields of a [`Binding`] without the
/// node, so a fresh one can exist before it is written anywhere.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Draft {
    pub(super) gauge: &'static GaugeData,
    /// The tell-tale, when the binding names one rather than a gauge.
    ///
    /// A lamp is one *bit* and `gauge` is only the bank it lives in, so the
    /// bit is what has to be written back.
    pub(super) indicator: Option<Indicator>,
    pub(super) unit: Unit,
    pub(super) divide: f32,
    pub(super) offset: f32,
    pub(super) min: f32,
    pub(super) max: f32,
    pub(super) decimals: u8,
    pub(super) pad: u8,
    pub(super) target: BindTarget,
    /// Where the scale bends, as [`Binding::stops`] holds it. Carried so the
    /// rows write back a scale they cannot themselves edit; while there are
    /// any, `min` and `max` are only its two ends.
    pub(super) stops: Vec<(f32, f32)>,
    /// The readings that count as on, when the binding switches its widget
    /// rather than moving it.
    pub(super) switch: Option<Switch>,
}

impl Draft {
    pub(super) fn of(b: &Binding) -> Self {
        Self {
            gauge: b.gauge,
            indicator: b.indicator,
            unit: b.unit,
            divide: b.divide,
            offset: b.offset,
            min: b.min,
            max: b.max,
            decimals: b.decimals,
            pad: b.pad,
            target: b.target,
            stops: b.stops.clone(),
            switch: b.switch,
        }
    }

    /// A new binding to `gauge`, in its own unit, over a range a person would
    /// probably want: 0..8000 for a speed in rpm, 8..16 for a voltage.
    pub(crate) fn fresh(gauge: &'static GaugeData, target: BindTarget) -> Self {
        let (min, max) = default_span(gauge.unit.quantity);
        Self {
            gauge,
            indicator: None,
            unit: gauge.unit,
            divide: 1.0,
            offset: 0.0,
            min,
            max,
            decimals: 0,
            pad: 0,
            target,
            stops: Vec::new(),
            switch: None,
        }
    }

    /// A new binding to one tell-tale: lit is 1 and out is 0, and the bank the
    /// bit lives in is worked out rather than asked for.
    pub(crate) fn fresh_lamp(ind: Indicator, target: BindTarget) -> Self {
        Self {
            gauge: indicator_bank(ind),
            indicator: Some(ind),
            unit: Unit::RAW,
            divide: 1.0,
            offset: 0.0,
            min: 0.0,
            max: 1.0,
            decimals: 0,
            pad: 0,
            target,
            stops: Vec::new(),
            switch: None,
        }
    }

    /// What this binding reads, for the picker and the rows below it.
    pub(super) fn pick(&self) -> Pick {
        match self.indicator {
            Some(i) => Pick::Lamp(i),
            None => Pick::Gauge(self.gauge),
        }
    }

    /// The `bind` object as the scene format wants it. Defaults are left out,
    /// so a file says only what its author chose.
    ///
    /// `natural` is the axis this kind drives when a block does not say, so
    /// the `property` key is written only when it carries information.
    pub(crate) fn json(&self, natural: BindTarget) -> String {
        let mut s = match self.indicator {
            Some(ind) => format!(r#"{{ "indicator": "{}""#, ind.name()),
            None => format!(r#"{{ "gauge": "{}""#, self.gauge.name),
        };
        if self.target != natural {
            s.push_str(&format!(r#", "property": "{}""#, self.target.name()));
        }
        // A lamp names itself and nothing else: a bit has no unit, range or
        // transform, and writing them would only be a second place for the
        // file to be wrong.
        if self.indicator.is_some() {
            s.push_str(" }");
            return s;
        }
        if self.unit != self.gauge.unit {
            s.push_str(&format!(r#", "unit": "{}""#, self.unit.symbol));
        }
        if self.divide != 1.0 {
            s.push_str(&format!(r#", "divide": {}"#, num(self.divide)));
        }
        if self.offset != 0.0 {
            s.push_str(&format!(r#", "offset": {}"#, num(self.offset)));
        }
        if let Some(switch) = self.switch {
            // A switch has no scale, so its range is not written: the ends
            // a sweep needs are worked out from it.
            if let Some(from) = switch.from {
                s.push_str(&format!(r#", "on_from": {}"#, num(from)));
            }
            if let Some(to) = switch.to {
                s.push_str(&format!(r#", "on_to": {}"#, num(to)));
            }
        } else if self.stops.is_empty() {
            if self.min != 0.0 {
                s.push_str(&format!(r#", "min": {}"#, num(self.min)));
            }
            s.push_str(&format!(r#", "max": {}"#, num(self.max)));
        } else {
            let pairs: Vec<String> = self
                .stops
                .iter()
                .map(|(value, fraction)| format!("[{}, {}]", num(*value), num(*fraction)))
                .collect();
            s.push_str(&format!(r#", "stops": [{}]"#, pairs.join(", ")));
        }
        if self.target == BindTarget::Text {
            if self.decimals != 0 {
                s.push_str(&format!(r#", "decimals": {}"#, self.decimals));
            }
            if self.pad != 0 {
                s.push_str(&format!(r#", "pad": {}"#, self.pad));
            }
        }
        s.push_str(" }");
        s
    }

    /// Change the display unit, carrying the range across so 0..100 °C
    /// becomes 32..212 °F rather than 0..100 °F.
    pub(super) fn set_unit(&mut self, unit: Unit) {
        // The range is in what the widget shows, so it comes back through the
        // transform before it is converted and put through again.
        let (lo, hi) = (self.unshow(self.min), self.unshow(self.max));
        if let (Some(lo), Some(hi)) = (self.unit.convert(lo, unit), self.unit.convert(hi, unit)) {
            self.min = self.show(lo);
            self.max = self.show(hi);
        }
        if let Some(switch) = &mut self.switch {
            let (offset, divide, from) = (self.offset, self.divide, self.unit);
            let carry = |shown: f32| {
                from.convert((shown - offset) * divide, unit)
                    // A threshold is typed, so it should not come back as
                    // 211.99998 for the sake of a float's last bit.
                    .map_or(shown, |v| ((v / divide + offset) * 1000.0).round() / 1000.0)
            };
            switch.from = switch.from.map(carry);
            switch.to = switch.to.map(carry);
        }
        for i in 0..self.stops.len() {
            let reading = self.unshow(self.stops[i].0);
            if let Some(converted) = self.unit.convert(reading, unit) {
                self.stops[i].0 = self.show(converted);
            }
        }
        self.unit = unit;
    }

    /// A reading in the display unit as the widget would show it.
    pub(super) fn show(&self, reading: f32) -> f32 {
        reading / self.divide + self.offset
    }

    /// The inverse of [`Self::show`].
    pub(super) fn unshow(&self, shown: f32) -> f32 {
        (shown - self.offset) * self.divide
    }
}

/// The shortest round-trippable form, so a small divisor never rounds to zero.
pub(super) fn num(v: f32) -> String {
    v.to_string()
}

/// A range worth starting from for a gauge of this dimension, in the
/// canonical unit the gauge table stores it in.
///
/// Exhaustive on purpose: a dimension the bus spec grows should get a
/// considered default here, not fall through to one that fits nothing.
pub(super) fn default_span(q: Quantity) -> (f32, f32) {
    match q {
        Quantity::AngularSpeed => (0.0, 8000.0),
        Quantity::Temperature => (0.0, 150.0),
        Quantity::Pressure => (0.0, 300.0),
        Quantity::Voltage => (8.0, 16.0),
        Quantity::Mixture => (10.0, 20.0),
        Quantity::Speed => (0.0, 300.0),
        // An odometer's whole life, not a trip: a range that ends at a few
        // thousand km makes the bar on a 200,000 km car sit pinned.
        Quantity::Distance => (0.0, 500_000.0),
        Quantity::Angle => (-10.0, 50.0),
        Quantity::Duration => (0.0, 20.0),
        Quantity::Time => (0.0, 3600.0),
        Quantity::Frequency => (0.0, 200.0),
        Quantity::Volume => (0.0, 80.0),
        Quantity::Data => (0.0, 4096.0),
        // A cylinder's air charge is well under a gram; fuel burned over a
        // tank is hundreds of thousands of milligrams. The small end is the
        // one a needle has to resolve.
        Quantity::Mass => (0.0, 2.0),
        Quantity::MassFlow => (0.0, 600.0),
        Quantity::VolumeFlow => (0.0, 60.0),
        // Rather more than a road car manages in any direction, so a scene
        // authored against this does not clip the interesting moment.
        Quantity::Acceleration => (-2.0, 2.0),
        Quantity::AngularSpeedRate | Quantity::PressureRate | Quantity::PercentRate => {
            (-100.0, 100.0)
        }
        Quantity::Percent | Quantity::Raw => (0.0, 100.0),
    }
}
