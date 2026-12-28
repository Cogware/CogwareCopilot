// SPDX-License-Identifier: GPL-3.0-only
//! Values that change over time.
//!
//! An animation binds one numeric property of one widget to a curve between
//! two endpoints, and [`Animator::tick`] advances them all and marks what
//! moved. Time is a monotonic microsecond count the caller passes in, because
//! there is no portable clock and a test needs to pass whatever number it
//! likes. Elapsed time is stored rather than a start instant, so a stall costs
//! one clamped frame of motion instead of teleporting the animation forward.

use crate::Rect;
use crate::asset::gif::DEFAULT_DELAY_US;
use crate::widget::{Kind, NodeId, Tree};

mod ease;
pub use ease::Easing;

/// What happens when an animation reaches its end.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum Repeat {
    /// Stop at the end value.
    #[default]
    Once,
    /// Jump back to the start and run again.
    Loop,
    /// Run backwards, then forwards, forever.
    PingPong,
}

impl Repeat {
    /// Parse the name a scene file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "once" => Some(Self::Once),
            "loop" => Some(Self::Loop),
            "ping_pong" | "pingpong" => Some(Self::PingPong),
            _ => None,
        }
    }
}

/// Which property of a widget an animation drives. A closed set, because the
/// scene format has to name them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Property {
    /// The fraction a gauge widget shows: a bar, arc, needle, segbar or led.
    BarValue,
    /// The node's x position, in its parent's coordinates.
    X,
    /// The node's y position.
    Y,
    /// The node's width.
    Width,
    /// The node's height.
    Height,
}

impl Property {
    /// Parse the name a scene file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "value" => Some(Self::BarValue),
            "x" => Some(Self::X),
            "y" => Some(Self::Y),
            "width" => Some(Self::Width),
            "height" => Some(Self::Height),
            _ => None,
        }
    }
}

/// One animated property of one widget.
#[derive(Clone, Copy, Debug)]
pub struct Animation {
    /// The widget this drives.
    pub node: NodeId,
    /// Which of its properties.
    pub property: Property,
    /// Value at the start of a run.
    pub from: f32,
    /// Value at the end of a run.
    pub to: f32,
    /// How long one run takes, in microseconds. Never zero.
    pub duration_us: u64,
    /// The shape of the motion.
    pub easing: Easing,
    /// What happens at the end.
    pub repeat: Repeat,
    /// How far into the current run we are.
    elapsed_us: u64,
    /// Whether a ping-pong run is currently going backwards.
    reversed: bool,
    /// Whether a `Once` animation has finished.
    done: bool,
}

impl Animation {
    /// A new animation, at the start of its first run. A `duration_ms` of zero
    /// is raised to one millisecond rather than dividing by zero.
    #[must_use]
    pub fn new(
        node: NodeId,
        property: Property,
        from: f32,
        to: f32,
        duration_ms: u32,
        easing: Easing,
        repeat: Repeat,
    ) -> Self {
        Self {
            node,
            property,
            from,
            to,
            duration_us: u64::from(duration_ms.max(1)) * 1_000,
            easing,
            repeat,
            elapsed_us: 0,
            reversed: false,
            done: false,
        }
    }

    /// Whether this animation will never change again.
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        self.done
    }

    /// The value this animation currently holds.
    #[must_use]
    pub fn value(&self) -> f32 {
        // `duration_us` is never zero, so this division is always defined.
        let t = self.elapsed_us as f32 / self.duration_us as f32;
        let t = if self.reversed { 1.0 - t } else { t };
        let p = self.easing.apply(t);
        self.from + (self.to - self.from) * p
    }

    /// Advance by `delta_us` and report whether the value changed.
    fn advance(&mut self, delta_us: u64) -> bool {
        if self.done {
            return false;
        }
        let before = self.value();
        self.elapsed_us = self.elapsed_us.saturating_add(delta_us);

        while self.elapsed_us >= self.duration_us {
            match self.repeat {
                Repeat::Once => {
                    self.elapsed_us = self.duration_us;
                    self.done = true;
                    break;
                }
                Repeat::Loop => self.elapsed_us -= self.duration_us,
                Repeat::PingPong => {
                    self.elapsed_us -= self.duration_us;
                    self.reversed = !self.reversed;
                }
            }
        }
        // Comparing values rather than time is what keeps a slow animation
        // from marking a rectangle dirty on every frame while rounding to the
        // same pixel.
        before != self.value()
    }
}

/// Every animation in a scene, advanced together.
#[derive(Clone, Debug, Default)]
pub struct Animator {
    anims: alloc::vec::Vec<Animation>,
    last_us: Option<u64>,
}

/// Longest step a single tick may apply, in microseconds. A stall then costs
/// one frame of motion instead of teleporting every gauge.
pub const MAX_STEP_US: u64 = 100_000;

impl Animator {
    /// An empty animator.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            anims: alloc::vec::Vec::new(),
            last_us: None,
        }
    }

    /// Hand an animation to the animator to drive.
    pub fn push(&mut self, anim: Animation) {
        self.anims.push(anim);
    }

    /// Finish and forget every position animation on `node`, leaving it
    /// where they were taking it.
    pub fn settle(&mut self, tree: &mut Tree, node: NodeId) {
        self.anims.retain(|anim| {
            let moves = matches!(anim.property, Property::X | Property::Y);
            if anim.node != node || !moves {
                return true;
            }
            apply(tree, node, anim.property, anim.to);
            false
        });
    }

    /// How many animations are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.anims.len()
    }

    /// Whether there are no animations.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.anims.is_empty()
    }

    /// Whether every animation has finished.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.anims.iter().all(Animation::is_finished)
    }

    /// Advance every animation to `now_us`, a monotonic microsecond count, and
    /// apply the results to `tree`. The first call only establishes the
    /// baseline, so a scene loaded at an arbitrary clock value does not jump.
    /// The distance gauges are carried on to `now_us` as well, for a counter
    /// bound to one to roll by.
    pub fn tick(&mut self, tree: &mut Tree, now_us: u64) {
        // A distance crosses the bus in counts a wheel would jump between,
        // and carrying it from one to the next is motion on this clock like
        // any other. Here rather than in the host, which hands the clock to
        // nothing else.
        cogware_can::odo::follow(now_us);
        let delta = match self.last_us {
            None => 0,
            // Saturating, not wrapping: a clock that goes backwards is a bug
            // somewhere else, and freezing is a better response than running
            // every animation through an enormous delta.
            Some(last) => now_us.saturating_sub(last).min(MAX_STEP_US),
        };
        self.last_us = Some(now_us);
        if delta == 0 {
            return;
        }

        for anim in &mut self.anims {
            if anim.advance(delta) {
                apply(tree, anim.node, anim.property, anim.value());
            }
        }
    }
}

/// Write one animated value into the tree, through the setters that mark damage.
fn apply(tree: &mut Tree, node: NodeId, property: Property, value: f32) {
    let Some(current) = tree.get(node) else {
        return;
    };
    let r = current.rect;
    let rect = match property {
        Property::BarValue => {
            // Through the setter a binding uses, so a dial sweeps on a desk
            // as it does on the bus and repaints only what moved. A tracking
            // chart is left alone: every tick would be a sample, and the
            // trace one of the clock.
            if !current.kind.tracks() {
                tree.set_reading(node, value);
            }
            return;
        }
        Property::X => Rect::new(value as i32, r.top(), r.size.w, r.size.h),
        Property::Y => Rect::new(r.left(), value as i32, r.size.w, r.size.h),
        Property::Width => Rect::new(r.left(), r.top(), value.max(0.0) as u32, r.size.h),
        Property::Height => Rect::new(r.left(), r.top(), r.size.w, value.max(0.0) as u32),
    };
    tree.set_rect(node, rect);
}

/// Every node id in `tree`, lowest first.
fn node_ids(tree: &Tree) -> impl Iterator<Item = NodeId> + use<> {
    (0..tree.len()).filter_map(|i| u32::try_from(i).ok().map(NodeId))
}

/// Step every tracking chart's trace along by `delta_us`. A chart with no
/// `period_ms` samples on its readings instead and is left alone.
pub fn tick_charts(tree: &mut Tree, delta_us: u64) {
    for id in node_ids(tree) {
        let Some(node) = tree.get(id) else { continue };
        let Kind::Chart {
            history,
            period_ms,
            elapsed_us,
            ..
        } = node.kind
        else {
            continue;
        };
        if period_ms == 0 || history == 0 {
            continue;
        }
        let period = u64::from(period_ms).saturating_mul(1_000);
        let mut acc = elapsed_us.saturating_add(delta_us);

        let mut kind = node.kind.clone();
        let Kind::Chart {
            values, elapsed_us, ..
        } = &mut kind
        else {
            continue;
        };
        // Bounded by the window, so a host coming back from a long stall
        // steps the trace across at most once rather than walking thousands
        // of samples it would immediately drop again.
        let mut steps = 0;
        while acc >= period && steps < history {
            acc -= period;
            steps += 1;
            // The new slot starts where the last sample left off: nothing has
            // been read yet, and a trace that dropped to zero between samples
            // would be a trace of the clock rather than of the gauge.
            values.push(values.last().copied().unwrap_or(0.0));
        }
        if steps > 0 {
            let excess = values.len().saturating_sub(history as usize);
            values.drain(..excess);
        }
        // Written back even when only the clock moved, or a chart slower than
        // the frame rate would never reach its period.
        *elapsed_us = acc;
        tree.set_kind(id, kind);
    }
}

/// Advance every playing [`Kind::Anim`] widget in `tree` by `delta_us`,
/// stepping through the frame delays its file gave.
///
/// [`Kind::Anim`]: crate::widget::Kind::Anim
pub fn tick_playback(tree: &mut Tree, anims: &crate::asset::AnimTable, delta_us: u64) {
    for id in node_ids(tree) {
        let Some(node) = tree.get(id) else { continue };
        let Kind::Anim {
            anim,
            frame,
            playing: true,
            speed,
            elapsed_us,
        } = node.kind
        else {
            continue;
        };
        let Some(a) = anims.get(anim) else { continue };
        if a.frames.is_empty() || speed == 0.0 || !speed.is_finite() {
            continue;
        }

        // Scaling the elapsed time rather than the delay keeps the file's own
        // per-frame timing intact: a GIF whose frames have different delays
        // still plays with those proportions at any speed.
        let scaled = (delta_us as f64 * f64::from(speed.abs())) as u64;
        let mut acc = elapsed_us.saturating_add(scaled);
        let mut idx = frame as usize;
        let backwards = speed < 0.0;

        // Bounded by the frame count, so a large accumulated time advances at
        // most one full cycle rather than walking thousands of frames.
        for _ in 0..a.frames.len() {
            let delay = a
                .frames
                .get(idx)
                .map_or(DEFAULT_DELAY_US, |f| f.delay_us)
                .max(1);
            if acc < delay {
                break;
            }
            acc -= delay;
            idx = if backwards {
                idx.checked_sub(1).unwrap_or(a.frames.len() - 1)
            } else {
                (idx + 1) % a.frames.len()
            };
        }

        if idx as u32 != frame || acc != elapsed_us {
            tree.set_kind(
                id,
                Kind::Anim {
                    anim,
                    frame: idx as u32,
                    playing: true,
                    speed,
                    elapsed_us: acc,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod cast_tests;
