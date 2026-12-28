// SPDX-License-Identifier: GPL-3.0-only
//! The Bind rows of the properties pane: which gauge a widget shows, in what
//! unit, over what range.
//!
//! Not rows in [`crate::inspect::fields`], because a binding is not a property
//! of the kind: a widget may have none, and picking a gauge changes what the
//! other rows mean. The whole `bind` object is rewritten whenever any part of
//! it changes, which spares the editor knowing where inside it a key sits.

use copilot::cogware_can::indicators::Indicator;
use copilot::cogware_can::{GaugeData, Unit};
use copilot::scene::bind::Switch;
use copilot::scene::{Binding, units_for};
use copilot::widget::BindTarget;

use crate::canvas::{Gesture, committed, gesture};
use crate::inspect::controls;

mod draft;
mod picker;
mod switch;

pub(crate) use draft::Draft;
pub(crate) use picker::gauge_title;

/// What the rows asked for.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum BindEdit {
    /// Write this `bind` object onto the widget.
    Set(String),
    /// Take the widget's `bind` off.
    Unset,
}

/// What the picker at the top of an axis is set to.
///
/// An enum rather than the name as a string, because a lamp and a gauge are
/// two different things that both have names and the row has to write two
/// different keys for them.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pick {
    /// Bound to nothing.
    None,
    /// A reading off the bus.
    Gauge(&'static GaugeData),
    /// One tell-tale: one bit of one of the two bitfield gauges.
    Lamp(Indicator),
}

/// The symbol a unit is shown by. The raw unit's is empty, which on a button
/// reads as broken rather than as raw.
fn symbol(u: Unit) -> &'static str {
    if u.symbol.is_empty() { "raw" } else { u.symbol }
}

/// The axes a kind can be bound on, in the order a person meets them.
///
/// `lit` says the widget has an unlit colour to go to, without which there
/// is nothing for a reading to switch.
fn axes(kind: &copilot::widget::Kind, current: &[&Binding], lit: bool) -> Vec<BindTarget> {
    // `Visible` is not offered on its own account, since every kind accepts
    // it. But the blocks written back are built from this list, so an axis
    // the widget is already bound on has to appear or an edit would drop it.
    let own = [
        BindTarget::Reading,
        BindTarget::Height,
        BindTarget::Text,
        BindTarget::Lit,
    ];
    let mut out: Vec<BindTarget> = own
        .into_iter()
        .filter(|t| kind.accepts(*t) && (lit || *t != BindTarget::Lit))
        .collect();
    for b in current {
        if !out.contains(&b.target) {
            out.push(b.target);
        }
    }
    out
}

/// What an axis is called in the pane when a widget has more than one.
fn axis_name(t: BindTarget) -> &'static str {
    match t {
        BindTarget::Reading => "Scale reading",
        BindTarget::Height => "Cell height",
        BindTarget::Text => "Displayed number",
        BindTarget::Visible => "Visibility",
        BindTarget::Lit => "Lit or unlit",
    }
}

/// The Bind rows for `kind`, given every binding the scene has for the widget.
///
/// One group per axis, all written back together because they share one
/// `bind` key.
pub(crate) fn bind_rows(
    ui: &mut egui::Ui,
    kind: &copilot::widget::Kind,
    current: &[&Binding],
    lit: bool,
) -> Option<(BindEdit, Option<Gesture>)> {
    let targets = axes(kind, current, lit);
    // A kind with no axis of its own still has to write `property`, so its
    // natural axis is taken to be the reading.
    let natural = kind.bind_target().unwrap_or(BindTarget::Reading);
    let mut drafts: Vec<Option<Draft>> = targets
        .iter()
        .map(|t| {
            current
                .iter()
                .find(|b| b.target == *t)
                .map(|b| Draft::of(b))
        })
        .collect();

    let mut edited: Option<Option<Gesture>> = None;
    for (i, t) in targets.iter().enumerate() {
        // Only worth naming when there is more than one, or when the one is
        // not what the kind is for: a bar has one axis and a heading over it
        // would be noise.
        if targets.len() > 1 || *t != natural {
            ui.label(egui::RichText::new(axis_name(*t)).small().weak())
                .on_hover_text(match t {
                    BindTarget::Reading => "How far along its scale the reading has got",
                    BindTarget::Height => "How tall the lit cells stand within their envelope",
                    BindTarget::Text => "The number the readout shows",
                    BindTarget::Visible => "Whether the widget is on the screen at all",
                    BindTarget::Lit => "Whether it shows its lit colour or its unlit one",
                });
            ui.label("");
            ui.end_row();
        }
        // Straight into the grid: a scope of its own would be one cell, and
        // every row after the first would run off the side of the pane.
        // A lamp is on or off, and so is whether a widget shows at all, so
        // those two start as a switch and offer it first.
        let switches = matches!(t, BindTarget::Visible | BindTarget::Lit)
            || (*t == BindTarget::Reading && matches!(kind, copilot::widget::Kind::Led { .. }));
        if let Some((d, g)) = axis_rows(ui, *t, drafts[i].as_ref(), switches) {
            drafts[i] = d;
            edited = Some(g);
        }
    }

    let g = edited?;
    // One object when a single axis is bound, an array when several are, and
    // no key at all when none is.
    let blocks: Vec<String> = drafts
        .iter()
        .filter_map(|d| d.as_ref().map(|d| d.json(natural)))
        .collect();
    let edit = match blocks.len() {
        0 => BindEdit::Unset,
        1 => BindEdit::Set(blocks.into_iter().next().unwrap_or_default()),
        _ => BindEdit::Set(format!("[{}]", blocks.join(", "))),
    };
    Some((edit, g))
}

/// One axis's rows. `Some` when the person changed something: the new draft
/// for this axis, or `None` if they unbound it.
fn axis_rows(
    ui: &mut egui::Ui,
    target: BindTarget,
    current: Option<&Draft>,
    switches: bool,
) -> Option<(Option<Draft>, Option<Gesture>)> {
    let salt = target.name();
    ui.label("Source");
    let now = current.map_or(Pick::None, Draft::pick);
    let picked = picker::show(ui, now, salt);
    ui.end_row();
    if picked != now {
        let d = match picked {
            Pick::None => None,
            Pick::Gauge(g) => {
                let mut d = Draft::fresh(g, target);
                if switches {
                    d.switch = Some(Switch {
                        from: Some(1.0),
                        to: None,
                    });
                }
                Some(d)
            }
            Pick::Lamp(i) => Some(Draft::fresh_lamp(i, target)),
        };
        return Some((d, None));
    }
    let b = current?;

    // The picker above is the whole of editing a tell-tale: a bit has no
    // unit, range or transform.
    if b.indicator.is_some() {
        return None;
    }

    let mut d = b.clone();
    let mut g: Option<Option<Gesture>> = None;
    let mut note = |r: egui::Response| {
        if committed(&r) {
            g = Some(gesture(&r));
        }
    };

    let mut switch_picked = false;
    if switches || d.switch.is_some() {
        let unit = format!(" {}", symbol(d.unit));
        if let Some(picked) = switch::rows(ui, &mut d.switch, &unit, (d.min, d.max), &mut note) {
            d.switch = picked;
            switch_picked = true;
        }
    }
    ui.label("Unit");
    let mut unit = d.unit;
    let mut unit_changed = false;
    egui::ComboBox::from_id_salt(("bind-unit", salt))
        .selected_text(symbol(d.unit))
        .show_ui(ui, |ui| {
            for u in units_for(d.gauge.unit.quantity) {
                unit_changed |= ui.selectable_value(&mut unit, u, symbol(u)).changed();
            }
        });
    if unit_changed {
        d.set_unit(unit);
    }
    ui.end_row();

    // A switch is read off the dial as it stands: the transform and the
    // range are for a reading that is followed.
    if d.switch.is_some() {
        let g = if unit_changed || switch_picked {
            Some(None)
        } else {
            g
        };
        return g.map(|g| (Some(d), g));
    }

    ui.label("Divide by");
    let was = d.divide;
    let divide_response = controls::number(ui, &mut d.divide, 0.1, "", None)
        .on_hover_text("100 for a tachometer whose face reads x100 r/min.");
    let divide_changed = committed(&divide_response);
    if d.divide != 0.0 {
        note(divide_response);
    }
    // Refused rather than corrected: a zero here is a slip mid-drag, and
    // snapping it to one would fight the hand that is still moving.
    let error_id = ui.id().with("zero-divisor");
    if d.divide == 0.0 {
        ui.data_mut(|data| data.insert_temp(error_id, true));
        d.divide = was;
    } else if divide_changed {
        ui.data_mut(|data| data.remove::<bool>(error_id));
    }
    ui.end_row();
    if ui
        .data(|data| data.get_temp::<bool>(error_id))
        .unwrap_or(false)
    {
        ui.label("");
        ui.colored_label(ui.visuals().error_fg_color, "Cannot divide by zero.");
        ui.end_row();
    }

    ui.label("Offset");
    note(
        controls::number(
            ui,
            &mut d.offset,
            0.1,
            &format!(" {}", symbol(d.unit)),
            None,
        )
        .on_hover_text("Added after dividing. -14.7 on a MAP gauge in psi reads boost."),
    );
    ui.end_row();

    // "range" for a fraction, because that is what the ends mean; "sweep" for
    // text, where the reading is shown whole and the ends only say how far
    // the dummy values travel.
    ui.label(match target {
        BindTarget::Reading | BindTarget::Height | BindTarget::Visible | BindTarget::Lit => "Range",
        BindTarget::Text => "Sweep range",
    });
    let mut straighten = false;
    if d.stops.is_empty() {
        let step = ((d.max - d.min).abs() / 200.0).max(0.01);
        ui.horizontal(|ui| {
            note(controls::number(
                ui,
                &mut d.min,
                f64::from(step),
                &format!(" {}", symbol(d.unit)),
                None,
            ));
            ui.label("to");
            note(controls::number(
                ui,
                &mut d.max,
                f64::from(step),
                &format!(" {}", symbol(d.unit)),
                None,
            ));
            if d.max < d.min {
                ui.weak("reversed");
            }
        });
        ui.end_row();
    } else {
        // A bent scale is a list, and like a band list it is typed in the
        // scene source; here it can only be seen and straightened.
        ui.vertical(|ui| {
            ui.label(format!(
                "Non-linear, {} stops, {} to {} {}",
                d.stops.len(),
                d.min,
                d.max,
                symbol(d.unit)
            ))
            .on_hover_text("The stops are edited in the source: [shown value, fraction] pairs.");
            straighten = ui.button("Make linear").clicked();
        });
        ui.end_row();
    }
    if straighten {
        d.stops.clear();
    }

    if target == BindTarget::Text {
        ui.label("Decimal places");
        note(controls::number(ui, &mut d.decimals, 1.0, "", None));
        ui.end_row();
        ui.label("Pad to");
        note(
            controls::number(ui, &mut d.pad, 1.0, " characters", None).on_hover_text(
                "Least width, space-padded on the left, so digits stay in their cells",
            ),
        );
        ui.end_row();
    }

    // A pick from the unit list is a click, its own undo step.
    let g = if unit_changed || straighten || switch_picked {
        Some(None)
    } else {
        g
    };
    g.map(|g| (Some(d), g))
}

#[cfg(test)]
mod tests;
