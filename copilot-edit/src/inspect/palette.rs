// SPDX-License-Identifier: GPL-3.0-only
//! The colours a scene already uses, offered wherever a colour is picked.
//!
//! A cluster is drawn in a handful of colours, and the quickest way to match
//! a new widget to the rest is to pick from the ones on screen.

use std::sync::Arc;

use copilot::Color;

/// The most colours offered: the scene's commonest, which are its palette.
const MOST: usize = 18;

/// Where the frame's list is kept for every colour control to read.
fn id() -> egui::Id {
    egui::Id::new("scene-colours")
}

/// Every colour written in `text`, commonest first.
pub(crate) fn scene_colours(text: &str) -> Vec<Color> {
    let mut found: Vec<(Color, usize)> = Vec::new();
    for (at, _) in text.match_indices("\"#") {
        let rest = &text[at + 1..];
        let Some(end) = rest.find('"') else { continue };
        let Some(color) = super::controls::parse_hex(&rest[..end]) else {
            continue;
        };
        match found.iter_mut().find(|(c, _)| *c == color) {
            Some((_, n)) => *n += 1,
            None => found.push((color, 1)),
        }
    }
    // Stable, so two colours used equally often keep the order they first
    // appear in and the row does not shuffle as the scene is edited.
    found.sort_by_key(|(_, uses)| core::cmp::Reverse(*uses));
    found.truncate(MOST);
    found.into_iter().map(|(c, _)| c).collect()
}

/// Make the colours of `text` the ones this frame's controls offer.
pub(crate) fn publish(ctx: &egui::Context, text: &str) {
    let colours = Arc::new(scene_colours(text));
    ctx.data_mut(|data| data.insert_temp(id(), colours));
}

/// A button that opens the scene's colours, returning one that was picked.
pub(super) fn menu(ui: &mut egui::Ui) -> Option<Color> {
    let colours = ui
        .data(|data| data.get_temp::<Arc<Vec<Color>>>(id()))
        .filter(|colours| !colours.is_empty())?;
    let mut picked = None;
    ui.menu_button("Scene", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(6.0 * 26.0);
            for color in colours.iter() {
                let fill =
                    egui::Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a);
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
                ui.painter().rect_filled(rect, 2.0, fill);
                if response.hovered() {
                    ui.painter().rect_stroke(
                        rect,
                        2.0,
                        egui::Stroke::new(1.0_f32, egui::Color32::WHITE),
                    );
                }
                let response = response.on_hover_text(format!(
                    "#{:02x}{:02x}{:02x}{:02x}",
                    color.r, color.g, color.b, color.a
                ));
                if response.clicked() {
                    picked = Some(*color);
                    ui.close_menu();
                }
            }
        });
    })
    .response
    .on_hover_text("Colours already used in this scene.");
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commonest_colours_come_first_and_each_is_listed_once() {
        let text = r##"{"a":"#00ae29ff","b":"#ff0000","c":"#00ae29ff","d":"#00AE29","e":"#nothex","f":"#12"}"##;
        assert_eq!(
            scene_colours(text),
            [Color::rgb(0, 0xae, 0x29), Color::rgb(255, 0, 0)]
        );
    }

    #[test]
    fn a_scene_with_no_colours_offers_none() {
        assert!(scene_colours(r##"{"text":"# not a colour"}"##).is_empty());
    }
}
