// SPDX-License-Identifier: GPL-3.0-only
//! Watching the car: what it says about itself, live.
//!
//! Once a second the server sends its status, the gauges it holds a value for
//! and each display's drawing report to whatever link is attached. They are
//! ordinary frames, so a reading is taken the same way over every link, which
//! is how a fault on only one of them gets told apart.

use std::time::{Duration, Instant};

use cogware_can::bus::Health;
use cogware_can::wire::{
    self, KIND_HEALTH, KIND_PING, KIND_READINGS, KIND_STATUS, Readings, Sample, Status,
};

use super::{Error, Transport};

/// How often to nudge the server, which also sends on its own timer. The
/// nudge is for the moment after connecting, when a second's wait for the
/// first reading would look like a dead link.
const ASK_EVERY: Duration = Duration::from_millis(500);

/// How long without a word before the car is called silent.
const QUIET_FOR: Duration = Duration::from_secs(3);

/// What the car says about one gauge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// A raw count, in the gauge's own fixed point.
    Value(i32),
    /// Nothing is filling this channel: the car sent `NO_DATA` for it, or did
    /// not mention it, which means the same since it reports every gauge it
    /// holds a value for.
    NoData,
}

/// A live view of the car.
pub struct Watch {
    latest: Option<Status>,
    at: Option<Instant>,
    /// The set being assembled, shown only once its last part has arrived.
    pending: Vec<Sample>,
    building: bool,
    next_part: u8,
    /// Every gauge the car last reported. Replaced whole, so a gauge that
    /// stops being sent does not linger at its last value.
    gauges: Vec<Sample>,
    gauges_at: Option<Instant>,
    /// What each node last said about its own drawing. Never aged out: a node
    /// gone quiet is shown stale, because that is a different fault from one
    /// that was never there.
    health: Vec<(u8, Health, Instant)>,
    asked: Instant,
    incoming: Vec<u8>,
    decoder: wire::Decoder,
}

impl Default for Watch {
    fn default() -> Self {
        Self::new()
    }
}

impl Watch {
    /// A view that has heard nothing yet.
    pub fn new() -> Self {
        Self {
            latest: None,
            at: None,
            gauges: Vec::new(),
            gauges_at: None,
            pending: Vec::new(),
            building: false,
            health: Vec::new(),
            next_part: 0,
            // Far enough back that the first step asks at once.
            asked: Instant::now() - ASK_EVERY,
            incoming: Vec::new(),
            decoder: wire::Decoder::new(),
        }
    }

    /// The last reading, and how long ago it came.
    pub fn latest(&self) -> Option<(Status, Duration)> {
        let status = self.latest?;
        Some((status, self.at?.elapsed()))
    }

    /// Take one part of a set of readings: part zero starts a set and the
    /// part marked last publishes it. A part out of order discards the set,
    /// because half a set would read as gauges that had stopped.
    fn part(&mut self, len: usize) {
        let payload = &self.decoder.payload()[..len];
        let Some(header) = Readings::decode(payload) else {
            return;
        };
        if header.part == 0 {
            self.pending.clear();
            self.building = true;
        } else if !self.building || header.part != self.next_part {
            self.building = false;
            return;
        }
        self.pending.extend(wire::samples(payload));
        self.next_part = header.part.wrapping_add(1);
        if header.last {
            self.building = false;
            core::mem::swap(&mut self.gauges, &mut self.pending);
            self.pending.clear();
            self.gauges_at = Some(Instant::now());
        }
    }

    /// What the car said about one gauge, absence included.
    pub fn reading(&self, id: u16) -> Reading {
        match self.gauges.iter().find(|s| s.id == id) {
            Some(s) if s.raw != cogware_can::NO_DATA => Reading::Value(s.raw),
            _ => Reading::NoData,
        }
    }

    /// How many gauges the car is currently holding a value for.
    pub fn live_gauges(&self) -> usize {
        // Counted the way `reading` answers, so the total at the top of the
        // panel and the rows under it cannot disagree.
        self.gauges
            .iter()
            .filter(|s| s.raw != cogware_can::NO_DATA)
            .count()
    }

    /// True once the car has sent a set of readings, however empty: an empty
    /// set is an answer, unlike never having heard one.
    pub fn has_readings(&self) -> bool {
        self.gauges_at.is_some()
    }

    /// True if the car answered and has since said nothing for long enough to
    /// call it silent. False for a car never heard from.
    pub fn silent(&self) -> bool {
        self.at.is_some_and(|at| at.elapsed() > QUIET_FOR)
    }

    /// What each node last reported about its own drawing and when, in the
    /// order the nodes were first heard.
    #[must_use]
    pub fn health(&self) -> &[(u8, Health, Instant)] {
        &self.health
    }

    /// Take whatever has arrived, and ask again if it is time.
    pub fn step(&mut self, link: &mut dyn Transport) -> Result<(), Error> {
        link.poll(&mut self.incoming)?;
        for byte in std::mem::take(&mut self.incoming) {
            let Some((kind, len)) = self.decoder.push(byte) else {
                continue;
            };
            match kind {
                KIND_STATUS => {
                    if let Some(status) = Status::decode(&self.decoder.payload()[..len]) {
                        self.latest = Some(status);
                        self.at = Some(Instant::now());
                    }
                }
                KIND_READINGS => self.part(len),
                KIND_HEALTH => {
                    let payload = &self.decoder.payload()[..len];
                    if let (Some(&node), Some(health)) = (
                        payload.first(),
                        Health::decode(payload.get(1..).unwrap_or(&[])),
                    ) {
                        match self.health.iter_mut().find(|(n, _, _)| *n == node) {
                            Some(slot) => *slot = (node, health, Instant::now()),
                            None => self.health.push((node, health, Instant::now())),
                        }
                    }
                }
                // Transfer reports pass here too while a push shares the
                // link; they belong to the push.
                _ => {}
            }
        }
        if self.asked.elapsed() >= ASK_EVERY {
            self.asked = Instant::now();
            let mut frame = [0u8; wire::MAX_FRAME];
            if let Some(n) = wire::encode(KIND_PING, &[], &mut frame) {
                // A refused nudge is not an error: the car sends on its own
                // timer anyway.
                let _ = link.send(&frame[..n]);
            }
        }
        Ok(())
    }
}

/// How long a car has been running, as hours, minutes and seconds.
pub fn uptime(ms: u32) -> String {
    let secs = ms / 1000;
    let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
    if h > 0 {
        format!("{h}h {m:02}m {s:02}s")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

#[cfg(test)]
mod tests;
