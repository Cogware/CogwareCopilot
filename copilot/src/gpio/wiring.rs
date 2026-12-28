// SPDX-License-Identifier: GPL-3.0-only
//! The electrical side of a pin: its direction, active level and pull.

/// Which way a pin goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dir {
    /// The car drives the pin and the display reads it.
    #[default]
    In,
    /// The display drives the pin: a bulb, a buzzer, a relay.
    Out,
}

impl Dir {
    /// Parse the name a rig file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "in" => Some(Self::In),
            "out" => Some(Self::Out),
            _ => None,
        }
    }

    /// The name a rig file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
        }
    }
}

/// Which electrical level means "yes". Anything switched to chassis ground is
/// active low, so it is a field rather than an assumption.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    /// A high pin is asserted.
    #[default]
    High,
    /// A low pin is asserted.
    Low,
}

impl Level {
    /// Parse the name a rig file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "high" => Some(Self::High),
            "low" => Some(Self::Low),
            _ => None,
        }
    }

    /// The name a rig file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Low => "low",
        }
    }

    /// Whether a pin reading `high` is asserted at this level.
    #[must_use]
    pub const fn asserted(self, high: bool) -> bool {
        match self {
            Self::High => high,
            Self::Low => !high,
        }
    }
}

/// What the board should tie an input to when nothing is driving it. Carried
/// here and applied by the board, which alone knows whether its pins have
/// pulls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pull {
    /// Leave it floating. Right where something else already drives the line.
    #[default]
    None,
    /// Tie it high.
    Up,
    /// Tie it low.
    Down,
}

impl Pull {
    /// Parse the name a rig file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            _ => None,
        }
    }

    /// The name a rig file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Up => "up",
            Self::Down => "down",
        }
    }
}
