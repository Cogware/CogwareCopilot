// SPDX-License-Identifier: GPL-3.0-only
//! The units a binding may show a reading in, by the symbol a scene writes.

use cogware_can::{Quantity, Unit};

/// Every unit the spec defines, canonical ones first.
///
/// Listed rather than derived because `cogware_can` exposes them as
/// constants, not as a table; a unit the spec grows has to be added here.
pub(super) const UNITS: &[Unit] = &[
    Unit::RAW,
    Unit::SECONDS,
    Unit::HZ,
    Unit::RPM,
    Unit::RPM_PER_S,
    Unit::CELSIUS,
    Unit::KPA,
    Unit::KPA_PER_S,
    Unit::PERCENT,
    Unit::PERCENT_PER_S,
    Unit::VOLT,
    Unit::AFR,
    Unit::DEGREES,
    Unit::MS,
    Unit::KMH,
    Unit::KILOMETRES,
    Unit::BYTES,
    Unit::LITRES,
    Unit::GRAMS,
    Unit::KG_PER_H,
    Unit::L_PER_H,
    Unit::G_FORCE,
    Unit::FAHRENHEIT,
    Unit::KELVIN,
    Unit::PSI,
    Unit::BAR,
    Unit::INHG,
    Unit::MPH,
    Unit::MILES,
    Unit::LAMBDA,
    Unit::MILLIVOLT,
    Unit::MICROSECONDS,
    Unit::MINUTES,
    Unit::KILOGRAMS,
    Unit::G_PER_S,
    Unit::M_PER_S2,
    Unit::GALLONS_US,
    Unit::GALLONS_UK,
];

/// Look a unit up by the symbol the spec prints for it, with the spellings a
/// person types on a plain keyboard accepted as well: `F` for `°F`, `lambda`
/// for `λ`, `us` for `µs`, `kph` for `km/h`, `deg` for `°`.
#[must_use]
pub fn unit_by_symbol(symbol: &str) -> Option<Unit> {
    let canonical = match symbol {
        "C" => "°C",
        "F" => "°F",
        "deg" => "°",
        "kph" => "km/h",
        "lambda" => "λ",
        "us" => "µs",
        "G" | "g-force" => "G",
        "m/s2" => "m/s²",
        other => other,
    };
    UNITS.iter().copied().find(|u| u.symbol == canonical)
}

/// Every unit of one physical dimension, canonical first: what a unit picker
/// should offer for a gauge of that dimension.
pub fn units_for(quantity: Quantity) -> impl Iterator<Item = Unit> {
    UNITS
        .iter()
        .copied()
        .filter(move |u| u.quantity == quantity)
}
