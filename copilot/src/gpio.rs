// SPDX-License-Identifier: GPL-3.0-only
//! What a display's spare pins are wired to.
//!
//! A rig numbers a display's pins 1..n and says what each is for; which
//! physical pin that is belongs to the board. The firmware reads its port into
//! a word, bit 0 being pin 1, and hands it to [`Pins::feed`]. An input wired to
//! a lamp only reports the change: the master folds it into the indicator banks
//! and broadcasts them, so every display lights the lamp the same way.
//!
//! ```ignore
//! // Once, after a boot or a bus drop: the whole loom in one frame.
//! let loom: Vec<_> = display.pins.lamp_states().collect();
//! can.send_message(view.report_lamps(&loom)?).ok();
//!
//! // Per frame: only what moved.
//! for pin in display.pins.feed(port.read(), now_us).iter() {
//!     match display.pins.get(pin).map(Pin::what) {
//!         Some(What::Lamp(ind)) => {
//!             can.send_message(view.report_lamp(*ind, display.pins.asserted(pin))?).ok();
//!         }
//!         Some(What::Press(action)) => { scene.run(ROOT, action); }
//!         Some(What::Threshold(_)) | None => {}
//!     }
//! }
//! port.write(display.pins.outputs());
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use cogware_can::indicators::Indicator;

use crate::scene::touch::Action;

mod parse;
mod threshold;
mod wiring;
pub(crate) use parse::pins;
pub use threshold::{Comparison, Threshold};
pub use wiring::{Dir, Level, Pull};

#[cfg(test)]
mod threshold_tests;

/// The most pins a display can have, fixed by the word [`Pins::feed`] takes.
pub const MAX_PINS: u8 = 32;

/// How long a pin must hold its new state before it counts as changed. Every
/// accepted change sends a frame, so a chattering relay must not reach the bus.
pub const DEBOUNCE_US: u64 = 20_000;

/// What a pin is for.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// A tell-tale. On an input, asserting the pin is a lamp the master should
    /// be told about; on an output, the display drives the pin from whatever
    /// the bus says that lamp is doing.
    Lamp(Indicator),
    /// A hard button, firing the same action a widget's `touch` fires. Inputs
    /// only.
    Press(Action),
    /// An output commanded by a numeric gauge in its canonical unit.
    Threshold(Threshold),
}

/// One pin, and what it is wired to.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    /// Which pin, 1..=[`Pins::count`].
    pub pin: u8,
    /// What a person calls the wire: "left stalk", "handbrake switch". Nothing
    /// reads it.
    pub label: Option<String>,
    /// Which way it goes.
    pub dir: Dir,
    /// Which electrical level means yes. Meaningless on an output, where the
    /// board inverts if its hardware needs it.
    pub active: Level,
    /// What the board should tie an input to. Meaningless on an output.
    pub pull: Pull,
    /// What it is wired to.
    pub what: What,
}

impl Pin {
    /// What it is wired to.
    #[must_use]
    pub const fn what(&self) -> &What {
        &self.what
    }

    /// The tell-tale it carries, if it carries one.
    #[must_use]
    pub const fn indicator(&self) -> Option<Indicator> {
        match self.what {
            What::Lamp(i) => Some(i),
            What::Press(_) | What::Threshold(_) => None,
        }
    }

    /// The action it fires, if it is a button.
    #[must_use]
    pub const fn action(&self) -> Option<&Action> {
        match &self.what {
            What::Press(a) => Some(a),
            What::Lamp(_) | What::Threshold(_) => None,
        }
    }

    /// Its bit in the word [`Pins::feed`] takes, or 0 for a pin out of range.
    #[must_use]
    pub const fn mask(&self) -> u32 {
        if self.pin == 0 || self.pin > MAX_PINS {
            0
        } else {
            1u32 << (self.pin - 1)
        }
    }
}

/// Which pins changed on the last [`Pins::feed`], as a mask over 1..=count. A
/// mask rather than a list, so a frame where nothing happened allocates
/// nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed(u32);

impl Changed {
    /// Whether nothing changed, which is the answer almost every frame.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// How many pins changed.
    #[must_use]
    pub const fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    /// Whether `pin` is among them.
    #[must_use]
    pub const fn contains(self, pin: u8) -> bool {
        pin >= 1 && pin <= MAX_PINS && self.0 & (1u32 << (pin - 1)) != 0
    }

    /// The pins that changed, lowest first.
    pub fn iter(self) -> impl Iterator<Item = u8> {
        (1..=MAX_PINS).filter(move |p| self.contains(*p))
    }
}

/// How long each lamp of a boot sweep is held: slow enough to watch one bulb at
/// a time.
pub const SWEEP_STEP_US: u64 = 120_000;

/// A display's pins: how many there are, and what each is wired to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pins {
    count: u8,
    pins: Vec<Pin>,
    debounce_us: u64,
    /// The pins a boot sweep walks, in the order it walks them, and how long
    /// each is held. Empty for a display that asks for none.
    sweep: Vec<u8>,
    sweep_step_us: u64,
    /// The raw word last accepted, before any active level is applied.
    settled: u32,
    /// The raw word last seen, which may still be bouncing.
    pending: u32,
    /// When `pending` last differed from what came before it.
    since_us: u64,
    /// Whether a word has ever been fed, so the first one is a change from
    /// nothing rather than a change from an imagined all-low port.
    seen: bool,
}

impl Pins {
    /// A display with no pins, which is what a rig that says nothing gets.
    #[must_use]
    pub fn none() -> Self {
        Self {
            sweep_step_us: SWEEP_STEP_US,
            ..Self::default()
        }
    }

    /// How many pins this display has. They are numbered 1..=this.
    #[must_use]
    pub const fn count(&self) -> u8 {
        self.count
    }

    /// Whether the display has no pins at all.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// How long a pin must hold a state before the change is accepted.
    #[must_use]
    pub const fn debounce_us(&self) -> u64 {
        self.debounce_us
    }

    /// The pins that are wired to something, in the order the rig lists them.
    #[must_use]
    pub fn mapped(&self) -> &[Pin] {
        &self.pins
    }

    /// What pin `n` is wired to, or `None` if nothing is.
    #[must_use]
    pub fn get(&self, n: u8) -> Option<&Pin> {
        self.pins.iter().find(|p| p.pin == n)
    }

    /// Which way pin `n` goes. An unmapped pin is an input, because an
    /// unconfigured output is a pin driving something nobody asked it to.
    #[must_use]
    pub fn dir(&self, n: u8) -> Dir {
        self.get(n).map_or(Dir::In, |p| p.dir)
    }

    /// What the board should tie pin `n` to before it reads it.
    #[must_use]
    pub fn pull(&self, n: u8) -> Pull {
        self.get(n).map_or(Pull::None, |p| p.pull)
    }

    /// Whether pin `n` is asserted as of the last accepted word, with its
    /// `active` level already applied.
    #[must_use]
    pub fn asserted(&self, n: u8) -> bool {
        self.get(n).is_some_and(|p| self.is_asserted(p))
    }

    /// Feed the raw port word, bit 0 being pin 1, and get back which input pins
    /// changed. A word must hold still for [`Self::debounce_us`] before it is
    /// accepted; `now_us` is the monotonic count
    /// [`crate::anim::Animator::tick`] takes.
    pub fn feed(&mut self, bits: u32, now_us: u64) -> Changed {
        // Outputs are masked off: reading one back would report the display's
        // own doing as if the car had done it.
        let bits = bits & self.inputs_mask();
        if !self.seen {
            // The first word is the port as found, not a change from an
            // imagined all-low one: a car parked with its lights on must not
            // look like somebody just turned them on.
            self.seen = true;
            self.settled = bits;
            self.pending = bits;
            self.since_us = now_us;
            return Changed::default();
        }
        if bits != self.pending {
            self.pending = bits;
            self.since_us = now_us;
            return Changed::default();
        }
        if bits == self.settled {
            return Changed::default();
        }
        // `saturating_sub` so a clock that wrapped backwards accepts the
        // change rather than holding the dash stale until it catches up.
        if now_us.saturating_sub(self.since_us) < self.debounce_us {
            return Changed::default();
        }
        let changed = self.settled ^ bits;
        self.settled = bits;
        Changed(changed)
    }

    /// The boot sweep's word to drive the port with, or `None` once it is over
    /// or the rig asked for none. It runs locally, before anything is on the
    /// bus, because it is a check of this display's own bulbs.
    #[must_use]
    pub fn sweep(&self, now_us: u64, started_us: u64) -> Option<u32> {
        if self.sweep.is_empty() || self.sweep_step_us == 0 {
            return None;
        }
        let step = now_us.saturating_sub(started_us) / self.sweep_step_us;
        let at = usize::try_from(step).ok()?;
        let pin = self.sweep.get(at)?;
        Some(1 << (pin - 1))
    }

    /// How long a full boot sweep takes.
    #[must_use]
    pub fn sweep_us(&self) -> u64 {
        self.sweep_step_us * self.sweep.len() as u64
    }

    /// The pins the boot sweep walks, in order.
    #[must_use]
    pub fn sweep_pins(&self) -> &[u8] {
        &self.sweep
    }

    /// The gauge ids a node must subscribe to for its output pins to work: the
    /// indicator banks and each threshold's source. Allocates, so call it at
    /// subscription setup, not per frame.
    #[must_use]
    pub fn wanted(&self) -> Vec<u8> {
        let drives_a_lamp = self
            .pins
            .iter()
            .any(|p| p.dir == Dir::Out && matches!(p.what, What::Lamp(_)));
        let mut wanted = if drives_a_lamp {
            alloc::vec![
                cogware_can::INDICATORS1.id as u8,
                cogware_can::INDICATORS2.id as u8,
            ]
        } else {
            Vec::new()
        };
        for p in &self.pins {
            if p.dir == Dir::Out
                && let What::Threshold(threshold) = &p.what
                && let Ok(id) = u8::try_from(threshold.gauge.id)
                && !wanted.contains(&id)
            {
                wanted.push(id);
            }
        }
        wanted
    }

    /// What the output pins should be driven to, as a word shaped like the one
    /// [`Self::feed`] takes. These are logical commands read from the gauge
    /// table: `active` is not applied, and a lamp or reading the bus has never
    /// sent is off.
    #[must_use]
    pub fn outputs(&self) -> u32 {
        let mut out = 0;
        for p in &self.pins {
            if p.dir != Dir::Out {
                continue;
            }
            let on = match &p.what {
                What::Lamp(ind) => cogware_can::indicators::get(*ind),
                What::Threshold(threshold) => threshold
                    .gauge
                    .as_f32()
                    .is_some_and(|reading| threshold.matches(reading)),
                What::Press(_) => false,
            };
            if on {
                out |= p.mask();
            }
        }
        out
    }

    /// Forget the port, so the next word read is the port as found rather than
    /// news.
    pub fn reset(&mut self) {
        self.seen = false;
        self.settled = 0;
        self.pending = 0;
    }

    /// The tell-tales this display can report, for a firmware building its
    /// first message to the master.
    pub fn reported(&self) -> impl Iterator<Item = Indicator> + '_ {
        self.pins
            .iter()
            .filter(|p| p.dir == Dir::In)
            .filter_map(Pin::indicator)
    }

    /// Every input tell-tale and its state, as
    /// [`cogware_can::bus::BusView::report_lamps`] takes them. For the first
    /// message after a boot or a bus drop, when there is no "changed" to speak
    /// of.
    pub fn lamp_states(&self) -> impl Iterator<Item = (Indicator, bool)> + '_ {
        self.pins
            .iter()
            .filter(|p| p.dir == Dir::In)
            .filter_map(|p| p.indicator().map(|i| (i, self.is_asserted(p))))
    }

    /// Whether `pin` is asserted in the last accepted word.
    fn is_asserted(&self, pin: &Pin) -> bool {
        pin.active.asserted(self.settled & pin.mask() != 0)
    }

    /// The bits of the port that are inputs.
    fn inputs_mask(&self) -> u32 {
        let all = if self.count >= MAX_PINS {
            u32::MAX
        } else {
            (1u32 << self.count) - 1
        };
        let outputs: u32 = self
            .pins
            .iter()
            .filter(|p| p.dir == Dir::Out)
            .map(Pin::mask)
            .fold(0, |a, b| a | b);
        all & !outputs
    }
}

/// Why a display's pins could not be used.
///
/// Not `Eq`: it carries a [`crate::scene::BuildError`], which is not.
#[derive(Clone, Debug, PartialEq)]
pub enum PinError {
    /// `gpio` was not a count, or was over [`MAX_PINS`].
    BadCount,
    /// `pins` was not an array, or an entry was not an object.
    BadList,
    /// A pin entry had no `pin` number, or one outside 1..=`gpio`, or
    /// `boot_sweep` named something other than a mapped output.
    BadPin(i64),
    /// Two entries claimed one pin, or `boot_sweep` listed one twice.
    Duplicate(u8),
    /// A pin field had an invalid name, type or non-finite numeric value.
    BadField {
        /// The field that was unusable.
        field: &'static str,
    },
    /// A pin did not name exactly one of `indicator`, `action` and `gauge`.
    NotWired(u8),
    /// `indicator` named a tell-tale the bus spec does not have.
    UnknownIndicator(String),
    /// `gauge` named a reading the bus spec does not have.
    UnknownGauge(String),
    /// An indicator bank was used as a numeric reading.
    NotNumericGauge(String),
    /// A gauge's CAN ID does not fit the subscription protocol.
    BadGaugeId(u16),
    /// A comparison was supplied without a `gauge`.
    MissingGauge(u8),
    /// A gauge did not have exactly one comparison field.
    BadComparison(u8),
    /// An input named a gauge, which can only command an output.
    InputGauge(u8),
    /// An `action` could not be read; the scene builder says why.
    BadAction(crate::scene::BuildError),
    /// An output named an `action`, which has nothing for a pin to read.
    OutputAction(u8),
    /// A pin's `page` action named no pager. A pin is not in the tree, so there
    /// is no nearest one to mean.
    NoPager(u8),
}

#[cfg(test)]
mod tests;
