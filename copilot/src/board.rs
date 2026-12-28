// SPDX-License-Identifier: GPL-3.0-only
//! A board file: what one circuit board knows that a rig must not.
//!
//! A rig numbers a display's pins 1..n and never names a GPIO, so that it fits
//! any board. This is the other half: the GPIO each of those pins lands on,
//! the level that lights a lamp, and the size of the panel. Every field is
//! optional, and what a file leaves out is the firmware's own to supply.

use alloc::string::String;

use crate::geom::Size;
use crate::scene::{ParseError, Value};

/// The most logical pins a board file may list: one per bit of the word
/// [`crate::gpio::Pins::feed`] takes.
pub const MAX_PINS: usize = 32;

/// The highest GPIO number a board file may name.
pub const MAX_GPIO: u8 = 53;

/// Why a board file could not be used.
#[derive(Clone, Debug, PartialEq)]
pub enum BoardError {
    /// The text was not a well-formed document.
    Parse(ParseError),
    /// The document was something other than an object.
    NotAnObject,
    /// A field had the wrong type or an unusable value.
    BadField {
        /// Name of the field that was unusable.
        field: &'static str,
    },
    /// A field this version does not know. Refused rather than skipped: a
    /// misspelt `pins` would otherwise leave another board's table in force.
    UnknownField(String),
    /// `display` gave a width or a height of nothing.
    ZeroDisplay,
    /// `pins` listed this many, which is more than [`MAX_PINS`].
    TooManyPins(usize),
    /// A pin named a GPIO below zero or above [`MAX_GPIO`].
    GpioOutOfRange {
        /// The logical pin, counted from 1.
        pin: u8,
        /// What the file gave for it.
        gpio: i64,
    },
    /// Two logical pins named one GPIO.
    DuplicateGpio(u8),
}

/// The level on a pin that lights the lamp wired to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Level {
    /// The lamp lights with its pin pulled low, as through a low-side switch.
    #[default]
    Low,
    /// The lamp lights with its pin driven high.
    High,
}

/// Where a display's readings and lamps are decided.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Role {
    /// A server elsewhere on the bus decides; this board reports its inputs
    /// to it and shows what comes back.
    #[default]
    Client,
    /// No server is fitted: this board is the server, for itself and for any
    /// other display on its bus.
    Standalone,
}

/// What every display board already uses `gpio` for, if anything. A logical
/// pin put there would fight the console, the bus or the card.
#[must_use]
pub const fn fixed_use(gpio: u8) -> Option<&'static str> {
    match gpio {
        14 | 15 => Some("the console's UART"),
        8 => Some("the CAN controller's chip select"),
        9..=11 => Some("the CAN controller's SPI"),
        48..=53 => Some("the SD card's"),
        _ => None,
    }
}

/// The GPIO each logical pin lands on, logical pin 1 first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PinTable {
    gpio: [u8; MAX_PINS],
    len: u8,
}

impl PinTable {
    /// The GPIO numbers in logical-pin order, so index 0 is logical pin 1.
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        &self.gpio[..usize::from(self.len)]
    }
}

/// What a board file says. `None` is a field the file left to the firmware.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Board {
    /// The panel's size in pixels.
    pub display: Option<Size>,
    /// Where the rig's logical pins land.
    pub pins: Option<PinTable>,
    /// The level that lights a lamp; low when the file does not say.
    pub lamps: Level,
    /// Whether this board serves the bus itself; a client when the file
    /// does not say.
    pub role: Role,
}

/// Read a board file from its text.
pub fn parse(text: &str) -> Result<Board, BoardError> {
    let doc = crate::scene::parse(text).map_err(BoardError::Parse)?;
    let Value::Object(fields) = &doc else {
        return Err(BoardError::NotAnObject);
    };

    let mut board = Board::default();
    for (key, val) in fields {
        if matches!(val, Value::Null) {
            continue;
        }
        match key.as_str() {
            "display" => board.display = Some(display(val)?),
            "pins" => board.pins = Some(pins(val)?),
            "lamps" => board.lamps = level(val)?,
            "role" => board.role = role(val)?,
            // What a person calls the board. Nothing reads it.
            "name" if val.as_str().is_some() => {}
            "name" => return Err(BoardError::BadField { field: "name" }),
            _ => return Err(BoardError::UnknownField(key.clone())),
        }
    }
    Ok(board)
}

/// Read `display`, a `[width, height]` pair.
fn display(val: &Value) -> Result<Size, BoardError> {
    const BAD: BoardError = BoardError::BadField { field: "display" };
    let Some([w, h]) = val.as_array() else {
        return Err(BAD);
    };
    let side = |v: &Value| v.as_i64().and_then(|n| u32::try_from(n).ok()).ok_or(BAD);
    let size = Size {
        w: side(w)?,
        h: side(h)?,
    };
    if size.w == 0 || size.h == 0 {
        return Err(BoardError::ZeroDisplay);
    }
    Ok(size)
}

/// Read `pins`, a list of GPIO numbers.
fn pins(val: &Value) -> Result<PinTable, BoardError> {
    let list = val
        .as_array()
        .ok_or(BoardError::BadField { field: "pins" })?;
    if list.len() > MAX_PINS {
        return Err(BoardError::TooManyPins(list.len()));
    }

    let mut table = PinTable {
        gpio: [0; MAX_PINS],
        len: 0,
    };
    for entry in list {
        let gpio = entry
            .as_i64()
            .ok_or(BoardError::BadField { field: "pins" })?;
        let pin = table.len + 1;
        let gpio = u8::try_from(gpio)
            .ok()
            .filter(|g| *g <= MAX_GPIO)
            .ok_or(BoardError::GpioOutOfRange { pin, gpio })?;
        // One GPIO under two logical pins would be configured twice, and the
        // second direction would silently win.
        if table.as_slice().contains(&gpio) {
            return Err(BoardError::DuplicateGpio(gpio));
        }
        table.gpio[usize::from(table.len)] = gpio;
        table.len = pin;
    }
    Ok(table)
}

/// Read `lamps`, the level that lights one.
fn level(val: &Value) -> Result<Level, BoardError> {
    match val.as_str() {
        Some("low") => Ok(Level::Low),
        Some("high") => Ok(Level::High),
        _ => Err(BoardError::BadField { field: "lamps" }),
    }
}

/// Read `role`, whether the board serves the bus itself.
fn role(val: &Value) -> Result<Role, BoardError> {
    match val.as_str() {
        Some("client") => Ok(Role::Client),
        Some("standalone") => Ok(Role::Standalone),
        _ => Err(BoardError::BadField { field: "role" }),
    }
}

#[cfg(test)]
mod tests;
