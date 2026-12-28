// SPDX-License-Identifier: GPL-3.0-only
//! The values pane: one row per named reading the preview can be driven with.

use crate::App;

impl App {
    /// The preview values: one row per named reading, each with the value it
    /// holds, the range its sweep covers, and whether it sweeps at all.
    ///
    /// Per reading rather than one sweep for everything, so one gauge can be
    /// watched across its own range while the others are held still.
    pub(super) fn values_pane(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Fill")
                .on_hover_text("Set every value from the simulator or log, and stop playback.")
                .clicked()
            {
                self.driver.fill_preview_values();
            }
            if ui
                .button("Reset")
                .on_hover_text("Back to the values in the scene.")
                .clicked()
            {
                self.driver.driving = false;
                self.driver.sweep = false;
                self.driver.reset();
            }
            ui.label("Sweep time");
            ui.add(
                egui::DragValue::new(&mut self.driver.period_s)
                    .range(0.5..=60.0)
                    .speed(0.1)
                    .suffix(" s"),
            )
            .on_hover_text("One trip from the bottom of the range to the top and back.");
        });
        if !self.driver.enabled {
            ui.weak("Preview is off: choose Fixed, Sweep or Drive in the toolbar.");
        }
        let sweeping = self.driver.enabled && self.driver.sweep;
        let sweep = self.driver.sweep_value();
        if sweeping {
            ui.weak(format!("Sweep at {:.0}%", sweep * 100.0));
        }
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let d = &self.driver;
            if d.gauges.is_empty()
                && d.channels.is_empty()
                && d.labels.is_empty()
                && d.lamps.is_empty()
            {
                ui.weak("Nothing in this scene is bound to data yet.");
                return;
            }
            if !self.driver.lamps.is_empty() {
                ui.strong("Lamps");
                egui::Grid::new("lamps")
                    .num_columns(4)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        // Four across rather than one per row: a panel with a
                        // dozen tell-tales would otherwise push every slider
                        // below the bottom of the pane.
                        for (i, (name, on)) in self.driver.lamps.iter_mut().enumerate() {
                            ui.checkbox(on, *name);
                            if i % 4 == 3 {
                                ui.end_row();
                            }
                        }
                        ui.end_row();
                    });
                ui.horizontal(|ui| {
                    if ui.button("All on").clicked() {
                        for on in self.driver.lamps.values_mut() {
                            *on = true;
                        }
                    }
                    if ui.button("All off").clicked() {
                        for on in self.driver.lamps.values_mut() {
                            *on = false;
                        }
                    }
                });
                if !self.driver.gauges.is_empty()
                    || !self.driver.channels.is_empty()
                    || !self.driver.labels.is_empty()
                {
                    ui.separator();
                }
            }
            if !self.driver.gauges.is_empty() {
                if self.driver.enabled && self.driver.driving {
                    ui.weak("Drive is playing: the values follow it.");
                }
                ui.strong("Gauges");
                egui::Grid::new("gauges")
                    .num_columns(4)
                    .spacing([8.0, 4.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for head in ["Gauge", "Value", "Range", "Sweep"] {
                            ui.label(egui::RichText::new(head).small().weak());
                        }
                        ui.end_row();
                        for (name, ch) in &mut self.driver.gauges {
                            let Some(gauge) = copilot::scene::bind::gauge_by_name(name) else {
                                continue;
                            };
                            // Shown in the unit the scene's widgets show it
                            // in; the channel stays in the bus's own.
                            let unit = self.driver.units.get(name).copied().unwrap_or(gauge.unit);
                            let out = |v: f32| gauge.unit.convert(v, unit).unwrap_or(v);
                            let back = |v: f32| unit.convert(v, gauge.unit).unwrap_or(v);
                            let symbol = if gauge.unit.convert(0.0, unit).is_some() {
                                unit.symbol
                            } else {
                                gauge.unit.symbol
                            };
                            ui.label(crate::bind_ui::gauge_title(gauge))
                                .on_hover_text(format!(
                                    "{name} · scene value {:.1} {symbol}",
                                    out(ch.authored())
                                ));
                            let (lo, hi) = ordered(out(ch.min), out(ch.max));
                            let places = decimals(hi - lo);
                            let suffix = format!(" {symbol}");
                            if sweeping && ch.sweep {
                                let mut now = out(ch.current(true, sweep));
                                ui.add_enabled(
                                    false,
                                    egui::Slider::new(&mut now, lo..=hi)
                                        .fixed_decimals(places)
                                        .suffix(suffix),
                                );
                            } else if self.driver.enabled && self.driver.driving {
                                ui.monospace(format!("{:.places$}{suffix}", out(ch.value)));
                            } else {
                                let mut shown = out(ch.value);
                                let r = ui.add(
                                    egui::Slider::new(&mut shown, lo..=hi)
                                        .clamping(egui::SliderClamping::Edits)
                                        .fixed_decimals(places)
                                        .suffix(suffix),
                                );
                                // Only on a change, so a value does not drift
                                // through two conversions a frame.
                                if r.changed() {
                                    ch.value = back(shown);
                                }
                            }
                            ui.weak(format!("{lo:.0}..{hi:.0}"));
                            ui.checkbox(&mut ch.sweep, "")
                                .on_hover_text("Follow the sweep.");
                            ui.end_row();
                        }
                    });
                if !self.driver.channels.is_empty() || !self.driver.labels.is_empty() {
                    ui.separator();
                }
            }
            if !self.driver.channels.is_empty() {
                egui::Grid::new("channels")
                    .num_columns(5)
                    .spacing([8.0, 4.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for head in ["Name", "Value", "Min", "Max", "Sweep"] {
                            ui.label(egui::RichText::new(head).small().weak());
                        }
                        ui.end_row();
                        for (name, ch) in &mut self.driver.channels {
                            ui.label(name.as_str())
                                .on_hover_text(format!("Scene value {:.2}", ch.authored()));
                            let (lo, hi) = ordered(ch.min, ch.max);
                            if sweeping && ch.sweep {
                                // Shown, not editable: what the widget reads
                                // right now is the sweep's business until the
                                // channel is held.
                                let mut now = ch.current(true, sweep);
                                ui.add_enabled(
                                    false,
                                    egui::Slider::new(&mut now, lo..=hi).fixed_decimals(2),
                                );
                            } else {
                                ui.add(egui::Slider::new(&mut ch.value, lo..=hi).fixed_decimals(2));
                            }
                            ui.add(
                                egui::DragValue::new(&mut ch.min)
                                    .speed(0.01)
                                    .fixed_decimals(2),
                            );
                            ui.add(
                                egui::DragValue::new(&mut ch.max)
                                    .speed(0.01)
                                    .fixed_decimals(2),
                            );
                            ui.checkbox(&mut ch.sweep, "")
                                .on_hover_text("Follow the sweep.");
                            ui.end_row();
                        }
                    });
            }
            if !self.driver.labels.is_empty() {
                ui.separator();
                egui::Grid::new("labels")
                    .num_columns(2)
                    .spacing([8.0, 4.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for (name, t) in &mut self.driver.labels {
                            ui.label(name.as_str())
                                .on_hover_text(format!("Scene value {:?}", t.authored()));
                            ui.text_edit_singleline(&mut t.text);
                            ui.end_row();
                        }
                    });
            }
        });
    }
}

/// A slider's ends, the right way round and apart.
///
/// A person typing a range gets there through both of the states a slider
/// cannot show -- ends reversed, and ends equal -- and must not be refused
/// on the way.
fn ordered(min: f32, max: f32) -> (f32, f32) {
    let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
    let hi = if hi - lo < 1e-6 { lo + 0.01 } else { hi };
    (lo, hi)
}

/// How many decimal places suit a slider covering `span`: none across
/// thousands of revs, two across a volt.
fn decimals(span: f32) -> usize {
    match span.abs() {
        s if s >= 200.0 => 0,
        s if s >= 20.0 => 1,
        _ => 2,
    }
}
