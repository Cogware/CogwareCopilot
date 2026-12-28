// SPDX-License-Identifier: GPL-3.0-only
//! Turning a touch panel's stream of points into gestures.
//!
//! The crate owns no input device: a host reads its panel and pushes [`Touch`]
//! samples into a [`Recognizer`], the one tap-or-swipe state machine every
//! display shares. There is no long press, because detecting a hold needs a
//! clock poll of its own and nothing in the format asks for one.
//!
//! ```ignore
//! let mut touch = Recognizer::new();                 // once
//! if let Some(g) = touch.feed(panel.read(now_us)) {  // per sample
//!     if let Some(event) = scene.touch(g) { /* act on it */ }
//! }
//! ```

use crate::Point;

/// Where a touch is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The finger has just landed.
    Down,
    /// It is still down and has moved.
    Move,
    /// It has lifted.
    Up,
    /// The panel or the host has abandoned this touch. Distinct from `Up`
    /// because an abandoned touch must never fire whatever it was over.
    Cancel,
}

/// One sample from a touch panel. Single touch only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touch {
    /// Where the finger is, in screen coordinates.
    pub point: Point,
    /// What just happened to it.
    pub phase: Phase,
    /// The host's monotonic microsecond count, as [`crate::anim`] uses.
    pub at_us: u64,
}

impl Touch {
    /// A sample, for a host building one per panel read.
    #[must_use]
    pub const fn new(point: Point, phase: Phase, at_us: u64) -> Self {
        Self {
            point,
            phase,
            at_us,
        }
    }
}

/// Which way a swipe went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// Towards smaller x.
    Left,
    /// Towards larger x.
    Right,
    /// Towards smaller y.
    Up,
    /// Towards larger y.
    Down,
}

impl Dir {
    /// The axis this direction runs along.
    #[must_use]
    pub const fn axis(self) -> Axis {
        match self {
            Dir::Left | Dir::Right => Axis::Horizontal,
            Dir::Up | Dir::Down => Axis::Vertical,
        }
    }

    /// Whether a swipe this way brings the *next* page on: left and up do,
    /// right and down go back. The finger drags the current page away and the
    /// next one follows it in.
    #[must_use]
    pub const fn advances(self) -> bool {
        matches!(self, Dir::Left | Dir::Up)
    }

    /// The name a scene file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Dir::Left => "left",
            Dir::Right => "right",
            Dir::Up => "up",
            Dir::Down => "down",
        }
    }
}

/// Which way a thing is laid out, and therefore which swipes move it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    /// Left and right.
    #[default]
    Horizontal,
    /// Up and down.
    Vertical,
}

impl Axis {
    /// Parse the name a scene file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "horizontal" => Some(Self::Horizontal),
            "vertical" => Some(Self::Vertical),
            _ => None,
        }
    }

    /// The name a scene file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
        }
    }
}

/// What the recogniser made of a touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// A finger has landed here. For lighting a widget under the finger;
    /// nothing should act on it, because the finger may still slide off.
    Press(Point),
    /// A finger landed and lifted without going anywhere.
    Tap(Point),
    /// A finger travelled far enough, in one direction, to mean it.
    Swipe {
        /// Where it landed. This is what decides *what* was swiped, because
        /// it is the only point the finger was certainly over.
        from: Point,
        /// Where it lifted.
        to: Point,
        /// The dominant direction of travel.
        dir: Dir,
    },
    /// A finger has rested where it landed for [`Limits::hold_us`], and again
    /// every [`Limits::repeat_us`] it stays: for a stepper that keeps
    /// stepping while it is held. Such a touch ends in a `Release`.
    Hold(Point),
    /// The finger is off the panel and nothing fired: a cancel, a hold, or a
    /// drag that was neither a tap nor a swipe. A `Tap` or a `Swipe` ends its
    /// touch itself and no `Release` follows it.
    Release(Point),
}

/// How far a finger may stray, and how long it may linger, before a touch
/// stops being a tap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Pixels of travel a tap is allowed. Not zero: nobody lands on a panel and
    /// lifts off the same pixel.
    pub slop: u32,
    /// Pixels of travel a swipe needs. Comfortably above `slop`, so a sloppy
    /// tap can never be mistaken for a short swipe.
    pub swipe: u32,
    /// Microseconds after which a touch that has not moved is no longer a
    /// tap. A finger resting on the panel is not pressing a button.
    pub hold_us: u64,
    /// Microseconds between one [`Gesture::Hold`] and the next.
    pub repeat_us: u64,
}

impl Default for Limits {
    /// Thresholds for a panel prodded with a finger while driving, in pixels
    /// because the crate is never told how big the panel is.
    fn default() -> Self {
        Self {
            slop: 8,
            swipe: 40,
            hold_us: 700_000,
            repeat_us: 120_000,
        }
    }
}

/// The state of one finger, between its down and its up.
#[derive(Clone, Copy, Debug)]
struct Down {
    from: Point,
    at_us: u64,
    /// Whether the finger has ever been further than `slop` from `from`.
    ///
    /// Sticky: a finger that swings out and comes back has still moved, and
    /// treating the return trip as a tap would fire whatever it landed on.
    strayed: bool,
    /// When the last [`Gesture::Hold`] was given, once one has been.
    held_at: Option<u64>,
}

/// A touch panel's samples in, gestures out.
///
/// Holds one finger's worth of state and no allocation, so a display can own
/// one in a static.
#[derive(Clone, Copy, Debug, Default)]
pub struct Recognizer {
    limits: Limits,
    down: Option<Down>,
}

impl Recognizer {
    /// A recogniser with the default [`Limits`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            limits: Limits::default(),
            down: None,
        }
    }

    /// A recogniser with thresholds of your own, for a panel whose pixels are
    /// a different size from the one the defaults were chosen on.
    #[must_use]
    pub const fn with_limits(limits: Limits) -> Self {
        Self { limits, down: None }
    }

    /// The thresholds in force.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// Whether a finger is currently down.
    #[must_use]
    pub const fn is_down(&self) -> bool {
        self.down.is_some()
    }

    /// Forget the touch in progress without emitting anything. A host that
    /// still has a scene to notify should feed [`Phase::Cancel`] instead, so
    /// the press gets its matching release.
    pub fn forget(&mut self) {
        self.down = None;
    }

    /// Feed one sample, and get back what it meant: at most one gesture per
    /// sample. The `Up` that completes a tap or a swipe returns that gesture,
    /// and the release is implied.
    pub fn feed(&mut self, touch: Touch) -> Option<Gesture> {
        match touch.phase {
            Phase::Down => {
                // A second down with no up between is a panel glitch or a
                // second finger. Take the new one: the alternative is a
                // recogniser stuck on a finger that is no longer there.
                self.down = Some(Down {
                    from: touch.point,
                    at_us: touch.at_us,
                    strayed: false,
                    held_at: None,
                });
                Some(Gesture::Press(touch.point))
            }
            Phase::Move => {
                let down = self.down.as_mut()?;
                if !down.strayed && travel(down.from, touch.point) > self.limits.slop {
                    down.strayed = true;
                }
                // `saturating_sub`, as below: a clock that jumped backwards
                // must not make a hold of a finger that has only just landed.
                let due = match down.held_at {
                    None => touch.at_us.saturating_sub(down.at_us) >= self.limits.hold_us,
                    Some(last) => touch.at_us.saturating_sub(last) >= self.limits.repeat_us,
                };
                if down.strayed || !due {
                    return None;
                }
                down.held_at = Some(touch.at_us);
                Some(Gesture::Hold(down.from))
            }
            Phase::Up => {
                let down = self.down.take()?;
                let strayed = down.strayed || travel(down.from, touch.point) > self.limits.slop;
                // A swipe is judged on the whole journey, a tap on whether
                // there was one at all.
                if let Some(dir) = direction(down.from, touch.point, self.limits.swipe) {
                    return Some(Gesture::Swipe {
                        from: down.from,
                        to: touch.point,
                        dir,
                    });
                }
                // `saturating_sub`, because a host whose clock jumped
                // backwards should get a tap, not a touch that can never be
                // one again.
                let held = touch.at_us.saturating_sub(down.at_us);
                if !strayed && held < self.limits.hold_us {
                    Some(Gesture::Tap(down.from))
                } else {
                    Some(Gesture::Release(touch.point))
                }
            }
            Phase::Cancel => {
                // Released, never fired. Whatever was lit goes out and
                // nothing happens, which is the whole point of a cancel.
                self.down.take()?;
                Some(Gesture::Release(touch.point))
            }
        }
    }
}

/// How far apart two points are, as the larger of the two axis distances.
/// Chebyshev rather than Euclidean, because it needs no square root.
fn travel(a: Point, b: Point) -> u32 {
    let dx = b.x.saturating_sub(a.x).unsigned_abs();
    let dy = b.y.saturating_sub(a.y).unsigned_abs();
    dx.max(dy)
}

/// The direction from `a` to `b`, if it went at least `min` pixels along one
/// axis and that axis beat the other outright. A diagonal drag is therefore no
/// swipe at all.
fn direction(a: Point, b: Point, min: u32) -> Option<Dir> {
    let dx = b.x.saturating_sub(a.x);
    let dy = b.y.saturating_sub(a.y);
    let (ax, ay) = (dx.unsigned_abs(), dy.unsigned_abs());
    if ax >= min && ax > ay {
        Some(if dx > 0 { Dir::Right } else { Dir::Left })
    } else if ay >= min && ay > ax {
        Some(if dy > 0 { Dir::Down } else { Dir::Up })
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
