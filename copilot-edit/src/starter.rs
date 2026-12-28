// SPDX-License-Identifier: GPL-3.0-only
//! What a new document and a new widget start as, what each kind is called,
//! and the finished scenes the editor can open without a file dialog.
//!
//! Apart from the editor's state because none of it changes at run time: it
//! is the vocabulary the rest of the editor speaks in, and a table is easier
//! to check against the scene format than a table buried in a struct's impl.

use copilot::widget::Kind;

use crate::{App, Driver};

mod labels;
pub(crate) mod phone;
pub(crate) mod ready;
pub(crate) use labels::{widget_hint, widget_title};

/// One element wrapped as a single-element array.
///
/// Its own function only so the brackets are written once; getting them wrong
/// produces a document that still parses and has lost a widget.
pub(crate) fn alloc_array(one: &str) -> String {
    format!("[{one}]")
}

/// A new widget of `kind`, at its starting size. Where it lands and how
/// it is scaled for the scene is decided when it is added.
pub(crate) fn starter_widget(kind: &str) -> String {
    if let Some(preset) = phone::widget(kind).or_else(|| ready::widget(kind)) {
        return preset;
    }
    let body = match kind {
        "label" => r##""text": "text", "color": "#ffffff", "align": "center", "valign": "middle""##,
        "bar" => r##""value": 0.5, "fill": "#e6e6e6", "track": "#1e1e1e""##,
        "frame" => r##""color": "#8a8a8a""##,
        "led" => r##""color": "#34c759", "level": 1.0, "glow": 0.15"##,
        "roundrect" => r##""background": "#2a2a2a", "radius": 8"##,
        "arc" => r##""value": 0.6, "thickness": 8, "fill": "#e6e6e6", "track": "#1e1e1e""##,
        "needle" => r##""value": 0.6, "width": 3, "color": "#ff3b30", "hub": 5"##,
        "scale" => {
            r##""ticks": 11, "major_every": 5, "length": 8, "width": 2, "color": "#8a8a8a", "major_color": "#f2f2f2""##
        }
        "line" => {
            r##""points": [[0.0, 1.0], [0.35, 0.3], [0.7, 0.1], [1.0, 0.5]], "width": 2, "color": "#e6e6e6""##
        }
        "chart" => {
            r##""values": [0.2, 0.5, 0.4, 0.8, 0.6, 0.9], "width": 2, "stroke": "#e6e6e6", "fill": "#3a3a3a""##
        }
        "sevenseg" => r##""text": "88", "color": "#f2f2f2", "ghost": "#1e1e1e", "thickness": 5"##,
        "gradient" => r##""from": "#3a3a3a", "to": "#101010", "vertical": true"##,
        "bezel" => r##""thickness": 12, "light": "#f2f2f2", "dark": "#2a2a2a""##,
        "dial" => r##""color": "#1a1a1a", "edge": "#101010", "recess": 8"##,
        "odometer" => r##""text": "012345.6", "digits": 6, "decimals": 1"##,
        "metal" => r##""color": "#b4b8bc", "grain": 0.5, "sheen": 0.4"##,
        "fps" => r##""color": "#f2f2f2", "suffix": " fps""##,
        "sweep" => {
            r##""points": [[0.0, 1.0], [0.7, 0.0], [1.0, 0.0]], "value": 0.6, "segments": 24, "thickness": 14, "upright": true, "fill": "#34c759", "track": "#1e1e1e""##
        }
        "polygon" => r##""points": [[0.0, 0.5], [1.0, 0.0], [1.0, 1.0]], "color": "#34c759""##,
        "ruler" => {
            r##""ticks": 11, "major_every": 5, "length": 8, "width": 1, "color": "#8a8a8a", "major_color": "#f2f2f2""##
        }
        "segbar" => {
            r##""value": 0.6, "segments": 20, "gap": 2, "fill": "#e6e6e6", "track": "#1e1e1e", "warn": 0.7, "warn_fill": "#ffb000", "danger": 0.9, "danger_fill": "#ff3b30""##
        }
        "grid" => r##""pitch_x": 16, "pitch_y": 16, "width": 1, "color": "#262626""##,
        // Two pages to start with, because a pager with one is a panel and
        // there would be nothing to see the swipe do. The panels are named,
        // since naming a page is what lets a button jump straight to it.
        "pager" => {
            r##""axis": "horizontal", "page": 0, "children": [
        { "type": "panel", "rect": [0, 0, 160, 96], "name": "page one", "background": "#141414" },
        { "type": "panel", "rect": [0, 0, 160, 96], "name": "page two", "background": "#1e1e1e" }] "##
        }
        _ => r##""background": "#2a2a2a""##,
    };
    // The dial kinds want a square that a sweep can actually fill; the default
    // strip would hand the author a needle two pixels long.
    let rect = match kind {
        "arc" | "needle" | "scale" => "[8, 8, 96, 96]",
        // Room for a page to be a page rather than a strip.
        "pager" => "[8, 8, 160, 96]",
        "line" | "chart" => "[8, 8, 128, 64]",
        "sevenseg" => "[8, 8, 96, 72]",
        "polygon" => "[8, 8, 64, 64]",
        "ruler" => "[8, 8, 160, 20]",
        "segbar" => "[8, 8, 160, 32]",
        _ => "[8, 8, 64, 24]",
    };
    format!(r#"{{ "type": "{kind}", "rect": {rect}, {body} }}"#)
}

/// The name a widget kind goes by in the outliner and the scene format.
pub(crate) fn kind_name(k: &Kind) -> &'static str {
    match k {
        Kind::Panel { .. } => "panel",
        Kind::Pager { .. } => "pager",
        Kind::Menu { .. } => "menu",
        Kind::Frame { .. } => "frame",
        Kind::Label { .. } => "label",
        Kind::Fps { .. } => "fps",
        Kind::Image { .. } => "image",
        Kind::Anim { .. } => "anim",
        Kind::Bar { .. } => "bar",
        Kind::Led { .. } => "led",
        Kind::RoundRect { .. } => "roundrect",
        Kind::Arc { .. } => "arc",
        Kind::Needle { .. } => "needle",
        Kind::Scale { .. } => "scale",
        Kind::Line { .. } => "line",
        Kind::Chart { .. } => "chart",
        Kind::SevenSeg { .. } => "sevenseg",
        Kind::Gradient { .. } => "gradient",
        Kind::Bezel(_) => "bezel",
        Kind::Dial(_) => "dial",
        Kind::Odometer(_) => "odometer",
        Kind::Metal(_) => "metal",
        Kind::Sweep(_) => "sweep",
        Kind::Polygon { .. } => "polygon",
        Kind::Ruler { .. } => "ruler",
        Kind::SegBar { .. } => "segbar",
        Kind::Grid { .. } => "grid",
        // Kind is #[non_exhaustive], so a newer copilot can add a widget this
        // editor build has never heard of. Showing it as unknown beats
        // refusing to compile against a library that grew.
        _ => "unknown",
    }
}

/// The scenes offered under File > Examples: a label, a line of description,
/// and what it opens.
///
/// Compiled in, because an installed editor has no source tree beside it. So
/// only scenes that draw with no external asset are listed: an embedded copy
/// has no directory to resolve `images` against.
pub(crate) const EXAMPLES: &[(&str, &str, Example)] = &[
    (
        "Instrument cluster",
        "A 320x160 bench panel: labels, bars and an animated reading",
        Example::Scene(include_str!("../../examples/cluster.scene")),
    ),
    (
        "Z31 300ZX replica",
        "The full 2400x900 dashboard, every widget the toolkit has",
        Example::Scene(include_str!("../../examples/z31.scene")),
    ),
    (
        "Z31 rig: cluster and two gauges",
        "The cluster with a MAP and a water gauge beside it, every instrument \
         bound to the bus, in normal, sport and track modes",
        Example::Rig(Z31_RIG),
    ),
    (
        "Touchscreen rig: pages, tell-tales and pins",
        "A round 480x480 screen a finger works: four pages swiped between, \
         lamps bound by name, GPS and the odometer, a menu built from the bus \
         spec's own settings, and six pins wired behind it",
        Example::Rig(TOUCH_RIG),
    ),
];

/// What an entry of [`EXAMPLES`] opens.
pub(crate) enum Example {
    /// One scene, opened with no path so that Save asks where.
    Scene(&'static str),
    /// A rig and its scenes, by file name. A rig is files that name each
    /// other, so these are written to a directory of their own and opened
    /// from there; the status bar says where.
    Rig(&'static [(&'static str, &'static str)]),
}

/// The files of the Z31 rig example, the rig itself first.
const Z31_RIG: &[(&str, &str)] = &[
    ("z31.rig", include_str!("../../examples/z31.rig")),
    (
        "z31-normal.scene",
        include_str!("../../examples/z31-normal.scene"),
    ),
    (
        "z31-sport.scene",
        include_str!("../../examples/z31-sport.scene"),
    ),
    (
        "z31-track.scene",
        include_str!("../../examples/z31-track.scene"),
    ),
    (
        "gauge-left-normal.scene",
        include_str!("../../examples/gauge-left-normal.scene"),
    ),
    (
        "gauge-left-sport.scene",
        include_str!("../../examples/gauge-left-sport.scene"),
    ),
    (
        "gauge-left-track.scene",
        include_str!("../../examples/gauge-left-track.scene"),
    ),
    (
        "gauge-right-normal.scene",
        include_str!("../../examples/gauge-right-normal.scene"),
    ),
    (
        "gauge-right-sport.scene",
        include_str!("../../examples/gauge-right-sport.scene"),
    ),
    (
        "gauge-right-track.scene",
        include_str!("../../examples/gauge-right-track.scene"),
    ),
];

/// The files of the touchscreen rig example, the rig itself first.
///
/// A rig rather than a bare scene because the menus and the pins live in the
/// rig: opened alone, the scene would draw placeholders and have no loom.
const TOUCH_RIG: &[(&str, &str)] = &[
    ("touch.rig", include_str!("../../examples/touch.rig")),
    ("touch.scene", include_str!("../../examples/touch.scene")),
];

impl App {
    /// Load one of the compiled-in examples as the current document, dropping
    /// the old document's history as [`App::start`] does.
    ///
    /// A scene opens with no path, so the first save asks where to put it. A
    /// rig is unpacked to a directory of its own, because its files have to
    /// be able to find each other.
    pub(crate) fn open_example(&mut self, label: &str, example: &Example) {
        match example {
            Example::Scene(text) => {
                self.close_rig();
                self.text = (*text).to_string();
                self.path = None;
                self.undo.clear();
                self.redo.clear();
                self.gesture = None;
                self.dirty = true;
                self.selected = None;
                self.extra.clear();
                self.driver = Driver::default();
                self.reload();
                // Fitted rather than left at whatever the last scene wanted:
                // the Z31 is 2400 wide and opens off the side of the window
                // otherwise.
                self.camera.fit();
                self.status = format!("Opened the {label} example");
            }
            Example::Rig(files) => {
                static NEXT_EXAMPLE: std::sync::atomic::AtomicU64 =
                    std::sync::atomic::AtomicU64::new(0);
                let dir = std::env::temp_dir().join(format!(
                    "copilot-example-{}-{}",
                    std::process::id(),
                    NEXT_EXAMPLE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                ));
                let unpacked = std::fs::create_dir(&dir).and_then(|()| {
                    files
                        .iter()
                        .try_for_each(|(name, text)| std::fs::write(dir.join(name), text))
                });
                if let Err(e) = unpacked {
                    self.status = format!("Could not unpack the example: {e}");
                    return;
                }
                let Some((rig, _)) = files.iter().find(|(n, _)| n.ends_with(".rig")) else {
                    self.status = "The example has no rig file".into();
                    return;
                };
                self.driver = Driver::default();
                self.open_rig(dir.join(rig));
                if self.rig.is_some() {
                    self.status =
                        format!("Opened the {label} example, unpacked to {}", dir.display());
                }
            }
        }
    }
}

/// The scene a new document starts from.
pub(crate) const STARTER: &str = r##"{
  "width": 480,
  "height": 480,
  "root": {
    "type": "panel",
    "rect": [0, 0, 320, 160],
    "background": "#101010",
    "children": [
      { "type": "label", "rect": [16, 16, 200, 20], "name": "title",
        "text": "copilot", "color": "#f2f2f2" },
      { "type": "bar", "rect": [16, 60, 288, 24], "name": "demo",
        "value": 0.4, "fill": "#e6e6e6", "track": "#1e1e1e" }
    ]
  }
}
"##;

#[cfg(test)]
mod tests;
