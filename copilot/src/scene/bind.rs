// SPDX-License-Identifier: GPL-3.0-only
//! Binding a widget to a gauge.
//!
//! A scene can say what a widget *shows* — `"bind": { "gauge": "RPM", "max":
//! 8000 }` — and the gauge is resolved here at build time against the table in
//! [`cogware_can`], so a name the bus has never heard of fails on the desk
//! rather than drawing a blank in the car. At run time a binding does nothing
//! until the host applies it, after ticking the animator, so live data wins
//! where there is a source. `docs/widgets.md` describes the steps a reading
//! passes through.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use cogware_can::indicators::{ALL_INDICATORS, Indicator};
use cogware_can::{ALL_GAUGES, GaugeData, Unit};

use crate::asset::Scene;
pub use crate::widget::BindTarget;
use crate::widget::{Kind, NodeId, Tree};

use super::build::BuildError;
use super::value::Value;

mod fields;
mod rest;
mod switch;
mod units;
mod wheels;
use fields::small;
pub(super) use fields::{number, stops};
pub(crate) use rest::{Rest, capture};
pub use switch::Switch;
pub use units::{unit_by_symbol, units_for};

/// The outline of the panel a scene is drawn on.
///
/// Metadata rather than geometry: the compositor still paints the whole
/// rectangle, and the shape only tells a preview how to mask the corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// The whole `width` by `height` box is visible.
    #[default]
    Rect,
    /// The inscribed circle is visible; the corners are behind the bezel.
    Round,
}

impl Shape {
    /// Parse the name a scene file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "rect" => Some(Self::Rect),
            "round" => Some(Self::Round),
            _ => None,
        }
    }

    /// The name a scene file uses.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Rect => "rect",
            Self::Round => "round",
        }
    }
}

/// One widget bound to one gauge.
#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    /// The widget this drives.
    pub node: NodeId,
    /// The gauge it reads, straight from the spec's table.
    pub gauge: &'static GaugeData,
    /// The tell-tale it reads, when the scene named one rather than a gauge.
    /// `gauge` is then the bank its bit lives in.
    pub indicator: Option<Indicator>,
    /// The unit the reading is shown in. The gauge's own unless the scene
    /// asked for another of the same dimension.
    pub unit: Unit,
    /// What the reading is divided by before it is shown, as on a tachometer
    /// whose face is printed `x100 r/min`. Never zero.
    pub divide: f32,
    /// Added after the division, in the units that leaves: MAP in psi with
    /// an offset of -14.7 reads zero at atmospheric, as a boost gauge does.
    pub offset: f32,
    /// The shown value that maps to a fraction of 0.0.
    pub min: f32,
    /// The shown value that maps to a fraction of 1.0.
    pub max: f32,
    /// Digits after the point when the reading is shown as text. A counter
    /// of wheels takes what its wheels need instead.
    pub decimals: u8,
    /// Least width of the text, space-padded on the left, so a readout's
    /// digits stay in their cells as the number shrinks. 0 for none.
    pub pad: u8,
    /// Whether the widget takes a fraction or a string.
    pub target: BindTarget,
    /// Where the scale bends: shown values and the fraction each sits at,
    /// ascending, with straight runs between. Empty for a scale that is one
    /// straight run from `min` to `max`.
    ///
    /// A tachometer that gives its first thousand revs a quarter of its
    /// cells is two of these runs, and no single range can say so.
    pub stops: Vec<(f32, f32)>,
    /// The shown values that count as on, for a binding that switches its
    /// widget rather than moving it. `None` follows the scale.
    pub switch: Option<Switch>,
}

impl Binding {
    /// Where a shown value sits between `min` and `max`, clamped. A
    /// collapsed range and a NaN both read as empty.
    #[must_use]
    pub fn fraction(&self, shown: f32) -> f32 {
        if shown.is_nan() {
            return 0.0;
        }
        if let Some(switch) = self.switch {
            return if switch.on(shown) { 1.0 } else { 0.0 };
        }
        if let (Some(first), Some(last)) = (self.stops.first(), self.stops.last()) {
            if shown <= first.0 {
                return first.1;
            }
            // The run `shown` falls in, by the stop that ends it.
            let Some(i) = self.stops.iter().position(|s| shown < s.0) else {
                return last.1;
            };
            let (a, b) = (self.stops[i - 1], self.stops[i]);
            return a.1 + (shown - a.0) / (b.0 - a.0) * (b.1 - a.1);
        }
        let span = self.max - self.min;
        if span.abs() <= f32::EPSILON {
            return 0.0;
        }
        ((shown - self.min) / span).clamp(0.0, 1.0)
    }

    /// The inverse of [`fraction`](Self::fraction): the shown value that
    /// sits `fraction` of the way along the scale. Where a bent scale has a
    /// flat run, the value the run starts at.
    #[must_use]
    pub fn value_at(&self, fraction: f32) -> f32 {
        let f = if fraction.is_nan() { 0.0 } else { fraction };
        if let Some(switch) = self.switch {
            return switch.example(f >= 0.5);
        }
        if let (Some(first), Some(last)) = (self.stops.first(), self.stops.last()) {
            if f <= first.1 {
                return first.0;
            }
            let Some(i) = self.stops.iter().position(|s| f < s.1) else {
                return last.0;
            };
            let (a, b) = (self.stops[i - 1], self.stops[i]);
            return a.0 + (f - a.1) / (b.1 - a.1) * (b.0 - a.0);
        }
        self.min + f.clamp(0.0, 1.0) * (self.max - self.min)
    }

    /// A shown value formatted with this binding's decimals, padded to width.
    #[must_use]
    pub fn text(&self, shown: f32) -> String {
        let mut out = String::new();
        // Writing to a `String` cannot fail.
        let _ = self.write_text(&mut out, f64::from(shown), self.decimals);
        out
    }

    /// A reading in `unit` as the widget shows it: `reading / divide + offset`,
    /// so that `offset` is in the units the reader sees.
    #[must_use]
    pub fn show(&self, reading: f32) -> f32 {
        reading / self.divide + self.offset
    }

    /// The inverse of [`show`](Self::show): the reading that would be shown
    /// as `shown`.
    #[must_use]
    pub fn unshow(&self, shown: f32) -> f32 {
        (shown - self.offset) * self.divide
    }

    /// The gauge's reading in the display unit, before the transform, or
    /// `None` if nothing has written the gauge yet.
    #[must_use]
    pub fn reading(&self) -> Option<f32> {
        if let Some(ind) = self.indicator {
            // An unset bank is "the server has not said", not "every lamp is
            // out". Past that the spec's own reader answers, so a bulb check
            // -- which lights every lamp from one bit in the other bank --
            // works without this crate knowing the rule.
            self.gauge.get()?;
            return Some(f32::from(u8::from(cogware_can::indicators::get(ind))));
        }
        // Not through `Unit::convert`, which refuses raw quantities: a gear
        // number or a status byte has to read as itself.
        if self.unit == self.gauge.unit {
            self.gauge.as_f32()
        } else {
            self.gauge.to(self.unit)
        }
    }

    /// What the widget should show now, or `None` if nothing has written the
    /// gauge yet.
    #[must_use]
    pub fn current(&self) -> Option<f32> {
        self.reading().map(|v| self.show(v))
    }

    /// Put `shown` -- a value already through [`show`](Self::show) -- on the
    /// widget, without consulting the bus. `None` if the node has gone or
    /// changed kind underneath.
    pub fn apply_value(&self, tree: &mut Tree, shown: f32) -> Option<()> {
        match self.target {
            BindTarget::Reading => tree.set_reading(self.node, self.fraction(shown)),
            BindTarget::Height => tree.set_height(self.node, self.fraction(shown)),
            BindTarget::Text => {
                let places = self.wheel_places(tree).unwrap_or(self.decimals);
                self.put_text(tree, f64::from(shown), places)
            }
            BindTarget::Visible => tree.set_visible(self.node, self.fraction(shown) >= 0.5),
            BindTarget::Lit => tree.set_lit(self.node, self.fraction(shown) >= 0.5),
        }
    }

    /// Show the gauge's current reading on the widget, returning whether
    /// there was one. An unset gauge leaves the widget exactly as it was;
    /// [`Scene::apply_gauges`] is what puts one that lost its reading back.
    pub fn apply(&self, tree: &mut Tree) -> bool {
        if let Some(places) = self.wheel_places(tree) {
            return self
                .current_wide()
                .and_then(|v| self.put_text(tree, v, places))
                .is_some();
        }
        self.current()
            .and_then(|v| self.apply_value(tree, v))
            .is_some()
    }
}

impl Scene {
    /// The gauge ids this scene shows, lowest first and without repeats: the
    /// list a display hands to [`cogware_can::subscribe::Subscription::new`].
    #[must_use]
    pub fn wanted(&self) -> Vec<u8> {
        let mut ids: Vec<u8> = self
            .bindings
            .iter()
            // The gauge table asserts every id fits a byte, so nothing is
            // dropped here.
            .filter_map(|b| u8::try_from(b.gauge.id).ok())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Show every bound gauge's current reading on its widget, returning how
    /// many had one, so a display can tell a silent ECU from a zero reading.
    /// A widget whose reading has gone is put back as the scene drew it.
    pub fn apply_gauges(&mut self) -> usize {
        rest::apply(&mut self.tree, &self.bindings, &mut self.rests)
    }
}

/// Look a gauge up by the name the spec's table gives it, exactly: accepting
/// `rpm` for `RPM` would put two spellings of every gauge into the world.
#[must_use]
pub fn gauge_by_name(name: &str) -> Option<&'static GaugeData> {
    ALL_GAUGES.iter().copied().find(|g| g.name == name)
}

/// Look a tell-tale up by the name the spec's table gives it, exactly, as
/// [`gauge_by_name`] does.
#[must_use]
pub fn indicator_by_name(name: &str) -> Option<Indicator> {
    ALL_INDICATORS.iter().copied().find(|i| i.name() == name)
}

/// The bitfield gauge an indicator's bit lives in, which is what a binding
/// to it subscribes to.
#[must_use]
pub fn indicator_bank(ind: Indicator) -> &'static GaugeData {
    if ind.bank() == 1 {
        &cogware_can::INDICATORS1
    } else {
        &cogware_can::INDICATORS2
    }
}

/// Read a widget's `bind`: one block, or an array of them for a widget with
/// more than one axis, such as a bank lit by the revs and as tall as the boost.
pub(super) fn bindings(
    node: NodeId,
    kind: &Kind,
    spec: &Value,
    out: &mut Vec<Binding>,
) -> Result<(), BuildError> {
    match spec {
        Value::Array(items) => {
            for item in items {
                out.push(binding(node, kind, item)?);
            }
        }
        _ => out.push(binding(node, kind, spec)?),
    }
    Ok(())
}

/// Read one `bind` block for the widget of `kind` at `node`.
fn binding(node: NodeId, kind: &Kind, spec: &Value) -> Result<Binding, BuildError> {
    // Which axis this block drives. Unstated is the kind's own: a bar's fill,
    // a label's text. Named, it has to be an axis the kind actually has, or
    // the scene is asking a bar to show something it cannot.
    let target = match spec.get("property") {
        None | Some(Value::Null) => kind
            .bind_target()
            .ok_or(BuildError::BadField { field: "bind" })?,
        Some(v) => v
            .as_str()
            .and_then(BindTarget::parse)
            .ok_or(BuildError::BadField { field: "property" })?,
    };
    if !kind.accepts(target) {
        return Err(BuildError::BadField { field: "property" });
    }

    // A lamp resolves to the bank its bit lives in, so everything below --
    // unit, range, subscription, damage -- carries on as for any gauge.
    let indicator = match spec.get("indicator") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let s = v
                .as_str()
                .ok_or(BuildError::BadField { field: "indicator" })?;
            Some(indicator_by_name(s).ok_or_else(|| BuildError::UnknownIndicator(s.to_string()))?)
        }
    };

    let gauge = match (indicator, spec.get("gauge")) {
        // Naming both is a file contradicting itself about what the widget
        // shows, and picking one silently would hide the mistake.
        (Some(_), Some(Value::Str(_))) => {
            return Err(BuildError::BadField { field: "indicator" });
        }
        (Some(ind), _) => indicator_bank(ind),
        (None, _) => {
            let name = spec
                .get("gauge")
                .and_then(Value::as_str)
                .ok_or(BuildError::Missing { field: "gauge" })?;
            gauge_by_name(name).ok_or_else(|| BuildError::UnknownGauge(name.to_string()))?
        }
    };

    let unit = match spec.get("unit") {
        None | Some(Value::Null) => gauge.unit,
        Some(v) => {
            let s = v.as_str().ok_or(BuildError::BadField { field: "unit" })?;
            let unit = unit_by_symbol(s).ok_or_else(|| BuildError::UnknownUnit(s.to_string()))?;
            if unit.quantity != gauge.unit.quantity {
                return Err(BuildError::WrongUnit {
                    gauge: gauge.name,
                    unit: s.to_string(),
                });
            }
            unit
        }
    };

    let stops = stops(spec)?;
    let switch = Switch::read(number(spec, "on_from")?, number(spec, "on_to")?)?;
    // A switch needs no scale, but a simulator sweeping the binding needs
    // ends that take it through both states.
    let sweep = switch.map(|s| s.sweep());
    let min = match (stops.first(), number(spec, "min")?) {
        // A bent scale states its own ends, so the range is read from it.
        (Some(first), _) => first.0,
        (None, Some(m)) => m,
        (None, None) => sweep.map_or(0.0, |s| s.0),
    };
    let max = match (number(spec, "max")?, target) {
        (_, _) if !stops.is_empty() => stops[stops.len() - 1].0,
        (Some(m), _) => m,
        (None, _) if sweep.is_some() => sweep.map_or(1.0, |s| s.1),
        // An indicator is one bit, so its range is not a thing to make an
        // author write out: lit is 1 and out is 0, whatever it is bound to.
        (None, _) if indicator.is_some() => 1.0,
        // Both axes map a reading onto a fraction, so both need to know what
        // the top of the scale is; the other two do without one.
        (None, BindTarget::Reading | BindTarget::Height) => {
            return Err(BuildError::Missing { field: "max" });
        }
        (None, BindTarget::Text) => 100.0,
        // Anything at or past halfway shows or lights; a binding that only
        // ever switches something needs no more scale than that.
        (None, BindTarget::Visible | BindTarget::Lit) => 1.0,
    };

    // A divisor of zero is every reading becoming infinity, which draws as a
    // pinned gauge rather than as the mistake it is.
    let divide = number(spec, "divide")?.unwrap_or(1.0);
    if divide == 0.0 {
        return Err(BuildError::BadField { field: "divide" });
    }

    Ok(Binding {
        node,
        gauge,
        indicator,
        unit,
        divide,
        offset: number(spec, "offset")?.unwrap_or(0.0),
        min,
        max,
        decimals: small(spec, "decimals")?,
        pad: small(spec, "pad")?,
        target,
        stops,
        switch,
    })
}

/// Read a `node` address: an integer, or a hex string such as `"0x01"`,
/// since JSON has no hex literals. The gateway's and the broadcast address
/// are refused.
pub(crate) fn node_address(v: &Value) -> Result<u8, BuildError> {
    let field = "node";
    let n = match v {
        Value::Int(i) => *i,
        Value::Str(s) => {
            let digits = s
                .strip_prefix("0x")
                .or_else(|| s.strip_prefix("0X"))
                .ok_or(BuildError::BadField { field })?;
            i64::from_str_radix(digits, 16).map_err(|_| BuildError::BadField { field })?
        }
        _ => return Err(BuildError::BadField { field }),
    };
    let n = u8::try_from(n).map_err(|_| BuildError::BadField { field })?;
    if n == cogware_can::protocol::NODE_MASTER || n == cogware_can::protocol::NODE_BROADCAST {
        return Err(BuildError::ReservedNode(n));
    }
    Ok(n)
}

#[cfg(test)]
mod tests;
