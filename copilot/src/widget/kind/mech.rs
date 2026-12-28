// SPDX-License-Identifier: GPL-3.0-only
//! The parts of a mechanical instrument: a metal rim, the face set back behind
//! it, and a counter of numbered wheels.
//!
//! The rim and the face carry where the light is, which a scene sets once for
//! everything in it, so they agree with each other and with the shadows.

use alloc::string::String;

use crate::{Color, Rect};

/// A ring shaded like turned metal.
#[derive(Clone, Debug, PartialEq)]
pub struct Bezel {
    /// Width of the ring in pixels, measured in from the rim.
    pub thickness: u32,
    /// The colour of the faces turned towards the light.
    pub light: Color,
    /// The colour of the faces turned away from it.
    pub dark: Color,
    /// Where the light is, in degrees clockwise from twelve o'clock.
    pub from: i32,
}

/// A round face set back behind its rim.
#[derive(Clone, Debug, PartialEq)]
pub struct Dial {
    /// The colour at the centre.
    pub color: Color,
    /// The colour the face shades to at its edge.
    pub edge: Color,
    /// How far the rim's shadow reaches onto the face, in pixels. 0 casts
    /// none.
    pub recess: u32,
    /// That shadow's colour, its alpha being how dark it gets.
    pub recess_color: Color,
    /// Where the light is, in degrees clockwise from twelve o'clock.
    pub from: i32,
}

/// A counter of numbered wheels, as a mechanical odometer has.
#[derive(Clone, Debug, PartialEq)]
pub struct Drum {
    /// The number shown. Digits past the last wheel turn that wheel part of
    /// the way to its next figure, and the wheels above it carry with it.
    pub text: String,
    /// How many wheels count whole units.
    pub digits: u32,
    /// How many wheels follow them, counting tenths and smaller.
    pub decimals: u32,
    /// The figures on the whole-unit wheels.
    pub color: Color,
    /// Those wheels themselves.
    pub drum: Color,
    /// The figures on the wheels after the point.
    pub decimal_color: Color,
    /// Those wheels themselves.
    pub decimal_drum: Color,
    /// Pixels left unpainted between wheels.
    pub gap: u32,
    /// Font magnification of the figures. 0 fits them to the wheel.
    pub scale: u8,
    /// Which font the figures are in, as a label's is. 0 is the host's.
    pub font: u32,
    /// How dark a wheel gets where it curves away at the top and bottom, 0.0
    /// flat to 1.0 black.
    pub shade: f32,
    /// The colour of the lamp behind the counter. White shows the wheels as
    /// they are painted; anything else is what they look like lit by it, so
    /// white figures under a green lamp are green and black stays black.
    pub bulb: Color,
}

/// A brushed metal surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Metal {
    /// The outline of the piece, and what is done at each of its corners.
    pub outline: super::outline::Outline,
    /// The metal's colour.
    pub color: Color,
    /// How strongly the brushing shows, 0.0 smooth to 1.0 coarse.
    pub grain: f32,
    /// How bright the band of light across it is, 0.0 none to 1.0 polished.
    pub sheen: f32,
    /// Whether it was brushed up and down rather than side to side.
    pub vertical: bool,
}

/// The most wheels a counter has.
pub const MAX_WHEELS: usize = 16;

/// One figure's height on a wheel, in the units [`wheels`] answers in.
pub const TURN: u16 = 256;

/// Where each wheel of a counter stands for `text`, most significant first,
/// written into `out` and counted by the return value.
///
/// A position is the figure showing times [`TURN`], plus how far the wheel
/// has turned towards the next one. Anything in `text` that is not a digit or
/// the point is skipped, so a padded or signed number reads as its digits.
#[must_use]
pub fn wheels(text: &str, digits: u32, decimals: u32, out: &mut [u16; MAX_WHEELS]) -> usize {
    let digits = (digits as usize).min(MAX_WHEELS);
    let decimals = (decimals as usize).min(MAX_WHEELS - digits);
    let n = digits + decimals;
    if n == 0 {
        return 0;
    }
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    let figure = |c: char| c.to_digit(10).map(|d| d as u16);

    out[..n].fill(0);
    // Right-aligned: a number too long for its wheels keeps its low digits,
    // which is what a counter that has gone round the clock shows.
    for (slot, d) in out[..digits]
        .iter_mut()
        .rev()
        .zip(whole.chars().rev().filter_map(figure))
    {
        *slot = d * TURN;
    }
    let mut after = part.chars().filter_map(figure);
    for slot in &mut out[digits..n] {
        *slot = after.next().unwrap_or(0) * TURN;
    }
    // Two more digits are as fine as a wheel's travel can be told apart.
    let rest = after.next().unwrap_or(0) * 10 + after.next().unwrap_or(0);
    out[n - 1] += rest * TURN / 100;

    // A wheel moves only while the one below it passes from nine to nought,
    // and then by exactly as much.
    for k in (0..n - 1).rev() {
        out[k] += out[k + 1].saturating_sub(9 * TURN);
    }
    n
}

impl Drum {
    /// How wide each of `n` wheels is across a counter `width` pixels wide,
    /// which with `gap` is also where each one starts.
    #[must_use]
    pub fn wheel_width(&self, width: u32, n: usize) -> i32 {
        let n = i32::try_from(n.max(1)).unwrap_or(i32::MAX);
        let gaps = i32::try_from(self.gap)
            .unwrap_or(i32::MAX)
            .saturating_mul(n - 1);
        (i32::try_from(width).unwrap_or(i32::MAX)).saturating_sub(gaps) / n
    }

    /// The wheels standing a pixel or more differently for `new` than for
    /// `old`, as one rectangle from the first to the last of them, written
    /// to `out` and counted by the return value. A turn too small to move a
    /// row of the counter drawn in `absolute` is no damage at all.
    #[must_use]
    pub fn text_damage(&self, absolute: Rect, old: &str, new: &str, out: &mut [Rect]) -> usize {
        let Some(slot) = out.first_mut() else {
            return 0;
        };
        let (mut was, mut now) = ([0; MAX_WHEELS], [0; MAX_WHEELS]);
        let n = wheels(old, self.digits, self.decimals, &mut was);
        let _ = wheels(new, self.digits, self.decimals, &mut now);
        let h = i64::from(absolute.size.h);
        // The row the renderer puts a wheel's figure on, so a wheel is
        // repainted exactly when it would be drawn differently.
        let row = |place: u16| i64::from(place) * h / i64::from(TURN);
        let moved = |i: &usize| row(was[*i]) != row(now[*i]);
        let Some(first) = (0..n).find(moved) else {
            return 0;
        };
        let last = (0..n).rfind(moved).unwrap_or(first);
        let wheel_w = self.wheel_width(absolute.size.w, n);
        if wheel_w < 1 {
            return 0;
        }
        let pitch = i64::from(wheel_w) + i64::from(self.gap);
        let x = i64::from(absolute.left()) + first as i64 * pitch;
        let w = (last - first) as i64 * pitch + i64::from(wheel_w);
        *slot = Rect::new(
            x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            absolute.top(),
            w.clamp(0, i64::from(u32::MAX)) as u32,
            absolute.size.h,
        );
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str, digits: u32, decimals: u32) -> alloc::vec::Vec<u16> {
        let mut out = [0; MAX_WHEELS];
        let n = wheels(text, digits, decimals, &mut out);
        out[..n].to_vec()
    }

    #[test]
    fn a_number_lands_on_its_wheels_with_leading_noughts() {
        assert_eq!(of("1234.5", 6, 1), [0, 0, 256, 512, 768, 1024, 1280]);
        assert_eq!(of("  42", 3, 0), [0, 1024, 512]);
        assert_eq!(of("-7.25", 2, 2), [0, 1792, 512, 1280]);
    }

    #[test]
    fn digits_past_the_last_wheel_turn_it_part_way() {
        assert_eq!(of("12.5", 2, 0), [256, 512 + 128]);
        assert_eq!(of("12.25", 2, 1), [256, 512, 512 + 128]);
    }

    #[test]
    fn a_wheel_passing_nine_takes_the_one_above_with_it() {
        assert_eq!(of("18.5", 2, 0), [256, 8 * 256 + 128]);
        assert_eq!(of("19.5", 2, 0), [256 + 128, 9 * 256 + 128]);
        // And the carry runs right along a row of nines.
        assert_eq!(
            of("0999.75", 4, 0),
            [192, 9 * 256 + 192, 9 * 256 + 192, 9 * 256 + 192]
        );
    }

    #[test]
    fn a_number_too_long_keeps_its_low_digits() {
        assert_eq!(of("1234567", 3, 0), [5 * 256, 6 * 256, 7 * 256]);
    }

    #[test]
    fn nothing_and_nonsense_read_as_noughts() {
        assert_eq!(of("", 3, 1), [0, 0, 0, 0]);
        assert_eq!(of("NaN", 2, 0), [0, 0]);
        assert_eq!(of("12", 0, 0), []);
        assert_eq!(of("5", 40, 40).len(), MAX_WHEELS);
    }

    fn drum(digits: u32, decimals: u32) -> Drum {
        Drum {
            text: String::new(),
            digits,
            decimals,
            color: Color::WHITE,
            drum: Color::BLACK,
            decimal_color: Color::BLACK,
            decimal_drum: Color::WHITE,
            gap: 2,
            scale: 0,
            font: 0,
            shade: 0.0,
            bulb: Color::WHITE,
        }
    }

    fn damage(look: &Drum, at: Rect, old: &str, new: &str) -> alloc::vec::Vec<Rect> {
        let mut out = [Rect::ZERO; 4];
        let n = look.text_damage(at, old, new, &mut out);
        out[..n].to_vec()
    }

    #[test]
    fn a_rolling_last_wheel_is_all_that_is_repainted() {
        // Three wheels of 20 with 2 between, 40 tall.
        let (look, at) = (drum(2, 1), Rect::new(100, 50, 64, 40));
        assert_eq!(
            damage(&look, at, "12.300", "12.350"),
            [Rect::new(144, 50, 20, 40)]
        );
        // A hundredth of a figure is under half a row of forty.
        assert_eq!(damage(&look, at, "12.300", "12.301"), []);
        assert_eq!(damage(&look, at, "12.300", "12.300"), []);
    }

    #[test]
    fn the_wheels_a_carry_turns_are_repainted_with_it() {
        let (look, at) = (drum(2, 1), Rect::new(100, 50, 64, 40));
        assert_eq!(
            damage(&look, at, "12.950", "12.990"),
            [Rect::new(122, 50, 42, 40)]
        );
        assert_eq!(
            damage(&look, at, "19.950", "19.990"),
            [Rect::new(100, 50, 64, 40)]
        );
        assert_eq!(
            damage(&look, at, "19.990", "20.000"),
            [Rect::new(100, 50, 64, 40)]
        );
    }

    #[test]
    fn a_counter_too_narrow_to_draw_has_nothing_to_repaint() {
        let look = drum(6, 0);
        assert_eq!(damage(&look, Rect::new(0, 0, 9, 40), "1", "2"), []);
        assert_eq!(
            look.text_damage(Rect::new(0, 0, 64, 40), "1", "2", &mut []),
            0
        );
    }
}
