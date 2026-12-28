// SPDX-License-Identifier: GPL-3.0-only
//! How far a dial's pointer reaches about its pivot.
//!
//! Shared by the renderer and the damage tracker: a pointer with a tail, a
//! wide blade or a picture sweeps more glass than a thin stroke to the rim,
//! and a tracker that guessed at how much would leave the end of the tail
//! behind as it turned.

use super::NeedleShape;

/// The box a pointer fills in its own frame, in pixels: along the pointer
/// from the pivot, and to either side of its centre line.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pointer {
    /// Where it starts along its length. Negative is behind the pivot.
    pub from: f32,
    /// Where it ends.
    pub to: f32,
    /// How far it reaches to either side of the line through the pivot.
    pub half: f32,
    /// How far to the right of that line the middle of its box sits, which
    /// is nowhere unless a picture's pivot is off its centre.
    pub offset: f32,
}

/// The nearest a picture's pivot may be to its top edge, as a fraction of
/// its height: at the very top the picture would have no length to reach
/// the tip with.
const PIVOT_FLOOR: f32 = 0.02;

impl Pointer {
    /// The reach of a pointer on a dial of `radius`.
    #[must_use]
    #[allow(clippy::too_many_arguments)] // Each is one field of the needle.
    pub fn of(
        radius: i32,
        shape: NeedleShape,
        width: u32,
        tip: u32,
        tail: u32,
        inset: u32,
        length: u32,
        points: &[(f32, f32)],
        pivot: Option<(f32, f32)>,
    ) -> Self {
        let to = if length == 0 {
            radius.max(0) as f32
        } else {
            length as f32
        };
        // A pointer that starts out from the pivot has nothing behind it.
        let from = if inset > 0 {
            (inset as f32).min(to)
        } else {
            -(tail as f32)
        };
        let width = width.max(1) as f32;
        let plain = |half: f32| Self {
            from,
            to,
            half,
            offset: 0.0,
        };
        match shape {
            NeedleShape::Bar => plain(width / 2.0),
            NeedleShape::Taper => plain(width.max(tip as f32) / 2.0),
            NeedleShape::Image => match pivot {
                Some((across, down)) if !across.is_nan() && !down.is_nan() => {
                    // The tip is `to` from the pivot and the pivot is `down`
                    // of the way from the top, so the whole picture is this
                    // long and whatever is left over is behind the pivot.
                    let down = down.clamp(PIVOT_FLOOR, 1.0);
                    let offset = (0.5 - across.clamp(0.0, 1.0)) * width;
                    Self {
                        from: to - to / down,
                        to,
                        half: offset.abs() + width / 2.0,
                        offset,
                    }
                }
                _ => plain(width / 2.0),
            },
            NeedleShape::Points => {
                // The outline is in fractions of the length and says for
                // itself how far it goes; a stray NaN reaches nowhere.
                let mut reach = Self {
                    from: 0.0,
                    to: 0.0,
                    half: 0.0,
                    offset: 0.0,
                };
                for &(along, across) in points {
                    if along.is_nan() || across.is_nan() {
                        continue;
                    }
                    let (along, across) = (
                        along.clamp(-OUTLINE_REACH, OUTLINE_REACH),
                        across.clamp(-OUTLINE_REACH, OUTLINE_REACH),
                    );
                    reach.from = reach.from.min(along * to);
                    reach.to = reach.to.max(along * to);
                    reach.half = reach.half.max((across * to).abs());
                }
                reach
            }
        }
    }
}

/// The furthest an outline point may sit from the pivot, in lengths: enough
/// for any tail or blade, and a bound on what one mistyped number can sweep.
pub const OUTLINE_REACH: f32 = 4.0;
