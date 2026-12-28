// SPDX-License-Identifier: GPL-3.0-only
//! Easing curves.
//!
//! All polynomial. `core` has no `sin`, `powf` or `sqrt`, so the usual
//! sinusoidal and exponential easings are simply not available without
//! pulling in libm — and for a gauge sweeping between two readings the
//! quadratic and cubic curves are indistinguishable from them anyway.

/// How a value moves between its endpoints over an animation's run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum Easing {
    /// Constant rate: progress tracks time one-for-one.
    #[default]
    Linear,

    /// Slow to start, quadratic.
    InQuad,

    /// Slow to stop, quadratic.
    OutQuad,

    /// Slow at both ends, quadratic.
    InOutQuad,

    /// Slow to start, cubic: a longer hold than [`Self::InQuad`].
    InCubic,

    /// Slow to stop, cubic.
    OutCubic,

    /// Slow at both ends, cubic.
    InOutCubic,

    /// Holds the start value until the very end, then jumps: for a change that
    /// should not animate.
    Step,
}

impl Easing {
    /// Map a normalised time `t` to a normalised progress.
    ///
    /// `t` is clamped to `0.0..=1.0` and NaN becomes `0.0`, so the result is
    /// always in range.
    pub fn apply(self, t: f32) -> f32 {
        // NaN has to be caught before the clamp, not by it: `f32::clamp`
        // propagates NaN rather than pinning it to a bound, and a NaN here
        // would interpolate to a NaN value and make a gauge vanish.
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };

        match self {
            Easing::Linear => t,
            Easing::InQuad => t * t,
            Easing::OutQuad => {
                let u = 1.0 - t;
                1.0 - u * u
            }
            Easing::InOutQuad => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    let u = -2.0 * t + 2.0;
                    1.0 - u * u / 2.0
                }
            }
            Easing::InCubic => t * t * t,
            Easing::OutCubic => {
                let u = 1.0 - t;
                1.0 - u * u * u
            }
            Easing::InOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    let u = -2.0 * t + 2.0;
                    1.0 - u * u * u / 2.0
                }
            }
            Easing::Step => {
                if t < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
        }
    }

    /// Parse the name a scene file uses.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "linear" => Some(Easing::Linear),
            "in_quad" => Some(Easing::InQuad),
            "out_quad" => Some(Easing::OutQuad),
            "in_out_quad" => Some(Easing::InOutQuad),
            "in_cubic" => Some(Easing::InCubic),
            "out_cubic" => Some(Easing::OutCubic),
            "in_out_cubic" => Some(Easing::InOutCubic),
            "step" => Some(Easing::Step),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: &[Easing] = &[
        Easing::Linear,
        Easing::InQuad,
        Easing::OutQuad,
        Easing::InOutQuad,
        Easing::InCubic,
        Easing::OutCubic,
        Easing::InOutCubic,
        Easing::Step,
    ];

    #[test]
    fn every_curve_starts_at_zero_and_ends_at_one() {
        // An easing that overshoots its endpoints turns a bar's clamp into the
        // thing that defines its extremes, which hides the bug until some
        // other widget without a clamp uses the same curve.
        for e in ALL {
            assert_eq!(e.apply(0.0), 0.0, "{e:?} at t=0");
            assert_eq!(e.apply(1.0), 1.0, "{e:?} at t=1");
        }
    }

    #[test]
    fn every_curve_stays_within_its_endpoints() {
        for e in ALL {
            for i in 0..=100 {
                let v = e.apply(i as f32 / 100.0);
                assert!((0.0..=1.0).contains(&v), "{e:?} left the unit range: {v}");
            }
        }
    }

    #[test]
    fn every_curve_is_monotonic() {
        for e in ALL {
            let mut prev = e.apply(0.0);
            for i in 1..=100 {
                let v = e.apply(i as f32 / 100.0);
                assert!(v >= prev, "{e:?} went backwards at {i}: {prev} -> {v}");
                prev = v;
            }
        }
    }

    #[test]
    fn time_outside_the_unit_range_is_clamped() {
        for e in ALL {
            assert_eq!(e.apply(-5.0), 0.0, "{e:?} below zero");
            assert_eq!(e.apply(5.0), 1.0, "{e:?} above one");
        }
    }

    #[test]
    fn nan_time_is_treated_as_the_start() {
        // NaN fails every comparison, so a naive clamp leaves it NaN and the
        // interpolated value becomes NaN too -- a gauge that vanishes.
        for e in ALL {
            assert_eq!(e.apply(f32::NAN), 0.0, "{e:?} on NaN");
        }
    }

    #[test]
    fn linear_is_the_identity() {
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            assert!((Easing::Linear.apply(t) - t).abs() < 1e-6);
        }
    }

    #[test]
    fn in_curves_start_slower_than_out_curves() {
        // The whole point of having both. At a quarter through, an ease-in has
        // covered less ground than an ease-out.
        assert!(Easing::InQuad.apply(0.25) < Easing::OutQuad.apply(0.25));
        assert!(Easing::InCubic.apply(0.25) < Easing::OutCubic.apply(0.25));
    }

    #[test]
    fn in_out_curves_are_symmetric_about_the_midpoint() {
        for e in [Easing::InOutQuad, Easing::InOutCubic] {
            assert!((e.apply(0.5) - 0.5).abs() < 1e-5, "{e:?} midpoint");
            for i in 0..=50 {
                let t = i as f32 / 100.0;
                let a = e.apply(t);
                let b = 1.0 - e.apply(1.0 - t);
                assert!((a - b).abs() < 1e-4, "{e:?} asymmetric at {t}: {a} vs {b}");
            }
        }
    }

    #[test]
    fn step_holds_the_start_until_the_very_end() {
        assert_eq!(Easing::Step.apply(0.99), 0.0);
        assert_eq!(Easing::Step.apply(1.0), 1.0);
    }

    #[test]
    fn names_round_trip_and_nonsense_is_rejected() {
        for (name, want) in [
            ("linear", Easing::Linear),
            ("in_quad", Easing::InQuad),
            ("out_quad", Easing::OutQuad),
            ("in_out_quad", Easing::InOutQuad),
            ("in_cubic", Easing::InCubic),
            ("out_cubic", Easing::OutCubic),
            ("in_out_cubic", Easing::InOutCubic),
            ("step", Easing::Step),
        ] {
            assert_eq!(Easing::parse(name), Some(want), "{name}");
        }
        for bad in ["", "Linear", "ease", "in-quad", "bounce"] {
            assert_eq!(Easing::parse(bad), None, "{bad:?} should not parse");
        }
    }
}
