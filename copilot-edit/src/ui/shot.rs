// SPDX-License-Identifier: GPL-3.0-only
//! A picture of the whole window, drawn with no window: the frame's shapes
//! are tessellated and filled into a buffer here.
//!
//! For looking at a layout change, not for asserting on. Run it with
//! `COPILOT_SHOT=out.ppm cargo test -p copilot-edit shot -- --ignored`,
//! optionally with `COPILOT_SHOT_SCENE`, `COPILOT_SHOT_SELECT`,
//! `COPILOT_SHOT_PANE`, `COPILOT_SHOT_OPEN` and `COPILOT_SHOT_SIZE=1600x1000`.

use std::collections::HashMap;

use egui::epaint::{ImageData, Primitive, Vertex};
use egui::{Color32, TextureId};

/// One texture egui has handed over, as premultiplied colours.
struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

impl Texture {
    fn sample(&self, uv: egui::Pos2) -> Color32 {
        let x = ((uv.x * self.size[0] as f32) as usize).min(self.size[0].saturating_sub(1));
        let y = ((uv.y * self.size[1] as f32) as usize).min(self.size[1].saturating_sub(1));
        self.pixels[y * self.size[0] + x]
    }
}

fn pixels_of(image: &ImageData) -> Vec<Color32> {
    match image {
        ImageData::Color(image) => image.pixels.clone(),
        ImageData::Font(image) => image.srgba_pixels(None).collect(),
    }
}

/// Fill one triangle into `out`, blending premultiplied colour over what is
/// there.
fn triangle(
    out: &mut [[u8; 3]],
    size: (usize, usize),
    clip: egui::Rect,
    v: [&Vertex; 3],
    texture: &Texture,
) {
    let edge = |a: egui::Pos2, b: egui::Pos2, p: egui::Pos2| {
        (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
    };
    let area = edge(v[0].pos, v[1].pos, v[2].pos);
    if area == 0.0 {
        return;
    }
    let lo = |f: fn(&Vertex) -> f32| v.iter().map(|v| f(v)).fold(f32::MAX, f32::min);
    let hi = |f: fn(&Vertex) -> f32| v.iter().map(|v| f(v)).fold(f32::MIN, f32::max);
    let x0 = lo(|v| v.pos.x).max(clip.min.x).max(0.0).floor() as usize;
    let y0 = lo(|v| v.pos.y).max(clip.min.y).max(0.0).floor() as usize;
    let x1 = (hi(|v| v.pos.x).min(clip.max.x).ceil().max(0.0) as usize).min(size.0);
    let y1 = (hi(|v| v.pos.y).min(clip.max.y).ceil().max(0.0) as usize).min(size.1);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            let w = [
                edge(v[1].pos, v[2].pos, p) / area,
                edge(v[2].pos, v[0].pos, p) / area,
                edge(v[0].pos, v[1].pos, p) / area,
            ];
            if w.iter().any(|w| *w < 0.0) {
                continue;
            }
            let mix = |f: fn(&Vertex) -> f32| w[0] * f(v[0]) + w[1] * f(v[1]) + w[2] * f(v[2]);
            let texel = texture.sample(egui::pos2(mix(|v| v.uv.x), mix(|v| v.uv.y)));
            let tint = [
                mix(|v| f32::from(v.color.r())),
                mix(|v| f32::from(v.color.g())),
                mix(|v| f32::from(v.color.b())),
                mix(|v| f32::from(v.color.a())),
            ];
            let src = [
                tint[0] * f32::from(texel.r()) / 255.0,
                tint[1] * f32::from(texel.g()) / 255.0,
                tint[2] * f32::from(texel.b()) / 255.0,
                tint[3] * f32::from(texel.a()) / 255.0,
            ];
            let dst = &mut out[y * size.0 + x];
            for c in 0..3 {
                let under = f32::from(dst[c]) * (1.0 - src[3] / 255.0);
                dst[c] = (src[c] + under).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

#[test]
#[ignore = "writes a picture for a person to look at"]
fn shot() {
    let Ok(out_path) = std::env::var("COPILOT_SHOT") else {
        return;
    };
    let (w, h) = std::env::var("COPILOT_SHOT_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1600usize, 1000usize));
    let scene = std::env::var("COPILOT_SHOT_SCENE").ok();
    let mut app = crate::App::new(scene.map(std::path::PathBuf::from), &[]);
    if let Ok(name) = std::env::var("COPILOT_SHOT_SELECT") {
        app.selected = app.preview.tree.as_ref().and_then(|t| t.find(&name));
    }
    if std::env::var("COPILOT_SHOT_CURVE").is_ok()
        && let Some(id) = app.selected
        && let Some(found) = app
            .preview
            .tree
            .as_ref()
            .and_then(|t| crate::curve::Shape::of(&t.get(id)?.kind))
    {
        app.start_curve(id, found.0, found.1);
    }

    match std::env::var("COPILOT_SHOT_PANE").as_deref() {
        Ok("source") => app.pane = crate::Pane::Source,
        Ok("values") => app.pane = crate::Pane::Values,
        _ => {}
    }
    match std::env::var("COPILOT_SHOT_OPEN").as_deref() {
        Ok("help") => app.help_open = true,
        Ok("new") => app.new_doc = Some(crate::newdoc::NewDoc::default()),
        Ok("cluster") => app.new_rig = Some(crate::newrig::NewRig::default()),
        Ok("check") => app.check = Some(app.check_all()),
        Ok("card") => app.card = Some(crate::card::CardDialog::new(0)),
        Ok("boards") => app.card = Some(crate::card::CardDialog::with_boards(0, false)),
        Ok("flash") => app.card = Some(crate::card::CardDialog::on_last_board(2)),
        Ok("board") => app.card = Some(crate::card::CardDialog::with_boards(0, true)),
        Ok("modes") => {
            app.modes = app
                .rig
                .as_ref()
                .map(|r| crate::modes_ui::ModesDialog::new(r.mode));
        }
        Ok("pins") => {
            app.pins_dialog = app
                .rig
                .as_ref()
                .map(|r| crate::pins_ui::PinsDialog::new(r.active, r.display().pins.count()));
        }
        _ => {}
    }

    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(w as f32, h as f32),
        )),
        // What a desktop GPU takes; the default is too small for a scene
        // shown at life size.
        max_texture_side: Some(16_384),
        ..Default::default()
    };
    let mut textures: HashMap<TextureId, Texture> = HashMap::new();
    let mut last = None;
    // A few frames, so panels that size themselves to their content settle.
    for _ in 0..4 {
        let output = ctx.run(input.clone(), |ctx| app.frame(ctx));
        for (id, delta) in &output.textures_delta.set {
            let pixels = pixels_of(&delta.image);
            let size = delta.image.size();
            match delta.pos {
                Some([px, py]) => {
                    let Some(whole) = textures.get_mut(id) else {
                        continue;
                    };
                    for row in 0..size[1] {
                        let at = (py + row) * whole.size[0] + px;
                        whole.pixels[at..at + size[0]]
                            .copy_from_slice(&pixels[row * size[0]..(row + 1) * size[0]]);
                    }
                }
                None => {
                    textures.insert(*id, Texture { size, pixels });
                }
            }
        }
        last = Some(output);
    }
    let output = last.expect("four frames were drawn");
    let mut picture = vec![[0u8; 3]; w * h];
    for clipped in ctx.tessellate(output.shapes, output.pixels_per_point) {
        let Primitive::Mesh(mesh) = clipped.primitive else {
            continue;
        };
        let Some(texture) = textures.get(&mesh.texture_id) else {
            continue;
        };
        for t in mesh.indices.as_chunks::<3>().0 {
            let v = [
                &mesh.vertices[t[0] as usize],
                &mesh.vertices[t[1] as usize],
                &mesh.vertices[t[2] as usize],
            ];
            triangle(&mut picture, (w, h), clipped.clip_rect, v, texture);
        }
    }
    let mut file = format!("P6\n{w} {h}\n255\n").into_bytes();
    file.extend(picture.iter().flatten());
    std::fs::write(&out_path, file).expect("the picture is written");
}
