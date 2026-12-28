// SPDX-License-Identifier: GPL-3.0-only
//! The distances from a widget being dragged to the edges of what it sits
//! in, drawn beside it so it can be placed by number without leaving go.

use copilot::Rect;

use crate::App;

/// The colour of the measuring lines and their numbers.
const MEASURE: egui::Color32 = egui::Color32::from_rgb(80, 200, 255);

/// How far `rect` is from each edge of `within`: left, top, right, bottom.
/// Negative where it hangs over.
pub(crate) fn gaps(rect: Rect, within: Rect) -> [i32; 4] {
    [
        rect.left() - within.left(),
        rect.top() - within.top(),
        within.right() - rect.right(),
        within.bottom() - rect.bottom(),
    ]
}

impl App {
    /// Draw the four distances while one widget is being dragged.
    pub(super) fn draw_gaps(&self, paint: &egui::Painter, screen: impl Fn(Rect) -> egui::Rect) {
        if self.drag.is_none() || !self.extra.is_empty() {
            return;
        }
        let Some(tree) = self.preview.tree.as_ref() else {
            return;
        };
        let Some((rect, within)) = self.selected.and_then(|id| {
            let parent = tree.get(id)?.parent?;
            Some((tree.absolute_rect(id)?, tree.absolute_rect(parent)?))
        }) else {
            return;
        };
        let (r, w) = (screen(rect), screen(within));
        let [left, top, right, bottom] = gaps(rect, within);
        let middle = r.center();
        let stroke = egui::Stroke::new(1.0_f32, MEASURE);
        for (gap, from, to) in [
            (
                left,
                egui::pos2(w.min.x, middle.y),
                egui::pos2(r.min.x, middle.y),
            ),
            (
                top,
                egui::pos2(middle.x, w.min.y),
                egui::pos2(middle.x, r.min.y),
            ),
            (
                right,
                egui::pos2(r.max.x, middle.y),
                egui::pos2(w.max.x, middle.y),
            ),
            (
                bottom,
                egui::pos2(middle.x, r.max.y),
                egui::pos2(middle.x, w.max.y),
            ),
        ] {
            if gap == 0 {
                continue;
            }
            paint.line_segment([from, to], stroke);
            let at = from + (to - from) * 0.5;
            let text =
                paint.layout_no_wrap(gap.to_string(), egui::FontId::monospace(11.0), MEASURE);
            let plate = egui::Rect::from_center_size(at, text.size() + egui::vec2(6.0, 2.0));
            paint.rect_filled(plate, 2.0, egui::Color32::from_black_alpha(200));
            paint.galley(plate.min + egui::vec2(3.0, 1.0), text, MEASURE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_distances_are_to_the_parent_and_go_negative_past_it() {
        let within = Rect::new(100, 50, 200, 100);
        assert_eq!(gaps(Rect::new(110, 70, 40, 20), within), [10, 20, 150, 60]);
        assert_eq!(gaps(Rect::new(90, 50, 220, 100), within), [-10, 0, -10, 0]);
    }
}
