// SPDX-License-Identifier: GPL-3.0-only
//! Where a menu's rows fall inside its widget.
//!
//! The renderer draws from this and a finger is resolved against it, so the
//! row that answers a tap is the row that was drawn under it.

use crate::font::Font;
use crate::{Point, Rect};

use super::{ItemKind, Menu};

/// Glyphs of room a value is given between its two steppers.
const VALUE_GLYPHS: i32 = 9;

/// Which part of a row a point is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// The row itself: its label, or anywhere on a row with no steppers.
    Label,
    /// The stepper that lowers the value.
    Minus,
    /// The stepper that raises it.
    Plus,
}

/// A menu's rows as laid out in one widget.
#[derive(Clone, Copy, Debug)]
pub struct Rows {
    at: Rect,
    top: i32,
    row_h: i32,
    first: usize,
    len: usize,
    box_w: i32,
    value_w: i32,
}

impl Rows {
    /// Lay `menu` out in `at`. `row` is the height of a row in pixels, or
    /// zero for the height of its text; `steppers` puts a minus and a plus
    /// either side of every value.
    #[must_use]
    pub fn of(menu: &Menu, at: Rect, font: &Font, scale: u8, row: u32, steppers: bool) -> Self {
        let scale = i32::from(scale.max(1));
        let text_h = i32::from(font.cell_h) * scale + scale * 2;
        // Text-high rows keep the blank line under the title they always
        // had; a finger-high one would waste a whole row on it.
        let (row_h, top) = match i32::try_from(row) {
            Ok(row) if row > 0 => (row.max(text_h), text_h + text_h / 2),
            _ => (text_h, text_h * 2),
        };
        let fit = fit(at.size.h as i32 - top, row_h);
        let len = menu.items().len();
        let first = first_row(len, menu.selected(), fit);
        Self {
            at,
            top: at.top() + top,
            row_h,
            first,
            len: len.min(first + fit),
            box_w: if steppers { row_h } else { 0 },
            value_w: i32::from(font.advance) * scale * VALUE_GLYPHS,
        }
    }

    /// The strip the title is drawn in.
    #[must_use]
    pub fn title(&self) -> Rect {
        let h = (self.top - self.at.top()).min(self.row_h.max(1));
        Rect::new(
            self.at.left(),
            self.at.top(),
            self.at.size.w,
            h.max(0) as u32,
        )
    }

    /// The items on show, each with the rectangle of its row.
    pub fn shown(&self) -> impl Iterator<Item = (usize, Rect)> + '_ {
        (self.first..self.len).map(|i| {
            let y = self.top + (i - self.first) as i32 * self.row_h;
            (
                i,
                Rect::new(self.at.left(), y, self.at.size.w, self.row_h as u32),
            )
        })
    }

    /// Whether rows carry steppers.
    #[must_use]
    pub const fn steppers(&self) -> bool {
        self.box_w > 0
    }

    /// The minus box, the value between and the plus box of `row`, from the
    /// left. All three are empty without steppers.
    #[must_use]
    pub fn controls(&self, row: Rect) -> [Rect; 3] {
        let h = row.size.h;
        let plus = row.right() - self.box_w;
        let value = plus - self.value_w;
        let minus = value - self.box_w;
        [
            Rect::new(minus, row.top(), self.box_w as u32, h),
            Rect::new(value, row.top(), self.value_w as u32, h),
            Rect::new(plus, row.top(), self.box_w as u32, h),
        ]
    }

    /// The item under `point` and the part of its row, if a row is there.
    #[must_use]
    pub fn hit(&self, menu: &Menu, point: Point) -> Option<(usize, Part)> {
        let (index, row) = self.shown().find(|(_, row)| row.contains(point))?;
        let stepped =
            self.steppers() && !matches!(menu.items().get(index)?.kind, ItemKind::Action { .. });
        if !stepped {
            return Some((index, Part::Label));
        }
        // The value's own width is shared between the two, so a finger aimed
        // at a number lands on whichever stepper is nearer.
        let [minus, value, _] = self.controls(row);
        let part = if point.x < minus.left() {
            Part::Label
        } else if point.x < value.left() + value.size.w as i32 / 2 {
            Part::Minus
        } else {
            Part::Plus
        };
        Some((index, part))
    }
}

/// How many rows of `row_h` fit in `room` pixels.
fn fit(room: i32, row_h: i32) -> usize {
    if row_h <= 0 {
        return 0;
    }
    (room / row_h).max(0) as usize
}

/// Which item to draw at the top, so the selected one is always on the screen.
///
/// Worked out from the selection alone, because nothing here keeps state, and
/// kept near the middle so a stalk scrolls the same going up as down.
fn first_row(len: usize, selected: Option<usize>, rows: usize) -> usize {
    let (Some(sel), true) = (selected, rows > 0) else {
        return 0;
    };
    // A menu that fits never scrolls, which is every menu written by hand.
    sel.saturating_sub(rows / 2).min(len.saturating_sub(rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::default_font;
    use crate::menu::{Item, Value};

    #[test]
    fn a_menu_that_fits_its_box_never_scrolls() {
        // Every menu written by hand, and the behaviour every scene that
        // predates the settings table relies on.
        for sel in 0..4 {
            assert_eq!(first_row(4, Some(sel), 9), 0, "{sel}");
        }
        assert_eq!(first_row(4, Some(3), 4), 0, "exactly full");
    }

    #[test]
    fn a_menu_longer_than_its_box_keeps_the_cursor_on_the_screen() {
        // The case the bus spec's settings table creates: seventeen rows, and
        // no box on a 480x480 panel holds them.
        let rows = 9;
        let len = 17;
        for sel in 0..len {
            let first = first_row(len, Some(sel), rows);
            assert!(first <= sel, "row {sel} scrolled off the top");
            assert!(sel < first + rows, "row {sel} scrolled off the bottom");
            assert!(first + rows <= len, "scrolled past the last item");
        }
    }

    #[test]
    fn the_window_moves_the_same_going_up_as_going_down() {
        // Paging only when the cursor falls off an edge jumps a screenful at
        // the boundary and reads as a glitch. Stepping one row moves the
        // window at most one row.
        let (len, rows) = (17, 9);
        for sel in 1..len {
            let before = first_row(len, Some(sel - 1), rows);
            let after = first_row(len, Some(sel), rows);
            assert!(after.abs_diff(before) <= 1, "{sel}: {before} -> {after}");
        }
    }

    #[test]
    fn the_last_screenful_is_full_rather_than_half_empty() {
        // Scrolling to keep the cursor centred past the end would leave a
        // menu with blank rows under its last item.
        assert_eq!(first_row(17, Some(16), 9), 8);
        assert_eq!(first_row(17, Some(13), 9), 8);
    }

    #[test]
    fn a_box_with_no_room_for_a_row_draws_from_the_top_rather_than_dividing() {
        assert_eq!(first_row(17, Some(9), 0), 0);
        assert_eq!(first_row(0, None, 9), 0, "an empty menu");
        assert_eq!(fit(1, 20), 0);
        assert_eq!(fit(100, 0), 0, "no divide");
    }

    fn touch_menu() -> (Menu, Rows) {
        let mut m = Menu::new("display", "DISPLAY");
        m.push(Item::number("b", "Brightness", 50.0, 0.0, 100.0, 10.0));
        m.push(Item::action("r", "Reset"));
        let rows = Rows::of(
            &m,
            Rect::new(100, 50, 400, 300),
            &default_font(),
            2,
            60,
            true,
        );
        (m, rows)
    }

    #[test]
    fn a_finger_on_a_stepper_moves_the_value_of_the_row_it_is_drawn_on() {
        let (mut m, rows) = touch_menu();
        let (index, row) = rows.shown().next().unwrap();
        assert_eq!(row.size.h, 60, "a row is as tall as the scene asked");
        let [minus, value, plus] = rows.controls(row);
        let mid = |r: Rect| Point {
            x: r.left() + r.size.w as i32 / 2,
            y: r.top() + r.size.h as i32 / 2,
        };
        assert_eq!(rows.hit(&m, mid(plus)), Some((index, Part::Plus)));
        assert_eq!(rows.hit(&m, mid(minus)), Some((index, Part::Minus)));
        // The number itself is split between the two nearest steppers.
        let right_of_centre = Point {
            x: mid(value).x + 4,
            y: mid(value).y,
        };
        assert_eq!(rows.hit(&m, right_of_centre), Some((index, Part::Plus)));
        let label = Point {
            x: row.left() + 5,
            y: mid(row).y,
        };
        assert_eq!(rows.hit(&m, label), Some((index, Part::Label)));

        assert!(m.tap(index, Part::Plus));
        assert_eq!(m.value("b"), Some(Value::Number(60.0)));
        assert!(!m.editing(), "a stepper needs no edit mode");
    }

    #[test]
    fn a_finger_on_an_action_fires_it_wherever_on_the_row_it_lands() {
        let (mut m, rows) = touch_menu();
        let (index, row) = rows.shown().nth(1).unwrap();
        let far_right = Point {
            x: row.right() - 3,
            y: row.top() + 3,
        };
        assert_eq!(rows.hit(&m, far_right), Some((index, Part::Label)));
        assert!(m.tap(index, Part::Label));
        assert_eq!(m.selected(), Some(1));
        assert!(m.take_action("r"));
    }

    #[test]
    fn a_finger_off_the_rows_lands_on_nothing() {
        let (mut m, rows) = touch_menu();
        let title = Point { x: 300, y: 55 };
        let below = Point { x: 300, y: 340 };
        assert_eq!(rows.hit(&m, title), None);
        assert_eq!(rows.hit(&m, below), None);
        assert!(!m.tap(9, Part::Plus), "no such row");
    }
}
