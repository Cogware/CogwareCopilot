// SPDX-License-Identifier: GPL-3.0-only
//! A ruled grid, the way a panel's glass is.
//!
//! Not a drawing aid: the instrument this crate was written for has a fine
//! grid etched across its face, and it is part of what makes the panel look
//! like itself. Lines are placed from the widget's own origin rather than from the damage
//! rectangle, so a partial repaint puts them back exactly where the last one
//! had them.

use crate::widget::drawn::Major;
use crate::{Color, Rect, Surface};

use super::fill_rect;

/// The most lines drawn on either axis.
///
/// A pitch of one on a large panel is thousands of lines and a grey wash, so
/// the cap keeps a mistyped pitch from costing a frame.
const MAX_LINES: i32 = 4096;

/// Rule `at` with lines every `pitch_x` across and `pitch_y` down.
///
/// A pitch of zero on an axis leaves that axis unruled, which is how a scene
/// asks for lines one way only.
pub fn grid<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    pitch_x: u32,
    pitch_y: u32,
    width: u32,
    color: Color,
) {
    grid_counted(surface, at, clip, (pitch_x, 0), (pitch_y, 0), width, color);
}

/// Where the lines of one axis start: `count` of them sharing `size` pixels
/// evenly from `start`, or one every `pitch` when `count` is zero.
///
/// A counted line is placed from the box's size each time rather than by
/// adding a rounded pitch, so the last is as true as the first and the
/// ruling lands the same on a box of any size.
fn places(start: i32, size: u32, pitch: u32, count: u32) -> impl Iterator<Item = i32> {
    let lines = if count > 0 {
        i64::from(count)
    } else if pitch > 0 {
        i64::from(size.div_ceil(pitch))
    } else {
        0
    };
    (0..lines.min(i64::from(MAX_LINES))).map(move |k| {
        let along = if count > 0 {
            (k * i64::from(size) + i64::from(count) / 2) / i64::from(count)
        } else {
            k * i64::from(pitch)
        };
        (i64::from(start) + along).min(i64::from(i32::MAX)) as i32
    })
}

/// Rule `at` as [`grid`] does, with each axis given as a pitch and a
/// count: a count above zero rules the box into that many equal spaces in
/// place of the pitch.
pub fn grid_counted<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    (pitch_x, columns): (u32, u32),
    (pitch_y, rows): (u32, u32),
    width: u32,
    color: Color,
) {
    let (across, down) = ((pitch_x, columns), (pitch_y, rows));
    let major = Major::default();
    grid_ruled(surface, at, clip, across, down, width, color, major);
}

/// Rule `at` as [`grid_counted`] does, with the lines `major` picks out
/// drawn as it says, over the rest.
#[allow(clippy::too_many_arguments)] // Two axes and two strengths of line.
pub fn grid_ruled<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    (pitch_x, columns): (u32, u32),
    (pitch_y, rows): (u32, u32),
    width: u32,
    color: Color,
    major: Major,
) {
    let Some(area) = at.intersection(clip) else {
        return;
    };
    if area.is_empty() {
        return;
    }
    let thin = width.max(1);
    let heavy = major.width.max(1);
    // A heavy line is centred on the place of the thin one it stands for,
    // or as near as the box's own edge lets it.
    let back = (heavy.saturating_sub(thin) / 2).min(i32::MAX as u32) as i32;
    let every = major.every as usize;
    let mut rule = |heavily: bool| {
        let (w, color) = if heavily {
            (heavy, major.color)
        } else {
            (thin, color)
        };
        if color.is_transparent() {
            return;
        }
        let picked = |k: usize| (every > 0 && k.is_multiple_of(every)) == heavily;
        let start = |place: i32, edge: i32| match heavily {
            true => place.saturating_sub(back).max(edge),
            false => place,
        };
        // Only the lines the damage rectangle actually covers are drawn, but
        // every line's position comes from `at`, so which ones are dirty
        // never changes where any of them sit.
        let mut fill = |line: Rect| {
            if let Some(r) = line.intersection(area).filter(|r| !r.is_empty()) {
                fill_rect(surface, r, color);
            }
        };
        let lines = places(at.left(), at.size.w, pitch_x, columns).enumerate();
        for (_, x) in lines.filter(|(k, _)| picked(*k)) {
            fill(Rect::new(start(x, at.left()), area.top(), w, area.size.h));
        }
        let lines = places(at.top(), at.size.h, pitch_y, rows).enumerate();
        for (_, y) in lines.filter(|(k, _)| picked(*k)) {
            fill(Rect::new(area.left(), start(y, at.top()), area.size.w, w));
        }
    };
    rule(false);
    if every > 0 {
        rule(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemorySurface, PixelFormat, Size};

    const FULL: Rect = Rect::new(0, 0, 64, 64);

    fn surf() -> MemorySurface {
        MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888)
    }

    fn lit(s: &MemorySurface, x: usize, y: usize) -> bool {
        let o = y * s.stride() + x * 4;
        s.pixels()[o..o + 4] != [0, 0, 0, 0]
    }

    #[test]
    fn a_grid_rules_both_ways() {
        let mut s = surf();
        grid(&mut s, FULL, FULL, 8, 8, 1, Color::WHITE);
        assert!(lit(&s, 0, 3), "no vertical line at the origin");
        assert!(lit(&s, 3, 0), "no horizontal line at the origin");
        assert!(lit(&s, 8, 3), "no vertical line at the first pitch");
        assert!(!lit(&s, 3, 3), "the space between lines was painted");
    }

    #[test]
    fn a_count_rules_the_box_into_equal_spaces_at_any_size() {
        // Seven spaces in 64 pixels is a pitch of 9.14, which no whole
        // pitch gives: the lines fall at 0, 9, 18, 27, 37, 46 and 55.
        let mut s = surf();
        grid_counted(&mut s, FULL, FULL, (20, 7), (0, 0), 1, Color::WHITE);
        let cols: alloc::vec::Vec<usize> = (0..64).filter(|&x| lit(&s, x, 30)).collect();
        assert_eq!(cols, [0, 9, 18, 27, 37, 46, 55]);
        // At half the size every line is at half its place, to the pixel.
        let mut half = surf();
        let at = Rect::new(0, 0, 32, 32);
        grid_counted(&mut half, at, FULL, (0, 7), (0, 2), 1, Color::WHITE);
        let cols: alloc::vec::Vec<usize> = (0..64).filter(|&x| lit(&half, x, 5)).collect();
        assert_eq!(cols, [0, 5, 9, 14, 18, 23, 27]);
        assert!(lit(&half, 3, 0) && lit(&half, 3, 16) && !lit(&half, 3, 8));
    }

    #[test]
    fn every_nth_line_is_heavier_and_centred_where_the_thin_one_would_be() {
        let mut s = surf();
        let major = Major {
            every: 3,
            width: 3,
            color: Color::rgb(255, 0, 0),
        };
        let thin = Color::rgb(0, 0, 255);
        grid_ruled(&mut s, FULL, FULL, (10, 0), (0, 0), 1, thin, major);
        let red: alloc::vec::Vec<usize> = (0..64)
            .filter(|&x| s.pixels()[30 * s.stride() + x * 4 + 2] == 255)
            .collect();
        let blue: alloc::vec::Vec<usize> = (0..64)
            .filter(|&x| s.pixels()[30 * s.stride() + x * 4] == 255)
            .collect();
        // The first is kept inside the box, whole.
        assert_eq!(red, [0, 1, 2, 29, 30, 31, 59, 60, 61]);
        assert_eq!(blue, [10, 20, 40, 50]);
        // A part of it drawn alone is the same part.
        let mut part = surf();
        let clip = Rect::new(28, 10, 3, 4);
        grid_ruled(&mut part, FULL, clip, (10, 0), (0, 0), 1, thin, major);
        let columns = (0..64).filter(|&x| lit(&part, x, 11));
        assert_eq!(columns.collect::<alloc::vec::Vec<_>>(), [29, 30]);
    }

    #[test]
    fn a_pitch_of_zero_leaves_that_axis_alone() {
        let mut s = surf();
        grid(&mut s, FULL, FULL, 8, 0, 1, Color::WHITE);
        assert!(lit(&s, 8, 30), "the vertical lines went missing");
        assert!(!lit(&s, 3, 8), "a horizontal line appeared anyway");
    }

    #[test]
    fn no_pitch_at_all_draws_nothing() {
        let mut s = surf();
        grid(&mut s, FULL, FULL, 0, 0, 1, Color::WHITE);
        assert!((0..64).all(|y| (0..64).all(|x| !lit(&s, x, y))));
    }

    #[test]
    fn a_wider_line_covers_more() {
        let mut thin = surf();
        let mut thick = surf();
        grid(&mut thin, FULL, FULL, 16, 0, 1, Color::WHITE);
        grid(&mut thick, FULL, FULL, 16, 0, 3, Color::WHITE);
        let count = |s: &MemorySurface| {
            (0..64)
                .flat_map(|y| (0..64).map(move |x| (x, y)))
                .filter(|&(x, y)| lit(s, x, y))
                .count()
        };
        assert!(count(&thick) > count(&thin));
    }

    #[test]
    fn the_lines_start_at_the_widget_not_the_screen() {
        let mut s = surf();
        grid(
            &mut s,
            Rect::new(10, 10, 32, 32),
            FULL,
            8,
            8,
            1,
            Color::WHITE,
        );
        assert!(lit(&s, 10, 20), "no line at the widget's own left edge");
        assert!(
            !lit(&s, 8, 20),
            "a line landed on the screen's grid instead"
        );
    }

    #[test]
    fn a_grid_stays_inside_its_box() {
        let mut s = surf();
        let at = Rect::new(10, 10, 20, 20);
        grid(&mut s, at, FULL, 4, 4, 2, Color::WHITE);
        for y in 0..64 {
            for x in 0..64 {
                assert!(
                    !lit(&s, x, y) || (10..30).contains(&x) && (10..30).contains(&y),
                    "drew at ({x}, {y}), outside the box"
                );
            }
        }
    }

    #[test]
    fn a_partial_repaint_matches_a_full_one() {
        // The reason line positions come from `at` and not from the damage.
        let mut full = surf();
        grid(&mut full, FULL, FULL, 7, 5, 1, Color::WHITE);
        let mut partial = surf();
        for band in [
            Rect::new(0, 0, 64, 23),
            Rect::new(0, 23, 64, 18),
            Rect::new(0, 41, 64, 23),
        ] {
            grid(&mut partial, FULL, band, 7, 5, 1, Color::WHITE);
        }
        assert_eq!(partial.pixels(), full.pixels());
    }

    #[test]
    fn a_transparent_colour_draws_nothing() {
        let mut s = surf();
        grid(&mut s, FULL, FULL, 4, 4, 1, Color::TRANSPARENT);
        assert!((0..64).all(|y| (0..64).all(|x| !lit(&s, x, y))));
    }

    #[test]
    fn an_empty_box_draws_nothing() {
        let mut s = surf();
        grid(&mut s, Rect::new(5, 5, 0, 0), FULL, 4, 4, 1, Color::WHITE);
        assert!((0..64).all(|y| (0..64).all(|x| !lit(&s, x, y))));
    }

    #[test]
    fn a_pitch_of_one_on_an_enormous_box_terminates() {
        let mut s = surf();
        grid(
            &mut s,
            Rect::new(-1000, -1000, u32::MAX, u32::MAX),
            FULL,
            1,
            1,
            1,
            Color::WHITE,
        );
        // A line on every column and every row leaves nothing unlit.
        assert!((0..64).all(|y| (0..64).all(|x| lit(&s, x, y))));
    }
}
