// SPDX-License-Identifier: GPL-3.0-only
//! The rows for a binding that turns its widget on and off: "on when the
//! reading is at or above 1", in place of a range to dim along.

use copilot::scene::bind::Switch;

use crate::inspect::controls;

/// The ways a switch can be set, as the row's list offers them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum When {
    /// No switch: the widget follows the reading along a range.
    Follows,
    /// On from a value up.
    AtOrAbove,
    /// On from a value down.
    AtOrBelow,
    /// On between two values.
    Between,
}

impl When {
    pub(super) fn of(switch: Option<Switch>) -> Self {
        match switch {
            None => Self::Follows,
            Some(Switch { to: None, .. }) => Self::AtOrAbove,
            Some(Switch { from: None, .. }) => Self::AtOrBelow,
            Some(_) => Self::Between,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Follows => "Follows the reading",
            Self::AtOrAbove => "On at or above",
            Self::AtOrBelow => "On at or below",
            Self::Between => "On between",
        }
    }

    /// The switch this choice makes of `old`, keeping whichever of its
    /// values still mean something. `range` is where a first value comes
    /// from when there was no switch.
    pub(super) fn apply(self, old: Option<Switch>, range: (f32, f32)) -> Option<Switch> {
        let low = old
            .and_then(|s| s.from.or(s.to))
            .unwrap_or(range.0.max(1.0));
        let high = old
            .and_then(|s| s.to.or(s.from))
            .unwrap_or(range.1)
            .max(low);
        match self {
            Self::Follows => None,
            Self::AtOrAbove => Some(Switch {
                from: Some(low),
                to: None,
            }),
            Self::AtOrBelow => Some(Switch {
                from: None,
                to: Some(high),
            }),
            Self::Between => Some(Switch {
                from: Some(low),
                to: Some(high),
            }),
        }
    }
}

/// The switch rows. `Some` when a different kind of switch was picked from
/// the list; a value typed into one of the boxes is reported through `note`
/// and written straight into `switch`.
pub(super) fn rows(
    ui: &mut egui::Ui,
    switch: &mut Option<Switch>,
    unit: &str,
    range: (f32, f32),
    note: &mut impl FnMut(egui::Response),
) -> Option<Option<Switch>> {
    let now = When::of(*switch);
    let mut picked = now;
    ui.label("Turns on")
        .on_hover_text("A lamp is lit or out. Pick the readings that light it.");
    egui::ComboBox::from_id_salt(("bind-switch", unit))
        .selected_text(now.title())
        .show_ui(ui, |ui| {
            for when in [
                When::AtOrAbove,
                When::AtOrBelow,
                When::Between,
                When::Follows,
            ] {
                ui.selectable_value(&mut picked, when, when.title())
                    .on_hover_text(match when {
                        When::Follows => "Dims and brightens along a range instead.",
                        When::AtOrAbove => "Lit from this reading up: a shift light, a GPS fix.",
                        When::AtOrBelow => {
                            "Lit from this reading down: low fuel, low oil pressure."
                        }
                        When::Between => "Lit only inside a band of readings.",
                    });
            }
        });
    ui.end_row();
    if picked != now {
        return Some(picked.apply(*switch, range));
    }
    let Some(s) = switch else { return None };
    ui.label("");
    ui.horizontal(|ui| {
        if let Some(from) = &mut s.from {
            note(controls::number(ui, from, 1.0, unit, None));
        }
        if s.from.is_some() && s.to.is_some() {
            ui.label("and");
        }
        if let Some(to) = &mut s.to {
            note(controls::number(ui, to, 1.0, unit, None));
        }
    });
    ui.end_row();
    // The far end follows the near one rather than refusing it: a band
    // that ends before it starts would not build.
    if let (Some(from), Some(to)) = (s.from, s.to)
        && to < from
    {
        s.to = Some(from);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_choice_reads_back_as_itself() {
        for when in [
            When::AtOrAbove,
            When::AtOrBelow,
            When::Between,
            When::Follows,
        ] {
            assert_eq!(When::of(when.apply(None, (0.0, 100.0))), when);
        }
    }

    #[test]
    fn changing_the_kind_of_switch_keeps_the_value_already_typed() {
        let above = When::AtOrAbove.apply(None, (0.0, 100.0)).unwrap();
        assert_eq!(above.from, Some(1.0));
        let typed = Some(Switch {
            from: Some(3200.0),
            to: None,
        });
        assert_eq!(
            When::AtOrBelow.apply(typed, (0.0, 8000.0)).unwrap().to,
            Some(3200.0)
        );
        let band = When::Between.apply(typed, (0.0, 8000.0)).unwrap();
        assert_eq!((band.from, band.to), (Some(3200.0), Some(3200.0)));
    }
}
