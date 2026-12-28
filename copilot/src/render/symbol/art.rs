// SPDX-License-Identifier: GPL-3.0-only
//! The outlines themselves: what each symbol is made of, on the 100 by 100
//! grid, x rightwards and y downwards.

use super::Part::{self, Arc, Disc, Fill, Stroke};
use crate::widget::Symbol;

const TURN_LEFT: &[Part] = &[Fill(&[
    (5, 50),
    (45, 12),
    (45, 35),
    (95, 35),
    (95, 65),
    (45, 65),
    (45, 88),
])];

const TURN_RIGHT: &[Part] = &[Fill(&[
    (95, 50),
    (55, 12),
    (55, 35),
    (5, 35),
    (5, 65),
    (55, 65),
    (55, 88),
])];

const HAZARD: &[Part] = &[
    Stroke(7, &[(50, 10), (92, 84), (8, 84), (50, 10)]),
    Stroke(5, &[(50, 40), (69, 73), (31, 73), (50, 40)]),
];

const WARNING: &[Part] = &[
    Stroke(8, &[(50, 10), (92, 84), (8, 84), (50, 10)]),
    Fill(&[(45, 36), (55, 36), (53, 62), (47, 62)]),
    Disc(50, 72, 5),
];

/// The lamp both beams share: flat towards its rays, round behind.
pub(super) const LAMP: Part = Fill(&[
    (55, 20),
    (69, 22),
    (81, 29),
    (89, 39),
    (92, 50),
    (89, 61),
    (81, 71),
    (69, 78),
    (55, 80),
]);

const HIGH_BEAM: &[Part] = &[
    LAMP,
    Stroke(6, &[(8, 23), (44, 23)]),
    Stroke(6, &[(8, 37), (44, 37)]),
    Stroke(6, &[(8, 50), (44, 50)]),
    Stroke(6, &[(8, 63), (44, 63)]),
    Stroke(6, &[(8, 77), (44, 77)]),
];

const LOW_BEAM: &[Part] = &[
    LAMP,
    Stroke(6, &[(8, 32), (44, 20)]),
    Stroke(6, &[(8, 46), (44, 34)]),
    Stroke(6, &[(8, 60), (44, 48)]),
    Stroke(6, &[(8, 74), (44, 62)]),
    Stroke(6, &[(8, 88), (44, 76)]),
];

/// The circle between two arcs that both brake lamps are drawn round.
pub(super) const DRUM: [Part; 3] = [
    Arc(50, 50, 27, 7, 0, 360),
    Arc(50, 50, 43, 7, 228, 312),
    Arc(50, 50, 43, 7, 48, 132),
];

const BRAKE: &[Part] = &[
    DRUM[0],
    DRUM[1],
    DRUM[2],
    Fill(&[(46, 33), (54, 33), (53, 54), (47, 54)]),
    Disc(50, 63, 4),
];

const PARKING_BRAKE: &[Part] = &[
    DRUM[0],
    DRUM[1],
    DRUM[2],
    Stroke(
        6,
        &[
            (44, 66),
            (44, 35),
            (53, 35),
            (58, 38),
            (60, 43),
            (58, 48),
            (53, 51),
            (44, 51),
        ],
    ),
];

const BATTERY: &[Part] = &[
    Stroke(7, &[(10, 34), (90, 34), (90, 82), (10, 82), (10, 34)]),
    Fill(&[(20, 20), (36, 20), (36, 32), (20, 32)]),
    Fill(&[(64, 20), (80, 20), (80, 32), (64, 32)]),
    Stroke(5, &[(21, 56), (37, 56)]),
    Stroke(5, &[(63, 56), (79, 56)]),
    Stroke(5, &[(71, 48), (71, 64)]),
];

const OIL: &[Part] = &[
    Fill(&[
        (28, 48),
        (58, 48),
        (63, 55),
        (88, 40),
        (93, 46),
        (67, 70),
        (67, 78),
        (28, 78),
    ]),
    Fill(&[(37, 38), (53, 38), (53, 48), (37, 48)]),
    Stroke(5, &[(28, 54), (13, 47), (9, 58), (28, 68)]),
    Fill(&[(90, 54), (95, 66), (85, 66)]),
    Disc(90, 68, 5),
];

const ENGINE: &[Part] = &[
    Stroke(6, &[(36, 20), (64, 20)]),
    Stroke(6, &[(50, 20), (50, 32)]),
    Stroke(
        6,
        &[
            (30, 32),
            (68, 32),
            (76, 42),
            (88, 42),
            (88, 72),
            (76, 72),
            (68, 80),
            (42, 80),
            (34, 70),
            (22, 70),
            (22, 50),
            (30, 50),
            (30, 32),
        ],
    ),
    Stroke(6, &[(9, 46), (9, 74)]),
    Stroke(6, &[(9, 60), (22, 60)]),
];

const COOLANT: &[Part] = &[
    Stroke(8, &[(50, 12), (50, 56)]),
    Disc(50, 60, 10),
    Stroke(5, &[(56, 18), (68, 18)]),
    Stroke(5, &[(56, 32), (68, 32)]),
    Stroke(
        5,
        &[
            (6, 82),
            (17, 76),
            (28, 82),
            (39, 76),
            (50, 82),
            (61, 76),
            (72, 82),
            (83, 76),
            (94, 82),
        ],
    ),
    Stroke(
        5,
        &[
            (6, 94),
            (17, 88),
            (28, 94),
            (39, 88),
            (50, 94),
            (61, 88),
            (72, 94),
            (83, 88),
            (94, 94),
        ],
    ),
];

const FUEL: &[Part] = &[
    Stroke(6, &[(24, 18), (58, 18), (58, 82), (24, 82), (24, 18)]),
    Fill(&[(24, 46), (58, 46), (58, 82), (24, 82)]),
    Stroke(6, &[(15, 86), (67, 86)]),
    Stroke(
        5,
        &[
            (58, 50),
            (67, 50),
            (71, 54),
            (71, 72),
            (76, 77),
            (81, 72),
            (81, 40),
            (71, 28),
        ],
    ),
];

/// The parts `symbol` is drawn from, back to front.
pub(super) fn parts(symbol: Symbol) -> &'static [Part] {
    match symbol {
        Symbol::TurnLeft => TURN_LEFT,
        Symbol::TurnRight => TURN_RIGHT,
        Symbol::Hazard => HAZARD,
        Symbol::Warning => WARNING,
        Symbol::HighBeam => HIGH_BEAM,
        Symbol::LowBeam => LOW_BEAM,
        Symbol::Brake => BRAKE,
        Symbol::ParkingBrake => PARKING_BRAKE,
        Symbol::Battery => BATTERY,
        Symbol::Oil => OIL,
        Symbol::Engine => ENGINE,
        Symbol::Coolant => COOLANT,
        Symbol::Fuel => FUEL,
        other => super::cabin::parts(other),
    }
}
