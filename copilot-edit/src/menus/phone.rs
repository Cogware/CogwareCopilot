// SPDX-License-Identifier: GPL-3.0-only
//! Ready-made rows and button names for a display that shows a phone. Each
//! is an ordinary row or event with the name a firmware built with Android
//! Auto looks for.

use super::{ItemDraft, Kind};

/// Events such a firmware takes as presses of the phone's keys, or, for the
/// last, as taking its picture off the glass and putting it back.
pub(crate) const EVENTS: &[&str] = &[
    "phone up",
    "phone down",
    "phone left",
    "phone right",
    "phone select",
    "phone home",
    "phone back",
    "phone voice",
    "phone play",
    "phone next",
    "phone previous",
    "phone call",
    "phone hang up",
    "phone screen",
];

/// The rows, each under what the add menu calls it.
pub(crate) fn rows(modes: &[String]) -> Vec<(&'static str, ItemDraft)> {
    let switch = |name: &str, label: &str| ItemDraft {
        name: name.into(),
        label: label.into(),
        value: 1.0,
        ..ItemDraft::fresh(Kind::Choice, modes)
    };
    vec![
        ("Wi-Fi on or off", switch("phone wifi", "Wi-Fi")),
        (
            "Bluetooth on or off",
            switch("phone bluetooth", "Bluetooth"),
        ),
        (
            "Pairing with new phones",
            switch("phone visible", "Pairing"),
        ),
        (
            "Which paired phone comes first",
            ItemDraft {
                name: "phone device".into(),
                label: "Phone".into(),
                // The firmware lists the phones it has in place of this.
                options: "none".into(),
                ..ItemDraft::fresh(Kind::Choice, modes)
            },
        ),
        (
            "Forget that phone",
            ItemDraft {
                name: "phone forget".into(),
                label: "Forget this phone".into(),
                ..ItemDraft::fresh(Kind::Action, modes)
            },
        ),
    ]
}
