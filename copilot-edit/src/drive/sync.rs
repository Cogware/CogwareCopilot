// SPDX-License-Identifier: GPL-3.0-only
//! Keeping a driver's channels in step with the scene, its bindings and the rig's pins.

use std::collections::{BTreeMap, BTreeSet};

use copilot::gpio::Pins;
use copilot::scene::Binding;
use copilot::widget::{BindTarget, Kind, NodeId, Tree};

use super::{Channel, Driver, Text, authored_of, gpio, to_canonical};

/// What the bindings of one gauge say about it between them.
struct Found {
    /// The reading the first widget is drawn at, in the gauge's own unit.
    authored: f32,
    /// The range to offer, in the gauge's own unit.
    span: (f32, f32),
    /// Whether that range came from a widget with a scale of its own.
    scaled: bool,
    /// The unit the widgets show the gauge in, while they all agree.
    unit: Option<copilot::cogware_can::Unit>,
}

impl Driver {
    /// Learn the drivable named widgets in `tree`, and the gauges and lamps
    /// that `bindings`, the displays in `others` and `pins` name.
    ///
    /// A name gone from the tree is dropped and a new one starts at its
    /// authored value. A slider the person moved keeps its value; one they
    /// did not follows the file.
    pub fn sync(
        &mut self,
        tree: &Tree,
        bindings: &[Binding],
        others: &[(&Tree, &[Binding])],
        pins: &[&Pins],
    ) {
        self.sync_gauges(tree, bindings, others, pins);
        self.sync_lamps(tree, bindings, others, pins);
        // A bound widget is the gauge's to drive: offering it by name as well
        // would put two sliders on one reading.
        let bound: BTreeSet<NodeId> = bindings.iter().map(|b| b.node).collect();

        let mut seen_channels: BTreeMap<String, f32> = BTreeMap::new();
        let mut seen_labels: BTreeMap<String, String> = BTreeMap::new();

        for i in 0..tree.len() {
            let Some(id) = u32::try_from(i).ok().map(NodeId) else {
                continue;
            };
            if bound.contains(&id) {
                continue;
            }
            let Some(node) = tree.get(id) else { continue };
            let Some(name) = node.name.as_deref() else {
                continue;
            };
            if let Some(v) = node.kind.reading() {
                seen_channels.insert(name.to_string(), v);
            } else if node.kind.tracks() {
                // A trace with no samples yet still gets a slider, which is
                // what gives it some.
                seen_channels.insert(name.to_string(), 0.0);
            }
            // Labels only: a seven-segment readout shows text too, but the
            // pane offers it a numeric reading through its binding instead.
            if let Kind::Label { text, .. } = &node.kind {
                seen_labels.insert(name.to_string(), text.clone());
            }
        }

        self.channels
            .retain(|name, _| seen_channels.contains_key(name));
        self.labels.retain(|name, _| seen_labels.contains_key(name));

        for (name, authored) in &seen_channels {
            match self.channels.get_mut(name) {
                Some(ch) => {
                    if ch.value == ch.authored && *authored != ch.authored {
                        ch.value = *authored;
                    }
                    ch.authored = *authored;
                }
                None => {
                    self.channels.insert(
                        name.clone(),
                        Channel {
                            value: *authored,
                            min: 0.0,
                            max: 1.0,
                            sweep: true,
                            authored: *authored,
                        },
                    );
                }
            }
        }

        for (name, authored) in &seen_labels {
            match self.labels.get_mut(name) {
                Some(t) => {
                    if t.text == t.authored && *authored != t.authored {
                        t.text = authored.clone();
                    }
                    t.authored = authored.clone();
                }
                None => {
                    self.labels.insert(
                        name.clone(),
                        Text {
                            text: authored.clone(),
                            authored: authored.clone(),
                        },
                    );
                }
            }
        }
    }

    /// Learn the gauges `bindings` name.
    ///
    /// A gauge's channel spans the scale of the bars and needles that show
    /// it -- or of its readouts, when nothing else does -- in the gauge's own
    /// unit, and starts at what the file draws so that switching the driver
    /// on changes nothing until a slider moves.
    fn sync_gauges(
        &mut self,
        tree: &Tree,
        bindings: &[Binding],
        others: &[(&Tree, &[Binding])],
        pins: &[&Pins],
    ) {
        let mut found: BTreeMap<&'static str, Found> = BTreeMap::new();
        let all = core::iter::once((tree, bindings)).chain(others.iter().copied());
        for (tree, bindings) in all {
            for b in bindings {
                // The bank a tell-tale lives in is not a reading anybody
                // wants a slider on; `sync_lamps` gives each lamp a switch.
                if b.indicator.is_some() {
                    continue;
                }
                let lo = to_canonical(b, b.min.min(b.max));
                let hi = to_canonical(b, b.min.max(b.max));
                let lit = tree.lit(b.node).is_none_or(|l| l.on);
                let authored = tree
                    .get(b.node)
                    .map_or(lo, |n| authored_of(b, &n.kind, n.visible, lit));
                let scaled = matches!(b.target, BindTarget::Reading | BindTarget::Height);
                let e = found.entry(b.gauge.name).or_insert(Found {
                    authored,
                    span: (lo, hi),
                    scaled,
                    unit: Some(b.unit),
                });
                // A readout's range is only where its preview starts and
                // stops, and defaults to 0..100 unsaid. Once a bar or a
                // needle shows the gauge, theirs is the scale it has, and a
                // sweep kept to it never parks them against an end.
                match (e.scaled, scaled) {
                    (false, true) => (e.span, e.scaled) = ((lo, hi), true),
                    (true, false) => {}
                    _ => e.span = (e.span.0.min(lo), e.span.1.max(hi)),
                }
                if e.unit != Some(b.unit) {
                    e.unit = None;
                }
            }
        }
        self.units = found
            .iter()
            .filter_map(|(name, f)| Some((*name, f.unit?)))
            .collect();
        let mut seen: BTreeMap<&'static str, (f32, f32, f32)> = found
            .into_iter()
            .map(|(name, f)| (name, (f.authored, f.span.0, f.span.1)))
            .collect();
        gpio::gauges(&mut seen, pins);
        self.gauges.retain(|name, _| seen.contains_key(name));
        for (name, (authored, min, max)) in seen {
            match self.gauges.get_mut(name) {
                Some(ch) => {
                    if ch.value == ch.authored && authored != ch.authored {
                        ch.value = authored;
                    }
                    ch.authored = authored;
                    ch.min = min;
                    ch.max = max;
                }
                None => {
                    self.gauges.insert(
                        name,
                        Channel {
                            value: authored,
                            min,
                            max,
                            sweep: true,
                            authored,
                        },
                    );
                }
            }
        }
    }

    /// Learn the tell-tales `bindings` name, here and on the displays beside.
    /// A lamp starts at whatever the file draws, like every other channel.
    fn sync_lamps(
        &mut self,
        tree: &Tree,
        bindings: &[Binding],
        others: &[(&Tree, &[Binding])],
        pins: &[&Pins],
    ) {
        let mut seen: BTreeMap<&'static str, bool> = BTreeMap::new();
        let all = core::iter::once((tree, bindings)).chain(others.iter().copied());
        for (tree, bindings) in all {
            for b in bindings {
                let Some(ind) = b.indicator else { continue };
                let lit = tree.get(b.node).is_some_and(|n| match b.target {
                    BindTarget::Visible => n.visible,
                    BindTarget::Lit => tree.lit(b.node).is_some_and(|l| l.on),
                    _ => n.kind.reading().is_some_and(|v| v >= 0.5),
                });
                // Lit wins where one lamp drives two widgets and they
                // disagree: the author drew one of them on, so show it on.
                *seen.entry(ind.name()).or_insert(lit) |= lit;
            }
        }
        gpio::lamps(&mut seen, pins);
        self.lamps.retain(|name, _| seen.contains_key(name));
        for (name, lit) in seen {
            self.lamps.entry(name).or_insert(lit);
        }
    }
}
