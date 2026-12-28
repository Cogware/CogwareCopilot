// SPDX-License-Identifier: GPL-3.0-only
//! Property rows that are not one box per field: optional fields that can be
//! taken off again, a label's font, and a bound reading in its own units.

use copilot::scene::Binding;
use copilot::widget::{BindTarget, Kind};

use crate::inspect::lamp;

/// The optional fields `kind` has set, each with the button that takes it
/// off again.
pub(super) fn removals(kind: &Kind) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    match kind {
        Kind::Arc {
            cursor: Some(_), ..
        } => out.push(("cursor", "Remove marker")),
        Kind::SegBar { cursor, accent, .. } => {
            if cursor.is_some() {
                out.push(("cursor", "Remove marker"));
            }
            if accent.is_some() {
                out.push(("accent", "Remove accent"));
            }
        }
        Kind::Sweep(look) if look.accent.is_some() => out.push(("accent", "Remove accent")),
        Kind::SevenSeg { style, .. } if !style.backing.is_transparent() => {
            out.push(("backing", "Remove digit blocks"));
        }
        Kind::Polygon { rim, .. } if rim.color.is_some() => {
            out.push(("stroke", "Remove outline"));
        }
        Kind::Chart {
            fade_to: Some(_), ..
        } => out.push(("fade_to", "Remove fade")),
        Kind::Led {
            symbol,
            mask,
            print,
            ..
        } => {
            if lamp::has_own_unlit(kind) {
                out.push(("off", "Reset unlit colour"));
            }
            if symbol.is_some() && mask.is_some() {
                out.push(("mask", "Remove symbol colour"));
            }
            if print.border.is_some() {
                out.push(("border", "Remove border"));
            }
        }
        _ => {}
    }
    out
}

/// A label's font row. `Some(Some(name))` is a font picked, as the scene
/// writes it, and `Some(None)` is the host's own picked, which is the field
/// taken off.
pub(super) fn font_row(ui: &mut egui::Ui, font: u32, files: &[String]) -> Option<Option<String>> {
    let host = copilot::font::HOST;
    let now = copilot::font::name_of(font, files).unwrap_or(host);
    let names = core::iter::once(host)
        .chain(copilot::font::BUILTIN.iter().map(|(name, _)| *name))
        .chain(files.iter().map(|file| copilot::font::stem(file)));
    let mut picked = now;
    ui.horizontal(|ui| {
        ui.label("Font").on_hover_text(
            "The built-in 5x7 face, one of the compiled-in Hack faces by pixel size, or an \
             atlas listed in the scene's \"fonts\". Typeface below cuts one from a TrueType \
             file.\nScene field: font",
        );
        egui::ComboBox::from_id_salt("label-font")
            .selected_text(font_title(now))
            .show_ui(ui, |ui| {
                for name in names {
                    ui.selectable_value(&mut picked, name, font_title(name));
                }
            });
    });
    (picked != now).then(|| (picked != host).then(|| format!("\"{picked}\"")))
}

fn font_title(name: &str) -> String {
    if name == copilot::font::HOST {
        "Built-in 5x7".to_owned()
    } else {
        name.to_owned()
    }
}

/// The binding that gives the fraction in `key` a scale of its own, if one
/// of `bindings` does: `value` and a lamp's `level` are the reading, and
/// `height` is a bank's second axis. A tell-tale is on or off and has none.
pub(crate) fn scale_of<'a>(key: &str, bindings: &[&'a Binding]) -> Option<&'a Binding> {
    let target = match key {
        "value" | "level" => BindTarget::Reading,
        "height" => BindTarget::Height,
        _ => return None,
    };
    bindings
        .iter()
        .copied()
        .find(|b| b.target == target && b.indicator.is_none() && b.max != b.min)
}

/// The value `fraction` stands for on `b`'s scale, rounded to what a person
/// would type, with the scale's ends and the step a drag should take.
///
/// Rounded because the scene stores the fraction: 1000 rpm written and read
/// back is 1000.0001, and a box showing that invites correcting it.
pub(crate) fn shown_on(b: &Binding, fraction: f32) -> (f32, (f32, f32), f32) {
    let (lo, hi) = (b.min.min(b.max), b.min.max(b.max));
    let step = step_for(hi - lo);
    let shown = (b.value_at(fraction) / step).round() * step;
    (shown.clamp(lo, hi), (lo, hi), step)
}

/// A power of ten about a thousandth of `span`: 1 across 7000 rpm, 0.001
/// across the six volts of a battery gauge.
fn step_for(span: f32) -> f32 {
    let mut step = 1000.0f32;
    while step * 1000.0 > span && step > 0.001 {
        step /= 10.0;
    }
    step
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bound(widget: &str) -> (Kind, Vec<Binding>) {
        let source =
            format!(r#"{{"width":10,"height":10,"root":{{"rect":[0,0,10,10],{widget}}}}}"#);
        let scene = copilot::scene::build_scene(&copilot::scene::parse(&source).unwrap()).unwrap();
        let id = scene.tree.get(copilot::widget::ROOT).unwrap().children[0];
        (scene.tree.get(id).unwrap().kind.clone(), scene.bindings)
    }

    #[test]
    fn a_bound_reading_is_typed_in_its_own_units_and_reads_back_round() {
        let (_, bindings) = bound(r#""type":"bar","bind":{"gauge":"RPM","min":400,"max":7500}"#);
        let refs: Vec<&Binding> = bindings.iter().collect();
        let b = scale_of("value", &refs).expect("a bar's value has a scale");
        assert!(scale_of("height", &refs).is_none());
        assert!(scale_of("glow", &refs).is_none());
        let (shown, ends, step) = shown_on(b, b.fraction(1000.0));
        assert_eq!((shown, ends, step), (1000.0, (400.0, 7500.0), 1.0));
        assert_eq!(shown_on(b, 0.0).0, 400.0);
        assert_eq!(shown_on(b, 7.0).0, 7500.0);
    }

    #[test]
    fn a_small_scale_steps_in_hundredths_and_a_lamp_has_none() {
        let (_, bindings) = bound(r#""type":"bar","bind":{"gauge":"BAT_VOL","min":10,"max":16}"#);
        let (shown, _, step) = shown_on(&bindings[0], bindings[0].fraction(13.8));
        assert!((step - 0.001).abs() < 1e-6 && (shown - 13.8).abs() < 1e-3);

        let (_, bindings) = bound(r#""type":"led","bind":{"indicator":"OIL_PRESSURE"}"#);
        let refs: Vec<&Binding> = bindings.iter().collect();
        assert!(scale_of("level", &refs).is_none());
    }

    #[test]
    fn each_optional_field_that_is_set_can_be_taken_off() {
        let (plain, _) = bound(r#""type":"led""#);
        assert!(removals(&plain).is_empty());
        let (lamp, _) =
            bound(r##""type":"led","off":"#202020ff","symbol":"oil","mask":"#000000ff""##);
        let fields: Vec<_> = removals(&lamp).into_iter().map(|(f, _)| f).collect();
        assert_eq!(fields, ["off", "mask"]);
        let (bank, _) = bound(r##""type":"segbar","accent":"#00ff00ff","cursor":"#ffffffff""##);
        let fields: Vec<_> = removals(&bank).into_iter().map(|(f, _)| f).collect();
        assert_eq!(fields, ["cursor", "accent"]);
        let (digits, _) = bound(r##""type":"sevenseg","text":"8","backing":"#101010ff""##);
        assert_eq!(removals(&digits), [("backing", "Remove digit blocks")]);
        let (digits, _) = bound(r#""type":"sevenseg","text":"8""#);
        assert!(removals(&digits).is_empty());
    }
}
