// SPDX-License-Identifier: GPL-3.0-only
//! The rows of the menu being edited: one group each, with the fields its
//! kind has and buttons to move it or take it out.

use cogware_can::config;

use crate::menus::{ItemDraft, Kind};

/// Edit `items` in place.
pub(super) fn editor(ui: &mut egui::Ui, items: &mut Vec<ItemDraft>, modes: &[String]) {
    let mut act = None;
    let last = items.len().saturating_sub(1);
    for (i, item) in items.iter_mut().enumerate() {
        ui.push_id(("menu-row", i), |ui| {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("Row {}", i + 1));
                    super::kind_picker(ui, i, item);
                    if ui
                        .add_enabled(i > 0, egui::Button::new("Up"))
                        .on_hover_text("Move up")
                        .clicked()
                    {
                        act = Some(Act::Swap(i, i - 1));
                    }
                    if ui
                        .add_enabled(i < last, egui::Button::new("Down"))
                        .on_hover_text("Move down")
                        .clicked()
                    {
                        act = Some(Act::Swap(i, i + 1));
                    }
                    if ui
                        .button("Remove")
                        .on_hover_text("Remove this row")
                        .clicked()
                    {
                        act = Some(Act::Remove(i));
                    }
                });
                fields(ui, item, modes);
            });
        });
    }
    ui.menu_button("Add row", |ui| {
        for kind in Kind::ALL {
            if ui.button(kind.label()).clicked() {
                act = Some(Act::Add(ItemDraft::fresh(kind, modes)));
                ui.close_menu();
            }
        }
        ui.menu_button("For a phone", |ui| {
            for (label, row) in crate::menus::phone::rows(modes) {
                if ui.button(label).clicked() {
                    act = Some(Act::Add(row));
                    ui.close_menu();
                }
            }
        })
        .response
        .on_hover_text("Rows a firmware built with Android Auto acts on, by their names.");
    });
    match act {
        Some(Act::Swap(a, b)) => items.swap(a, b),
        Some(Act::Remove(i)) => drop(items.remove(i)),
        Some(Act::Add(item)) => items.push(item),
        None => {}
    }
}

enum Act {
    Swap(usize, usize),
    Remove(usize),
    Add(ItemDraft),
}

/// The fields a row of this kind has.
fn fields(ui: &mut egui::Ui, item: &mut ItemDraft, modes: &[String]) {
    let name = |ui: &mut egui::Ui, item: &mut ItemDraft| {
        ui.label("Name")
            .on_hover_text("What the display's firmware reads this row by.");
        ui.text_edit_singleline(&mut item.name);
        ui.end_row();
    };
    let label = |ui: &mut egui::Ui, item: &mut ItemDraft, hint: &str| {
        ui.label("Label")
            .on_hover_text("What a driver reads on the row.");
        ui.add(egui::TextEdit::singleline(&mut item.label).hint_text(hint));
        ui.end_row();
    };
    egui::Grid::new("fields")
        .num_columns(2)
        .show(ui, |ui| match item.kind {
            Kind::Setting => {
                let chosen = config::by_key(&item.setting);
                ui.label("Setting").on_hover_text(
                    "Kept on the display with its other settings, across a power cycle.",
                );
                egui::ComboBox::from_id_salt("setting")
                    .selected_text(item.setting.as_str())
                    .show_ui(ui, |ui| {
                        for setting in config::ALL_SETTINGS {
                            ui.selectable_value(
                                &mut item.setting,
                                setting.key.to_string(),
                                setting.key,
                            )
                            .on_hover_text(setting.doc);
                        }
                    });
                ui.end_row();
                if let Some(setting) = chosen {
                    ui.label("");
                    ui.weak(setting.doc);
                    ui.end_row();
                }
                label(ui, item, "from the setting's name");
                if chosen.is_some_and(|s| matches!(s.kind, config::Kind::Number)) {
                    ui.label("Step").on_hover_text(
                        "How far one press moves it. 0 takes a hundredth of its range.",
                    );
                    ui.add(
                        egui::DragValue::new(&mut item.step)
                            .range(0.0..=100_000.0)
                            .speed(0.5),
                    );
                    ui.end_row();
                }
            }
            Kind::Number => {
                name(ui, item);
                label(ui, item, "");
                for (text, value) in [
                    ("Starts at", &mut item.value),
                    ("Minimum", &mut item.min),
                    ("Maximum", &mut item.max),
                    ("Step", &mut item.step),
                ] {
                    ui.label(text);
                    ui.add(egui::DragValue::new(value).speed(0.5));
                    ui.end_row();
                }
                ui.label("Unit")
                    .on_hover_text("Drawn after the number, such as % or rpm.");
                ui.text_edit_singleline(&mut item.unit);
                ui.end_row();
                ui.label("");
                ui.weak(
                    "A number of the rig's own is kept only by firmware that saves menu values.",
                );
                ui.end_row();
            }
            Kind::Choice => {
                name(ui, item);
                label(ui, item, "");
                ui.label("Options")
                    .on_hover_text("One on each line, in the order they are offered.");
                ui.add(egui::TextEdit::multiline(&mut item.options).desired_rows(3));
                ui.end_row();
                let last = item.option_list().len().saturating_sub(1) as f64;
                ui.label("Starts on")
                    .on_hover_text("Which option, counting from 0.");
                ui.add(
                    egui::DragValue::new(&mut item.value)
                        .range(0.0..=last)
                        .speed(0.1),
                );
                ui.end_row();
            }
            Kind::Mode => {
                ui.label("Mode").on_hover_text(
                    "Pressing the row asks the bus to put every display in this mode.",
                );
                egui::ComboBox::from_id_salt("mode")
                    .selected_text(item.mode.as_str())
                    .show_ui(ui, |ui| {
                        for mode in modes {
                            ui.selectable_value(&mut item.mode, mode.clone(), mode);
                        }
                    });
                ui.end_row();
                label(ui, item, "");
            }
            Kind::Reset => {
                label(ui, item, "");
                ui.label("");
                ui.weak("Pressing the row puts every display setting back to its default.");
                ui.end_row();
            }
            Kind::Action => {
                name(ui, item);
                label(ui, item, "");
                ui.label("");
                ui.weak("The display's firmware decides what a press on this row does.");
                ui.end_row();
            }
        });
}
