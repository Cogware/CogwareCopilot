// SPDX-License-Identifier: GPL-3.0-only
//! The Menus window: the rig's menus edited as drafts, tried in a preview a
//! mouse can press, and written to the rig file only when asked.

use copilot::menu::Menu;
use copilot::menu::rows::Rows;
use copilot::{Color, MemorySurface, PixelFormat, Point, Rect, Size};

use crate::App;
use crate::menus::{ItemDraft, Kind, MenuDraft};

mod rows;

/// The preview's width and the height of one of its rows, in pixels: the
/// proportions of a menu on a small touchscreen.
const PREVIEW_W: u32 = 380;
const PREVIEW_ROW: u32 = 44;
const PREVIEW_SCALE: u8 = 2;

/// One menu held locally until it is saved.
pub(crate) struct MenusDialog {
    rig_path: Option<std::path::PathBuf>,
    /// Which of the rig's menus this is, or `None` for one not yet in it.
    index: Option<usize>,
    draft: MenuDraft,
    baseline: MenuDraft,
    confirm_delete: bool,
    error: String,
    success: String,
    /// The draft as a display would show it, and the draft it was built from.
    preview: Option<(MenuDraft, Option<Menu>)>,
    texture: Option<egui::TextureHandle>,
}

impl MenusDialog {
    /// Open on the rig's first menu, or on a new one if it has none.
    pub(crate) fn new(rig_text: &str, names: &[String], modes: &[String]) -> Self {
        let (index, draft) = match MenuDraft::of(rig_text, 0, modes) {
            Some(draft) => (Some(0), draft),
            None => (None, MenuDraft::fresh(names, modes)),
        };
        Self {
            rig_path: None,
            index,
            baseline: draft.clone(),
            draft,
            confirm_delete: false,
            error: String::new(),
            success: String::new(),
            preview: None,
            texture: None,
        }
    }

    fn dirty(&self) -> bool {
        self.index.is_none() || self.draft != self.baseline
    }

    fn open(&mut self, index: Option<usize>, draft: MenuDraft) {
        self.index = index;
        self.baseline = draft.clone();
        self.draft = draft;
        self.confirm_delete = false;
    }

    /// Draw the draft as a display would, and let a click press it.
    fn preview(&mut self, ui: &mut egui::Ui, modes: &[String]) {
        if self
            .preview
            .as_ref()
            .is_none_or(|(of, _)| *of != self.draft)
        {
            self.preview = Some((self.draft.clone(), self.draft.built(modes)));
        }
        let Some((_, Some(menu))) = self.preview.as_mut() else {
            ui.weak("The preview returns when every row is complete.");
            return;
        };
        let font = copilot::font::default_font();
        let shown = menu.items().len().clamp(1, 7) as u32;
        let size = Size {
            w: PREVIEW_W,
            h: PREVIEW_ROW * (shown + 1),
        };
        let at = Rect::new(0, 0, size.w, size.h);
        let rows = Rows::of(menu, at, &font, PREVIEW_SCALE, PREVIEW_ROW, true);
        let mut surface = MemorySurface::new(size, PixelFormat::Bgrx8888);
        copilot::render::fill_rect(&mut surface, at, Color::rgb(11, 13, 17));
        let (images, anims) = Default::default();
        let res = copilot::render::Resources {
            images: &images,
            anims: &anims,
            font: &font,
            menus: &[],
            fonts: &[],
        };
        let inks = [
            Color::rgb(201, 209, 217),
            Color::WHITE,
            Color::rgb(255, 176, 0),
        ];
        copilot::render::menu(
            &mut surface,
            menu,
            &rows,
            at,
            res,
            inks,
            PREVIEW_SCALE,
            false,
        );

        let rgba: Vec<u8> = surface
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|px| [px[2], px[1], px[0], 255])
            .collect();
        let image =
            egui::ColorImage::from_rgba_unmultiplied([size.w as usize, size.h as usize], &rgba);
        let texture = match &mut self.texture {
            Some(texture) => {
                texture.set(image, egui::TextureOptions::NEAREST);
                texture.clone()
            }
            None => self
                .texture
                .insert(
                    ui.ctx()
                        .load_texture("menu-preview", image, egui::TextureOptions::NEAREST),
                )
                .clone(),
        };
        let response = ui.add(egui::Image::new(&texture).sense(egui::Sense::click()));
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let point = Point {
                x: (pos.x - response.rect.left()) as i32,
                y: (pos.y - response.rect.top()) as i32,
            };
            if let Some((index, part)) = rows.hit(menu, point) {
                menu.tap(index, part);
            }
        }
        ui.weak("Click a row, a minus or a plus to try it. Values tried here are not saved.");
    }
}

impl App {
    /// Edit the rig's menus; nothing is written until Save is pressed.
    pub(crate) fn menus_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.menus_dialog.take() else {
            return;
        };
        let Some(session) = self.rig.as_ref() else {
            return;
        };
        let modes = session.rig.modes.clone();
        let names: Vec<String> = session.rig.menus.iter().map(|m| m.name.clone()).collect();
        // A draft belongs to one rig file, not to whichever is open now.
        if d.rig_path
            .as_ref()
            .is_some_and(|path| *path != session.path)
        {
            d = MenusDialog::new(&session.text, &names, &modes);
        }
        d.rig_path = Some(session.path.clone());
        let rig_text = session.text.clone();
        let path = session.path.display().to_string();

        let mut open = true;
        let mut go: Option<Option<usize>> = None;
        let (mut save, mut delete) = (false, false);
        let before = d.draft.clone();
        egui::Window::new("Menus")
            .id(egui::Id::new("menus"))
            .collapsible(false)
            .resizable(true)
            .default_width(820.0)
            .default_height((ctx.screen_rect().height() - 100.0).clamp(300.0, 760.0))
            .max_height((ctx.screen_rect().height() - 48.0).max(180.0))
            .vscroll(true)
            .open(&mut open)
            .show(ctx, |ui| {
                if !d.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &d.error);
                }
                if !d.success.is_empty() {
                    ui.label(&d.success);
                }
                ui.label("A menu lives in the rig, so what a driver sets survives a mode change. A scene shows one with a menu widget that names it.");
                ui.separator();

                let dirty = d.dirty();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Menu");
                    for (i, name) in names.iter().enumerate() {
                        let picked = d.index == Some(i);
                        let button = ui.add_enabled(picked || !dirty, egui::SelectableLabel::new(picked, name));
                        if button.on_disabled_hover_text("Save or revert this menu first.").clicked() && !picked {
                            go = Some(Some(i));
                        }
                    }
                    if d.index.is_none() {
                        let _ = ui.selectable_label(true, "new menu");
                    } else if ui
                        .add_enabled(!dirty, egui::Button::new("New menu"))
                        .on_disabled_hover_text("Save or revert this menu first.")
                        .clicked()
                    {
                        go = Some(None);
                    }
                });
                ui.separator();

                let wide = ui.available_width() >= 760.0;
                let form = |ui: &mut egui::Ui, d: &mut MenusDialog| {
                    egui::Grid::new("menu-head").num_columns(2).show(ui, |ui| {
                        ui.label("Name").on_hover_text("What a scene's menu widget names. Changing it means changing the scenes that show it.");
                        ui.text_edit_singleline(&mut d.draft.name);
                        ui.end_row();
                        ui.label("Title").on_hover_text("What a driver reads at the top.");
                        ui.text_edit_singleline(&mut d.draft.title);
                        ui.end_row();
                    });
                    ui.checkbox(&mut d.draft.every_setting, "Every display setting, in the bus spec's order")
                        .on_hover_text("The menu grows a row whenever the spec grows a setting. It has no rows of its own.");
                    if !d.draft.every_setting {
                        rows::editor(ui, &mut d.draft.items, &modes);
                    }
                };
                if wide {
                    ui.columns(2, |cols| {
                        form(&mut cols[0], &mut d);
                        d.preview(&mut cols[1], &modes);
                    });
                } else {
                    form(ui, &mut d);
                    ui.separator();
                    d.preview(ui, &modes);
                }

                ui.separator();
                let problem = d.draft.problem();
                if let Some(problem) = &problem {
                    ui.colored_label(ui.visuals().warn_fg_color, problem);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(d.dirty() && problem.is_none(), egui::Button::new("Save menu to rig"))
                        .on_hover_text(format!("Writes immediately: {path}. Ctrl+Z does not undo it."))
                        .clicked()
                    {
                        save = true;
                    }
                    if ui.add_enabled(d.dirty(), egui::Button::new("Revert")).clicked() {
                        match d.index {
                            Some(_) => d.draft = d.baseline.clone(),
                            None => go = Some(names.first().map(|_| 0)),
                        }
                    }
                    if d.index.is_some() {
                        if d.confirm_delete {
                            ui.label("Scenes showing this menu will draw a placeholder.");
                            delete = ui.button("Delete").clicked();
                            if ui.button("Cancel").clicked() {
                                d.confirm_delete = false;
                            }
                        } else if ui.button("Delete menu…").clicked() {
                            d.confirm_delete = true;
                        }
                    }
                });
                if d.dirty() {
                    ui.weak("Unsaved menu draft.");
                }
            });
        if before != d.draft {
            d.success.clear();
            d.error.clear();
        }

        if save {
            match self.save_menu(d.index, &d.draft) {
                Ok(()) => {
                    // A new menu lands at the end of the list.
                    let index = d.index.unwrap_or(names.len());
                    d.open(Some(index), d.draft.clone());
                    d.error.clear();
                    d.success = format!("Saved to disk: {}", self.status);
                }
                Err(error) => d.error = error,
            }
        } else if delete && let Some(index) = d.index {
            match self.delete_menu(index) {
                Ok(()) => {
                    let session = self.rig.as_ref().expect("a rig was just written");
                    let names: Vec<String> =
                        session.rig.menus.iter().map(|m| m.name.clone()).collect();
                    d = MenusDialog::new(&session.text, &names, &modes);
                    d.rig_path = Some(session.path.clone());
                    d.success = format!("Saved to disk: {}", self.status);
                }
                Err(error) => d.error = error,
            }
        } else if let Some(next) = go {
            let draft = match next {
                Some(i) => MenuDraft::of(&rig_text, i, &modes),
                None => Some(MenuDraft::fresh(&names, &modes)),
            };
            match draft {
                Some(draft) => d.open(next.filter(|_| !names.is_empty()), draft),
                None => d.open(None, MenuDraft::fresh(&names, &modes)),
            }
        }
        if open {
            self.menus_dialog = Some(d);
        }
    }
}

/// A row kind's fields, for the row editor.
pub(super) fn kind_picker(ui: &mut egui::Ui, id: usize, item: &mut ItemDraft) {
    egui::ComboBox::from_id_salt(("menu-row-kind", id))
        .selected_text(item.kind.label())
        .show_ui(ui, |ui| {
            for kind in Kind::ALL {
                if ui
                    .selectable_label(item.kind == kind, kind.label())
                    .clicked()
                {
                    item.kind = kind;
                }
            }
        });
}
