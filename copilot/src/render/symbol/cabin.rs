// SPDX-License-Identifier: GPL-3.0-only
//! The symbols for the cabin and the lamps: belts, doors, washers, bulbs,
//! fog lamps, cruise control and the anti-lock brakes. On the same grid as
//! the rest.

use super::Part::{self, Arc, Disc, Fill, Stroke};
use super::art::{DRUM, LAMP};
use crate::widget::Symbol;

const SEATBELT: &[Part] = &[
    Disc(50, 17, 12),
    Stroke(
        6,
        &[(16, 90), (16, 56), (30, 38), (70, 38), (84, 56), (84, 90)],
    ),
    Stroke(7, &[(27, 41), (82, 82)]),
    Stroke(6, &[(16, 82), (84, 82)]),
];

const DOOR: &[Part] = &[
    Stroke(
        6,
        &[
            (36, 18),
            (64, 18),
            (72, 40),
            (72, 84),
            (28, 84),
            (28, 40),
            (36, 18),
        ],
    ),
    Stroke(5, &[(30, 40), (70, 40)]),
    Stroke(6, &[(28, 44), (8, 58), (8, 74)]),
    Stroke(6, &[(72, 44), (92, 58), (92, 74)]),
];

const WASHER: &[Part] = &[
    Stroke(
        6,
        &[
            (8, 40),
            (28, 30),
            (50, 26),
            (72, 30),
            (92, 40),
            (80, 78),
            (20, 78),
            (8, 40),
        ],
    ),
    Stroke(5, &[(50, 94), (50, 62)]),
    Stroke(5, &[(50, 66), (36, 46)]),
    Stroke(5, &[(50, 66), (64, 46)]),
    Disc(50, 46, 3),
];

const BULB: &[Part] = &[
    Arc(50, 40, 27, 6, -140, 140),
    Stroke(6, &[(33, 61), (38, 72), (62, 72), (67, 61)]),
    Stroke(6, &[(40, 84), (60, 84)]),
    Fill(&[(46, 22), (54, 22), (52, 44), (48, 44)]),
    Disc(50, 53, 4),
    Stroke(5, &[(5, 40), (14, 40)]),
    Stroke(5, &[(86, 40), (95, 40)]),
    Stroke(5, &[(12, 12), (19, 19)]),
    Stroke(5, &[(88, 12), (81, 19)]),
];

/// The wavy line fog is drawn as, down the page through the rays.
const MIST_LEFT: Part = Stroke(
    5,
    &[(26, 12), (19, 26), (30, 40), (19, 54), (30, 68), (22, 88)],
);

const FOG: &[Part] = &[
    LAMP,
    Stroke(6, &[(6, 34), (44, 24)]),
    Stroke(6, &[(6, 55), (44, 45)]),
    Stroke(6, &[(6, 76), (44, 66)]),
    MIST_LEFT,
];

const REAR_FOG: &[Part] = &[
    Fill(&[
        (45, 20),
        (31, 22),
        (19, 29),
        (11, 39),
        (8, 50),
        (11, 61),
        (19, 71),
        (31, 78),
        (45, 80),
    ]),
    Stroke(6, &[(56, 28), (94, 28)]),
    Stroke(6, &[(56, 50), (94, 50)]),
    Stroke(6, &[(56, 72), (94, 72)]),
    Stroke(
        5,
        &[(74, 12), (81, 26), (70, 40), (81, 54), (70, 68), (78, 88)],
    ),
];

const CRUISE: &[Part] = &[
    Arc(50, 60, 36, 6, -115, 115),
    Stroke(6, &[(50, 60), (66, 40)]),
    Disc(50, 60, 7),
    Fill(&[(50, 26), (40, 8), (60, 8)]),
];

const ABS: &[Part] = &[
    DRUM[0],
    DRUM[1],
    DRUM[2],
    Stroke(4, &[(31, 59), (36, 41), (41, 59)]),
    Stroke(3, &[(33, 54), (39, 54)]),
    Stroke(
        4,
        &[
            (45, 41),
            (45, 59),
            (52, 59),
            (54, 55),
            (52, 50),
            (45, 50),
            (52, 50),
            (54, 45),
            (52, 41),
            (45, 41),
        ],
    ),
    Stroke(
        4,
        &[
            (68, 44),
            (65, 41),
            (60, 41),
            (58, 45),
            (60, 50),
            (66, 50),
            (68, 55),
            (66, 59),
            (60, 59),
            (58, 56),
        ],
    ),
];

/// The parts `symbol` is drawn from, back to front. A symbol that is not
/// one of these has none.
pub(super) fn parts(symbol: Symbol) -> &'static [Part] {
    match symbol {
        Symbol::Seatbelt => SEATBELT,
        Symbol::Door => DOOR,
        Symbol::Washer => WASHER,
        Symbol::Bulb => BULB,
        Symbol::Fog => FOG,
        Symbol::RearFog => REAR_FOG,
        Symbol::Cruise => CRUISE,
        Symbol::Abs => ABS,
        _ => &[],
    }
}
