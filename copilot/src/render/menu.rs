// SPDX-License-Identifier: GPL-3.0-only
//! Drawing a menu.
//!
//! One row per item, the label on the left and the value on the right. The
//! selected row and the row being edited are drawn differently, because those
//! are the two states a driver has to tell apart: one says up and down move
//! the cursor, the other says they change the number.

use core::fmt::Write;

use crate::menu::rows::Rows;
use crate::menu::{ItemKind, Menu};
use crate::widget::{Align, VAlign};
use crate::{Color, Rect, Surface};

use super::draw::{TextBuf, draw_text};
use super::{Resources, fill_rect};

/// Draw `menu` as `rows` lays it out, clipped to `clip`. `inks` are the
/// colours of a resting row, the selected one, and the one being edited.
#[allow(clippy::too_many_arguments)] // The menu, where it goes and how it is inked.
pub fn menu<S: Surface + ?Sized>(
    surface: &mut S,
    menu: &Menu,
    rows: &Rows,
    clip: Rect,
    res: Resources<'_>,
    inks: [Color; 3],
    scale: u8,
    antialias: bool,
) {
    let [color, selected, editing] = inks;
    let text = |surface: &mut S, text: &str, ink: Color, at: Rect, align: Align| {
        draw_text(
            surface,
            text,
            ink,
            at,
            clip,
            res.font,
            scale,
            align,
            VAlign::Middle,
            antialias,
        );
    };
    text(surface, &menu.title, selected, rows.title(), Align::Center);

    for (i, row) in rows.shown() {
        let Some(item) = menu.items().get(i) else {
            break;
        };
        let is_here = menu.selected() == Some(i);
        let ink = match (is_here, menu.editing()) {
            (true, true) => editing,
            (true, false) => selected,
            _ => color,
        };

        // The selected row gets a bar behind it as well as a colour, so it
        // reads at a glance from a driver's seat rather than on inspection.
        if is_here && let Some(area) = row.intersection(clip) {
            fill_rect(surface, area, dim(ink));
        }
        text(surface, &item.label, ink, inset(row, scale), Align::Left);

        // Formatted on the stack: this runs for every row of every frame the
        // menu is repainted in.
        let mut number = TextBuf::new();
        let value = match &item.kind {
            ItemKind::Number { value, .. } => {
                // An `f32` with no fraction always fits; a unit too long to
                // follow it is cut short, not allowed to fail the row.
                let _ = write!(number, "{value:.0}");
                // The built-in face is ASCII, and a degree sign it cannot
                // draw would leave a hole between the number and its unit.
                for (i, c) in item.unit.chars().filter(char::is_ascii).enumerate() {
                    let _ = write!(number, "{}{c}", if i == 0 { " " } else { "" });
                }
                number.as_str()
            }
            ItemKind::Choice { .. } => item.shown().unwrap_or(""),
            ItemKind::Action { .. } => "",
        };
        if !rows.steppers() || matches!(item.kind, ItemKind::Action { .. }) {
            text(surface, value, ink, inset(row, scale), Align::Right);
            continue;
        }
        let [minus, middle, plus] = rows.controls(row);
        for (button, sign) in [(minus, "-"), (plus, "+")] {
            let pad = i32::from(scale.max(1)) * 2;
            let face = Rect::new(
                button.left() + pad,
                button.top() + pad,
                button.size.w.saturating_sub(pad as u32 * 2),
                button.size.h.saturating_sub(pad as u32 * 2),
            );
            // Stronger than the bar behind a selected row, or the two
            // boxes would vanish into it.
            let strong = Color::rgba(selected.r / 3, selected.g / 3, selected.b / 3, selected.a);
            if let Some(area) = face.intersection(clip) {
                fill_rect(surface, area, strong);
            }
            text(surface, sign, selected, button, Align::Center);
        }
        text(surface, value, ink, middle, Align::Center);
    }
}

/// One character of air at each end of a row.
fn inset(row: Rect, scale: u8) -> Rect {
    let pad = i32::from(scale.max(1)) * 4;
    let w = (row.size.w as i32 - pad * 2).max(0) as u32;
    Rect::new(row.left() + pad, row.top(), w, row.size.h)
}

/// A quarter-strength version of `c`, for the bar behind the selected row.
fn dim(c: Color) -> Color {
    Color::rgba(c.r / 4, c.g / 4, c.b / 4, c.a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::{AnimTable, ImageTable};
    use crate::font::default_font;
    use crate::menu::{Button, Item};
    use crate::{MemorySurface, PixelFormat, Size};
    use alloc::vec;

    const AT: Rect = Rect::new(0, 0, 200, 120);

    fn built() -> Menu {
        let mut m = Menu::new("display", "DISPLAY");
        m.push(Item::number("b", "Brightness", 50.0, 0.0, 100.0, 10.0));
        m.push(Item::choice(
            "u",
            "Units",
            0,
            vec!["metric".into(), "imperial".into()],
        ));
        m
    }

    /// Draw `m` and return every pixel, so two states can be compared.
    fn render(m: &Menu) -> MemorySurface {
        let mut s = MemorySurface::new(Size { w: 200, h: 120 }, PixelFormat::Bgrx8888);
        let font = default_font();
        let (images, anims) = (ImageTable::new(), AnimTable::new());
        let res = Resources {
            images: &images,
            anims: &anims,
            font: &font,
            menus: &[],
            fonts: &[],
        };
        let rows = Rows::of(m, AT, &font, 2, 0, false);
        let inks = [
            Color::rgb(100, 100, 100),
            Color::WHITE,
            Color::rgb(255, 176, 0),
        ];
        menu(&mut s, m, &rows, AT, res, inks, 2, false);
        s
    }

    fn ink(s: &MemorySurface) -> usize {
        s.pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] != 0)
            .count()
    }

    #[test]
    fn a_menu_draws_its_title_and_its_items() {
        let title_only = ink(&render(&Menu::new("display", "DISPLAY")));
        assert!(title_only > 0, "the title drew nothing");
        assert!(
            ink(&render(&built())) > title_only,
            "two items added no ink to the title's"
        );
    }

    #[test]
    fn selecting_and_editing_look_different_from_each_other() {
        // The requirement this widget exists for: a driver has to be able to
        // tell whether up and down move the cursor or change the number.
        let mut m = built();
        let selected = render(&m);
        m.press(Button::Centre);
        assert!(m.editing());
        let editing = render(&m);
        assert_ne!(
            selected.pixels(),
            editing.pixels(),
            "editing an item looks identical to having it selected"
        );
    }

    #[test]
    fn moving_the_cursor_changes_what_is_drawn() {
        let mut m = built();
        let first = render(&m);
        m.press(Button::Down);
        let second = render(&m);
        assert_ne!(first.pixels(), second.pixels());
    }

    #[test]
    fn changing_a_value_changes_what_is_drawn() {
        let mut m = built();
        m.press(Button::Centre);
        let before = render(&m);
        m.press(Button::Right);
        assert_ne!(render(&m).pixels(), before.pixels());
    }

    #[test]
    fn a_menu_longer_than_its_box_stops_at_the_bottom_edge() {
        let mut m = Menu::new("long", "LONG");
        for i in 0..40 {
            m.push(Item::action("a", alloc::format!("Item {i}")));
        }
        let mut s = MemorySurface::new(Size { w: 200, h: 120 }, PixelFormat::Bgrx8888);
        let font = default_font();
        let (images, anims) = (ImageTable::new(), AnimTable::new());
        let res = Resources {
            images: &images,
            anims: &anims,
            font: &font,
            menus: &[],
            fonts: &[],
        };
        // A clip larger than the widget: nothing outside `at` may be painted.
        let rows = Rows::of(&m, Rect::new(0, 0, 200, 60), &font, 2, 0, false);
        menu(&mut s, &m, &rows, AT, res, [Color::WHITE; 3], 2, false);
        assert!(ink(&s) > 0, "nothing was drawn, so nothing was confined");
        let stride = s.stride();
        let below = &s.pixels()[60 * stride..];
        assert!(
            below.as_chunks::<4>().0.iter().all(|p| p[3] == 0),
            "the menu ran past the bottom of its own rectangle"
        );
    }

    #[test]
    fn an_empty_menu_draws_only_its_title() {
        let empty = ink(&render(&Menu::new("e", "EMPTY")));
        assert!(empty > 0, "the title should still draw");
        let mut one = Menu::new("e", "EMPTY");
        one.push(Item::action("a", "Row"));
        assert!(
            empty < ink(&render(&one)),
            "an empty menu drew as much as one with a row"
        );
    }

    /// A menu of `n` items, with the cursor moved down to `sel`.
    fn long(n: usize, sel: usize) -> Menu {
        let mut m = Menu::new("settings", "SETTINGS");
        for i in 0..n {
            m.push(Item::number(
                alloc::format!("i{i}"),
                alloc::format!("Item {i}"),
                i as f32,
                0.0,
                100.0,
                1.0,
            ));
        }
        for _ in 0..sel {
            m.press(Button::Down);
        }
        m
    }

    #[test]
    fn scrolling_actually_changes_what_is_drawn() {
        // The arithmetic above is only worth anything if the renderer uses
        // it: the top of a long menu must look different from its bottom.
        let top = render(&long(30, 0));
        let bottom = render(&long(30, 29));
        assert_ne!(top.pixels(), bottom.pixels(), "the menu did not scroll");
        assert!(ink(&bottom) > 0, "the bottom of the menu drew nothing");
    }
}
