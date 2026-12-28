// SPDX-License-Identifier: GPL-3.0-only
//! A ruler: evenly spaced ticks, numbers, marks at places of their own and
//! a spine, and the bar it graduates.
//!
//! A ruler that follows a bar takes its places from the bar's own box,
//! edges or path, and scale, read once when the scene is built, so a mark sits where
//! the bar's reading for that value does and cannot be typed out of step.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{Color, Rect};

use super::bank::{Bank, Edges};
use super::sweep::Sweep;

/// How far past either end of the scale, in lengths of it, a mark may be
/// placed: off any window a ruler has, and still a number of pixels.
const PAST: f32 = 8.0;

/// Where a mark's text is printed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextSide {
    /// Past the mark's outer end, centred on it.
    #[default]
    End,
    /// Beside the mark, towards the start of the scale.
    Before,
    /// Beside the mark, towards the end of the scale.
    After,
}

impl TextSide {
    /// The side a scene names, or `None` for a name that is not one.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "end" => Self::End,
            "before" => Self::Before,
            "after" => Self::After,
            _ => return None,
        })
    }

    /// The name a scene gives this side.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::End => "end",
            Self::Before => "before",
            Self::After => "after",
        }
    }
}

/// What a mark is drawn as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkShape {
    /// Its inner end lies along the edge it stands on, slope included.
    #[default]
    Cut,
    /// Square at both ends, whatever the edge does.
    Square,
    /// Round at both ends: a dot when it is as long as it is thick.
    Round,
}

impl MarkShape {
    /// The shape a scene names, or `None` for a name that is not one.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "cut" => Self::Cut,
            "square" => Self::Square,
            "round" => Self::Round,
            _ => return None,
        })
    }

    /// The name a scene gives this shape.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Square => "square",
            Self::Round => "round",
        }
    }
}

/// One mark at a place of its own on the scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    /// Where it stands, as a value on the ruler's scale.
    pub value: f32,
    /// What is printed past its end. Empty prints nothing.
    pub text: String,
    /// Its colour, or `None` for the ruler's major colour.
    pub color: Option<Color>,
    /// How long it is in pixels, or `None` for a major tick's length.
    pub length: Option<u32>,
    /// Its text's colour, or `None` for the mark's own colour if it has
    /// one and the ruler's label colour if not.
    pub text_color: Option<Color>,
    /// Where its text is printed, or `None` for where the ruler's is.
    pub text_side: Option<TextSide>,
    /// How far its text is moved, as the ruler's own shift is given, or
    /// `None` for the ruler's.
    pub text_shift: Option<(i32, i32)>,
}

/// The bar a ruler graduates, as it stood when the scene was built.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// The bar's box, measured from the ruler's own top-left corner.
    pub rect: Rect,
    /// Whether the bar's cells stack upwards rather than running rightwards.
    pub vertical: bool,
    /// The curves the bar's long sides are cut to.
    pub edges: Edges,
    /// The bar itself when it is a `sweep`, for its path, its thickness
    /// and how its cells are cut. The marks then run along the path.
    pub path: Option<Sweep>,
    /// How many cells the bar has and the pixels of dark between them.
    /// No cells for a bar that fills smoothly.
    pub cells: (u32, u32),
    /// How many of those cells stand together, and the pixels of dark
    /// between two such groups. No groups for cells spaced alike.
    pub groups: (u32, u32),
}

impl Track {
    /// The bar's cells laid out, when they stand in groups: the one bar
    /// whose cells are not where an even share of its length puts them.
    fn bank(&self) -> Option<Bank> {
        let (group, group_gap) = self.groups;
        if group == 0 || self.path.is_some() {
            return None;
        }
        Bank::new(self.rect, self.cells.0, self.cells.1, 0, 0, self.vertical)?
            .grouped(group, group_gap)
    }

    /// Where a reading `fraction` of the way along a bar `span` pixels long
    /// has got to, as a fraction of that length. `fraction` itself unless
    /// the bar's cells stand in groups.
    #[must_use]
    pub fn reached(&self, fraction: f32, span: f32) -> f32 {
        match self.bank() {
            Some(bank) if span > 0.0 => bank.reached(fraction) / span,
            _ => fraction,
        }
    }

    /// Where the middle of the cell that lights when the reading gets
    /// `fraction` of the way along a bar `span` pixels long is, as a
    /// fraction of that length. `fraction` itself for a bar with no cells.
    #[must_use]
    pub fn cell_middle(&self, fraction: f32, span: f32) -> f32 {
        let (cells, gap) = self.cells;
        if cells == 0 || fraction.is_nan() {
            return fraction;
        }
        let n = cells as f32;
        // A value that is exactly where a cell ends lights that cell, and
        // may come out of the scale's arithmetic a shade past it.
        let reached = (fraction * n - 1.0e-3).clamp(0.0, n - 1.0);
        let cell = (reached as u32).min(cells - 1) as f32;
        if self.path.is_some() || span <= 0.0 {
            // A path's cells share its length evenly, dark included.
            return (cell + 0.5) / n;
        }
        if let Some(bank) = self.bank() {
            let (c0, c1) = bank.cell(cell as i32);
            return (c0 + c1) / 2.0 / span;
        }
        let pitch = (span - gap as f32 * (n - 1.0)) / n;
        (cell * (pitch + gap as f32) + pitch / 2.0) / span
    }
}

/// Tick marks along an edge, and what is printed with them.
#[derive(Clone, Debug, PartialEq)]
pub struct Ruler {
    /// How many evenly spaced marks, counting both ends.
    pub ticks: u32,
    /// Every Nth mark, counting from the first, is drawn major. 0 for none.
    pub major_every: u32,
    /// Minor tick length in pixels, measured from the edge it stands on.
    pub length: u32,
    /// Minor tick thickness.
    pub width: u32,
    /// Minor tick colour.
    pub color: Color,
    /// Major tick colour.
    pub major_color: Color,
    /// Whether the marks run down an upright edge rather than along a level
    /// one.
    pub vertical: bool,
    /// Whether a line runs the length of the scale under the marks.
    pub spine: bool,
    /// Whether the marks stand on the other side: reaching up or left
    /// rather than down or right.
    pub flip: bool,
    /// Pixels of clear space between the bar's edge and the marks.
    pub offset: u32,
    /// What every mark is drawn as.
    pub shape: MarkShape,
    /// Whether a mark cut to a sloping edge has its length measured down
    /// its middle rather than along its shorter side.
    pub length_at_middle: bool,
    /// Whether a mark beside a bar of cells stands on the middle of the
    /// cell its value lights rather than at the value's own place.
    pub on_cells: bool,
    /// Marks at places of their own, each with its own text.
    pub marks: Vec<Mark>,
    /// Font magnification of the numbers at the major ticks. 0 prints none;
    /// a mark's own text is printed regardless.
    pub label_scale: u8,
    /// Digits after the decimal point in those numbers.
    pub label_decimals: u8,
    /// Pixels between a tick's end and its number.
    pub label_gap: u32,
    /// The numbers' colour.
    pub label_color: Color,
    /// Where a mark's text is printed unless the mark says otherwise.
    pub text_side: TextSide,
    /// How far a mark's text is moved from there, in pixels: along the
    /// scale towards its far end, and outwards from the mark's end.
    pub text_shift: (i32, i32),
    /// Which font, as [`crate::font::pick`] numbers them. 0 is the host's.
    pub font: u32,
    /// The scale: values and the fraction of the ruler's length each sits
    /// at. Empty counts from 0 to 1; two entries are one straight run.
    pub stops: Vec<(f32, f32)>,
    /// The name of the bar this ruler graduates.
    pub follows: Option<String>,
    /// That bar, once the scene is built.
    pub track: Option<Track>,
}

impl Default for Ruler {
    fn default() -> Self {
        Self {
            ticks: 11,
            major_every: 0,
            length: 8,
            width: 2,
            color: Color::WHITE,
            major_color: Color::WHITE,
            vertical: false,
            spine: false,
            flip: false,
            offset: 0,
            shape: MarkShape::Cut,
            length_at_middle: false,
            on_cells: false,
            marks: Vec::new(),
            label_scale: 0,
            label_decimals: 0,
            label_gap: 4,
            label_color: Color::WHITE,
            text_side: TextSide::End,
            text_shift: (0, 0),
            font: 0,
            stops: Vec::new(),
            follows: None,
            track: None,
        }
    }
}

impl Ruler {
    /// Whether the ruler is only evenly spaced ticks hanging from its own
    /// edge, which is all a scene written before the rest existed asks for.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        !self.spine
            && !self.flip
            && self.marks.is_empty()
            && self.shape == MarkShape::Cut
            && self.label_scale == 0
            && self.track.is_none()
    }

    /// The fraction of the ruler's length `value` sits at, clamped to its
    /// ends. A ruler with no scale counts from 0 to 1.
    #[must_use]
    pub fn fraction(&self, value: f32) -> f32 {
        let unit = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        match self.stops[..] {
            [] | [_] => unit(value),
            // One straight run may count downwards: a scale numbered from
            // its far end.
            [a, b] => a.1 + unit((value - a.0) / (b.0 - a.0)) * (b.1 - a.1),
            [first, .., last] => {
                if value.is_nan() || value <= first.0 {
                    return first.1;
                }
                let Some(i) = self.stops.iter().position(|s| value < s.0) else {
                    return last.1;
                };
                let (a, b) = (self.stops[i - 1], self.stops[i]);
                a.1 + (value - a.0) / (b.0 - a.0) * (b.1 - a.1)
            }
        }
    }

    /// Where a mark `at` `value` stands beside a bar, as a fraction of the
    /// bar's length that may fall outside it.
    ///
    /// A value past either end carries on at the pace of the scale's last
    /// run, so a scale printed a little longer than its bar can be marked
    /// where it is printed.
    #[must_use]
    pub fn place(&self, value: f32) -> f32 {
        let run = |a: (f32, f32), b: (f32, f32)| a.1 + (value - a.0) / (b.0 - a.0) * (b.1 - a.1);
        let place = match self.stops[..] {
            [] | [_] => value,
            [a, b] => run(a, b),
            [a, b, ..] if value < a.0 => run(a, b),
            [.., a, b] if value > b.0 => run(a, b),
            _ => return self.fraction(value),
        };
        if place.is_nan() {
            return self.fraction(value);
        }
        place.clamp(-PAST, 1.0 + PAST)
    }

    /// The value that sits `fraction` of the way along the ruler: what a
    /// tick there is numbered.
    #[must_use]
    pub fn value_at(&self, fraction: f32) -> f32 {
        let unit = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        match self.stops[..] {
            [] | [_] => fraction,
            [a, b] => a.0 + unit((fraction - a.1) / (b.1 - a.1)) * (b.0 - a.0),
            [first, .., last] => {
                if fraction <= first.1 {
                    return first.0;
                }
                let Some(i) = self.stops.iter().position(|s| fraction < s.1) else {
                    return last.0;
                };
                let (a, b) = (self.stops[i - 1], self.stops[i]);
                a.0 + (fraction - a.1) / (b.1 - a.1) * (b.0 - a.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bent() -> Ruler {
        Ruler {
            stops: alloc::vec![(0.0, 0.0), (1000.0, 0.25), (7000.0, 1.0)],
            ..Ruler::default()
        }
    }

    #[test]
    fn a_mark_on_a_bank_stands_on_the_cell_its_value_lights() {
        let bank = Track {
            rect: Rect::new(0, 0, 100, 10),
            vertical: false,
            edges: Edges::default(),
            path: None,
            cells: (4, 4),
            groups: (0, 0),
        };
        // Four cells of 22 with 4 between: middles at 11, 37, 63 and 89.
        for (fraction, middle) in [
            (0.0, 0.11),
            (0.25, 0.11),
            (0.2500001, 0.11),
            (0.26, 0.37),
            (0.5, 0.37),
            (0.9, 0.89),
            (1.0, 0.89),
            (1.7, 0.89),
            (-0.4, 0.11),
        ] {
            let got = bank.cell_middle(fraction, 100.0);
            assert!((got - middle).abs() < 1.0e-5, "{fraction}: {got}");
        }
        assert!(bank.cell_middle(f32::NAN, 100.0).is_nan());
        let smooth = Track {
            cells: (0, 0),
            groups: (0, 0),
            ..bank
        };
        assert_eq!(smooth.cell_middle(0.3, 100.0), 0.3);
    }

    #[test]
    fn a_ruler_with_nothing_but_ticks_is_plain() {
        assert!(Ruler::default().is_plain());
        let spined = Ruler {
            spine: true,
            ..Ruler::default()
        };
        assert!(!spined.is_plain());
    }

    #[test]
    fn a_value_sits_where_the_bent_scale_puts_it_and_comes_back() {
        let p = bent();
        assert_eq!(p.fraction(500.0), 0.125);
        assert_eq!(p.fraction(4000.0), 0.625);
        assert_eq!(p.value_at(0.625), 4000.0);
        assert_eq!(p.value_at(0.125), 500.0);
    }

    #[test]
    fn a_value_off_the_scale_stops_at_its_end() {
        let p = bent();
        assert_eq!(p.fraction(-50.0), 0.0);
        assert_eq!(p.fraction(9000.0), 1.0);
        assert_eq!(p.fraction(f32::NAN), 0.0);
        assert_eq!(p.value_at(2.0), 7000.0);
    }

    #[test]
    fn a_mark_past_the_end_of_a_bar_is_placed_past_it() {
        let p = bent();
        assert_eq!(p.place(4000.0), 0.625);
        assert_eq!(p.place(-200.0), -0.05);
        assert_eq!(p.place(7800.0), 1.1);
        assert_eq!(p.place(f32::NAN), 0.0);
        assert_eq!(p.place(1.0e30), 9.0, "never so far it is not a pixel");
        let down = Ruler {
            stops: alloc::vec![(100.0, 0.0), (0.0, 1.0)],
            ..Ruler::default()
        };
        assert_eq!(down.place(125.0), -0.25);
        assert_eq!(Ruler::default().place(1.5), 1.5);
        let flat = Ruler {
            stops: alloc::vec![(5.0, 0.0), (5.0, 1.0)],
            ..Ruler::default()
        };
        assert!(flat.place(5.0).is_finite());
    }

    #[test]
    fn a_straight_scale_may_count_downwards() {
        let p = Ruler {
            stops: alloc::vec![(100.0, 0.0), (0.0, 1.0)],
            ..Ruler::default()
        };
        assert_eq!(p.fraction(75.0), 0.25);
        assert_eq!(p.fraction(150.0), 0.0);
        assert_eq!(p.value_at(0.25), 75.0);
    }

    #[test]
    fn a_ruler_with_no_scale_counts_from_nought_to_one() {
        let p = Ruler::default();
        assert_eq!(p.fraction(0.4), 0.4);
        assert_eq!(p.fraction(3.0), 1.0);
        assert_eq!(p.value_at(0.4), 0.4);
    }
}
