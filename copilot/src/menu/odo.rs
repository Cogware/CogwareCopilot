// SPDX-License-Identifier: GPL-3.0-only
//! Menu rows that act on the odometer and the trip meters.
//!
//! A rig names its rows with the constants here and a host drains them with
//! [`Menu::take_odometer`], sending what comes out to whichever node keeps the
//! odometer. Nothing is applied on this side.

use cogware_can::odo::{Request, Trip};

use super::{ItemKind, Menu};

/// The action that zeroes trip A.
pub const TRIP_A_RESET: &str = "trip a reset";
/// The action that zeroes trip B.
pub const TRIP_B_RESET: &str = "trip b reset";
/// The action that sets the odometer to what the [`ODOMETER`] rows add up to.
pub const ODOMETER_SET: &str = "odometer set";
/// The action that sets the odometer to zero.
pub const ODOMETER_CLEAR: &str = "odometer clear";
/// The action that writes the distances to storage now.
pub const ODOMETER_SAVE: &str = "odometer save";

/// What a number row's name starts with to be part of the distance
/// [`ODOMETER_SET`] sends, in kilometres.
///
/// Every such row is added together, so a rig gives one a step of ten
/// thousand and another a step of one rather than asking for a quarter of a
/// million presses.
pub const ODOMETER: &str = "odometer";

impl Menu {
    /// Take one pending odometer action, clearing it. Call until `None`.
    pub fn take_odometer(&mut self) -> Option<Request> {
        if self.take_action(TRIP_A_RESET) {
            return Some(Request::ResetTrip(Trip::A));
        }
        if self.take_action(TRIP_B_RESET) {
            return Some(Request::ResetTrip(Trip::B));
        }
        if self.take_action(ODOMETER_CLEAR) {
            return Some(Request::SetOdometer(0));
        }
        if self.take_action(ODOMETER_SAVE) {
            return Some(Request::Save);
        }
        if self.take_action(ODOMETER_SET) {
            let km: f64 = self
                .items()
                .iter()
                .filter(|item| item.name.starts_with(ODOMETER))
                .filter_map(|item| match item.kind {
                    ItemKind::Number { value, .. } => Some(f64::from(value)),
                    _ => None,
                })
                .sum();
            // A float cast saturates, so a negative or absurd sum is zero or
            // the largest distance rather than a wrapped one.
            return Some(Request::SetOdometer((km * 1000.0 + 0.5) as u32));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{Button, Item};

    fn menu() -> Menu {
        let mut m = Menu::new("odo", "Odometer");
        m.push(Item::number(
            "odometer x10000",
            "x10000",
            280_000.0,
            0.0,
            990_000.0,
            10_000.0,
        ));
        m.push(Item::number(
            "odometer x100",
            "x100",
            7_600.0,
            0.0,
            9_900.0,
            100.0,
        ));
        m.push(Item::number("odometer x1", "x1", 54.0, 0.0, 99.0, 1.0));
        m.push(Item::number(
            "brightness",
            "Brightness",
            50.0,
            0.0,
            100.0,
            10.0,
        ));
        for name in [
            ODOMETER_SET,
            ODOMETER_CLEAR,
            ODOMETER_SAVE,
            TRIP_A_RESET,
            TRIP_B_RESET,
        ] {
            m.push(Item::action(name, name));
        }
        m
    }

    fn fire(m: &mut Menu, name: &str) {
        let index = m.items().iter().position(|i| i.name == name).unwrap();
        assert!(m.select(index));
        assert!(m.press(Button::Centre));
    }

    #[test]
    fn nothing_pressed_asks_for_nothing() {
        assert_eq!(menu().take_odometer(), None);
    }

    #[test]
    fn set_sends_the_sum_of_the_odometer_rows_and_no_other() {
        let mut m = menu();
        fire(&mut m, ODOMETER_SET);
        assert_eq!(m.take_odometer(), Some(Request::SetOdometer(287_654_000)));
        assert_eq!(m.take_odometer(), None, "it fires once per press");
    }

    #[test]
    fn each_action_asks_for_its_own_thing() {
        for (name, want) in [
            (ODOMETER_CLEAR, Request::SetOdometer(0)),
            (ODOMETER_SAVE, Request::Save),
            (TRIP_A_RESET, Request::ResetTrip(Trip::A)),
            (TRIP_B_RESET, Request::ResetTrip(Trip::B)),
        ] {
            let mut m = menu();
            fire(&mut m, name);
            assert_eq!(m.take_odometer(), Some(want));
            assert_eq!(m.take_odometer(), None);
        }
    }

    #[test]
    fn two_presses_in_one_frame_both_come_out() {
        let mut m = menu();
        fire(&mut m, TRIP_A_RESET);
        fire(&mut m, TRIP_B_RESET);
        assert!(m.take_odometer().is_some());
        assert!(m.take_odometer().is_some());
        assert_eq!(m.take_odometer(), None);
    }
}
