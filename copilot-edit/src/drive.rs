// SPDX-License-Identifier: GPL-3.0-only
//! Dummy values, for seeing a scene at readings it does not hold.
//!
//! A scene file stores one authored value per gauge, which is rarely the one
//! worth looking at. A driver overrides widgets in the preview only, so a
//! swept value can never be saved as the one someone ships. A widget bound to
//! a gauge is driven through its binding: one channel per gauge, in the unit
//! the bus carries, reaching every widget on every open display that reads it.

use std::collections::BTreeMap;

use copilot::scene::Binding;
use copilot::widget::{BindTarget, Kind, NodeId, Tree};

mod gpio;
mod playback;
mod sync;

/// Seconds for each leg of the sweep until the person chooses otherwise.
const DEFAULT_PERIOD_S: f32 = 4.0;

/// One driven reading.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    /// The value the preview shows while the sweep is off.
    pub value: f32,
    /// Bottom of the sweep range.
    pub min: f32,
    /// Top of the sweep range.
    pub max: f32,
    /// Whether the sweep moves this channel, or it is held at `value`.
    pub sweep: bool,
    /// What the scene file itself says, as of the last sync.
    authored: f32,
}

/// One driven label text.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// The text the preview shows.
    pub text: String,
    /// What the scene file itself says, as of the last sync.
    authored: String,
}

/// What a widget looked like before the driver touched it: its kind, and the
/// visibility flag a `visible` binding moves instead.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    node: NodeId,
    kind: Kind,
    visible: bool,
}

impl Saved {
    fn of(node: NodeId, n: &copilot::widget::Node) -> Self {
        Self {
            node,
            kind: n.kind.clone(),
            visible: n.visible,
        }
    }
}

/// Live overrides applied to the preview before it is drawn.
#[derive(Debug)]
pub struct Driver {
    /// Readings, keyed by widget name.
    pub channels: BTreeMap<String, Channel>,
    /// Label texts, keyed by widget name.
    pub labels: BTreeMap<String, Text>,
    /// Readings for bound gauges, keyed by the gauge's name and held in the
    /// gauge's own unit -- the one the bus carries.
    pub gauges: BTreeMap<&'static str, Channel>,
    /// The unit each gauge's row is shown in: the one its widgets show it
    /// in, where they agree on one. The channel itself stays in the bus's.
    pub units: BTreeMap<&'static str, copilot::cogware_can::Unit>,
    /// Bound tell-tales, keyed by the name the bus spec gives each lamp. One
    /// switch per lamp, because a slider on a bank would move all thirty-two
    /// of its lamps together.
    pub lamps: BTreeMap<&'static str, bool>,
    /// Whether overrides are applied at all.
    pub enabled: bool,
    /// Whether the sweep is running.
    pub sweep: bool,
    /// Whether the drive is also sent to the master, so the real displays
    /// show it rather than only this preview.
    pub to_car: bool,
    /// Whether a simulated car drives the bound gauges instead of the sweep,
    /// so the readings agree with each other as they would on a road.
    pub driving: bool,
    /// Coherent generated readings, also filling channels missing from a log.
    pub engine: crate::simulation::Engine,
    /// Start the next reset at ambient temperature rather than warmed up.
    pub cold_start: bool,
    /// Recorded channels take precedence and condition the remaining simulated values.
    pub log: Option<crate::datalog::Log>,
    /// How far into the log the playback has got, in seconds.
    pub log_at_s: f32,
    /// Seconds for each leg of the up-and-down sweep.
    pub period_s: f32,
    phase: f32,
}

impl Default for Driver {
    fn default() -> Self {
        Self {
            channels: BTreeMap::new(),
            labels: BTreeMap::new(),
            gauges: BTreeMap::new(),
            units: BTreeMap::new(),
            lamps: BTreeMap::new(),
            enabled: false,
            sweep: false,
            driving: false,
            to_car: false,
            engine: crate::simulation::Engine::new(false),
            cold_start: false,
            log: None,
            log_at_s: 0.0,
            period_s: DEFAULT_PERIOD_S,
            phase: 0.0,
        }
    }
}

impl Channel {
    /// What this channel makes the widget show: `sweep` mapped onto
    /// `min..=max` while `sweeping` and this channel takes part, else `value`.
    pub fn current(&self, sweeping: bool, sweep: f32) -> f32 {
        if sweeping && self.sweep {
            self.min + sweep * (self.max - self.min)
        } else {
            self.value
        }
    }

    /// The value the file holds.
    pub fn authored(&self) -> f32 {
        self.authored
    }
}

impl Text {
    /// The text the file holds.
    pub fn authored(&self) -> &str {
        &self.authored
    }
}

impl Driver {
    /// Advance the sweep, or the simulated drive, by `delta_us` microseconds.
    pub fn tick(&mut self, delta_us: u64) {
        if !self.enabled || delta_us == 0 {
            return;
        }
        if self.driving {
            self.tick_playback(delta_us);
            return;
        }
        if !self.sweep {
            return;
        }
        let period = if self.period_s > 0.0 {
            self.period_s
        } else {
            DEFAULT_PERIOD_S
        };
        // A triangle wave: the phase runs 0..2, up one leg and down the next.
        self.phase += delta_us as f32 / (period * 1_000_000.0);
        if self.phase > 2.0 {
            self.phase -= 2.0;
        }
    }

    /// What this driver would put on the bus right now, as `(gauge id, raw)`,
    /// whether a sweep, a simulated drive or a log produced it.
    #[must_use]
    pub fn readings(&self) -> Vec<(u16, i32)> {
        if self.driving {
            // Only the gauges the preview binds, not every channel the
            // model can fill.
            return self
                .generated_readings()
                .into_iter()
                .filter(|(id, _)| {
                    copilot::cogware_can::gauge_by_id(*id)
                        .is_some_and(|gauge| self.gauges.contains_key(gauge.name))
                })
                .collect();
        }
        let sweeping = self.sweep;
        let at = self.sweep_value();
        self.gauges
            .iter()
            .filter_map(|(name, ch)| {
                let spec = copilot::cogware_can::ALL_GAUGES
                    .iter()
                    .find(|g| g.name == *name)?;
                let value = ch.current(sweeping, at);
                Some((spec.id, (value * spec.unit.scale as f32).round() as i32))
            })
            .collect()
    }

    /// The sweep position, 0.0..=1.0.
    pub fn sweep_value(&self) -> f32 {
        if self.phase <= 1.0 {
            self.phase
        } else {
            2.0 - self.phase
        }
    }

    /// Apply the overrides to `tree` and return what was there, so
    /// [`Self::restore`] can put it back after the frame is drawn.
    pub fn apply(&self, tree: &mut Tree, bindings: &[Binding]) -> Vec<Saved> {
        if !self.enabled {
            return Vec::new();
        }
        let sweep = self.sweep_value();
        let mut saved = Vec::new();

        for b in bindings {
            if let Some(ind) = b.indicator {
                let Some(on) = self.lamps.get(ind.name()) else {
                    continue;
                };
                let Some(node) = tree.get(b.node) else {
                    continue;
                };
                saved.push(Saved::of(b.node, node));
                b.apply_value(tree, if *on { b.max } else { b.min });
                continue;
            }
            let Some(ch) = self.gauges.get(b.gauge.name) else {
                continue;
            };
            let Some(node) = tree.get(b.node) else {
                continue;
            };
            // A trace is not saved and restored: its history builds up over
            // many frames, and putting it back every frame would leave a
            // chart that never scrolls. The preview is rebuilt from the text
            // on reload, so none of it reaches the document.
            if !node.kind.tracks() {
                saved.push(Saved::of(b.node, node));
            }
            let v = from_canonical(b, ch.current(self.sweep, sweep));
            b.apply_value(tree, v);
        }

        for (name, ch) in &self.channels {
            let Some(id) = tree.find(name) else { continue };
            let Some(node) = tree.get(id) else { continue };
            let v = ch.current(self.sweep, sweep);
            if node.kind.tracks() {
                tree.set_reading(id, v);
                continue;
            }
            let Some(new_kind) = node.kind.with_reading(v) else {
                continue;
            };
            saved.push(Saved::of(id, node));
            tree.set_kind(id, new_kind);
        }

        for (name, text) in &self.labels {
            let Some(id) = tree.find(name) else { continue };
            let Some(node) = tree.get(id) else { continue };
            let Kind::Label {
                color,
                scale,
                align,
                valign,
                font,
                ..
            } = node.kind
            else {
                continue;
            };
            saved.push(Saved::of(id, node));
            tree.set_kind(
                id,
                Kind::Label {
                    text: text.text.clone(),
                    color,
                    scale,
                    align,
                    valign,
                    font,
                },
            );
        }

        saved
    }

    /// Put back what [`Self::apply`] replaced.
    pub fn restore(tree: &mut Tree, saved: Vec<Saved>) {
        for s in saved {
            tree.set_kind(s.node, s.kind);
            // A `visible` binding moves the flag and leaves the kind alone.
            tree.set_visible(s.node, s.visible);
        }
    }

    /// Every channel value and label text back to what the file says. Lamps
    /// are left alone: a switch has no authored value beyond the one it
    /// opened on.
    pub fn reset(&mut self) {
        for ch in self.channels.values_mut().chain(self.gauges.values_mut()) {
            ch.value = ch.authored;
        }
        for t in self.labels.values_mut() {
            t.text = t.authored.clone();
        }
    }
}

/// `shown`, as the binding's widget shows it, in the gauge's own unit: the
/// one unit every binding of that gauge shares, and so where a channel lives.
fn to_canonical(b: &Binding, shown: f32) -> f32 {
    // Back through the binding's own transform first: `min` and `max` are in
    // what the widget shows, and a tachometer showing hundreds would put a
    // slider 0..70 where the gauge means 0..7000.
    let v = b.unshow(shown);
    if b.unit == b.gauge.unit {
        v
    } else {
        b.unit.convert(v, b.gauge.unit).unwrap_or(v)
    }
}

/// `v`, in the gauge's own unit, as the binding's widget shows it.
fn from_canonical(b: &Binding, v: f32) -> f32 {
    let v = if b.unit == b.gauge.unit {
        v
    } else {
        b.gauge.unit.convert(v, b.unit).unwrap_or(v)
    };
    b.show(v)
}

/// The reading, in the gauge's own unit, that would draw `kind` as the file
/// has it, `visible` and `lit` or not, or the bottom of the range when that
/// cannot be worked out.
fn authored_of(b: &Binding, kind: &Kind, visible: bool, lit: bool) -> f32 {
    let shown = match b.target {
        BindTarget::Reading => kind.reading().map(|f| b.value_at(f)),
        BindTarget::Height => kind.height().map(|f| b.value_at(f)),
        BindTarget::Text => kind.text().and_then(|t| t.trim().parse::<f32>().ok()),
        BindTarget::Visible => Some(if visible { b.max } else { b.min }),
        BindTarget::Lit => Some(if lit { b.max } else { b.min }),
    };
    to_canonical(b, shown.unwrap_or(b.min))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lamp_tests;
