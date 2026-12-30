// SPDX-License-Identifier: GPL-3.0-only
#![deny(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

//! A visual editor for copilot scene files.
//!
//! The editor holds the scene *as text* and re-parses it on every change,
//! rather than holding a widget tree and serialising on save. That keeps one
//! source of truth: a file edited by hand is exactly as valid as one the
//! editor produced, and the preview is what `copilot::scene::parse` makes of
//! the buffer, drawn by the same renderer a Pi would use.

mod add;
mod arrange;
mod assets;
mod bind_ui;
mod canvas;
mod card;
mod check;
mod clip;
mod close;
mod curve;
mod datalog;
mod document;
mod drive;
mod gpio_strip;
mod handle;
mod help;
mod history;
mod inspect;
mod layout;
mod menu;
mod menus;
mod menus_ui;
mod modes;
mod modes_ui;
mod newdoc;
mod newrig;
mod node;
mod ops;
mod outliner;
mod pins;
mod pins_ui;
mod place;
mod playback_ui;
mod preview;
mod rescale;
mod rig;
mod select;
mod shrink;
mod simulation;
mod snap;
mod starter;
mod theme;
mod toolbar;
mod touch_ui;
mod ui;
mod upload;
mod view;
mod zones_ui;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::time::Instant;

use copilot::widget::{NodeId, ROOT};
use drive::Driver;
use handle::Handle;
pub(crate) use node::rect_text;
use node::{describe_node, is_inside};
use preview::Preview;
use snap::Guides;
pub(crate) use starter::{EXAMPLES, STARTER, alloc_array, kind_name};

/// How close, in screen points, a dragged edge has to come to a neighbour's
/// line before it is pulled onto it.
const SNAP_PX: f32 = 7.0;

/// How far a Shift-arrow moves the selection. Ten rather than a power of two,
/// so a nudged widget lands on a number worth having in the file.
const COARSE_NUDGE: i32 = 10;

/// Which pane the side panel is showing.
///
/// Tabbed rather than stacked: the panes are consulted one at a time, and the
/// width is better spent on the preview.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pane {
    /// The selected widget's properties.
    Props,
    /// The scene file as text.
    Source,
    /// The sliders that drive named widgets in the preview.
    Values,
}

/// Run a windowless command to completion, exiting non-zero if it failed.
fn headless(name: &str, outcome: Result<(), String>) -> eframe::Result<()> {
    if let Err(e) = outcome {
        eprintln!("{name}: {e}");
        std::process::exit(1);
    }
    Ok(())
}

fn main() -> eframe::Result<()> {
    // `copilot-edit [FILE|RIG] [--select NAME,NAME...] [--pane properties|scene|values]
    //               [--new] [--modes] [--curve] [--pins] [--menus]`, or one of the
    // windowless commands `--check-log`, `--watch`, `--console`, `--network`, `--push`
    // and `--card-image`.
    // The window flags exist so a scene can be opened straight onto the
    // widget in question, and so the editor can be photographed in a state
    // that otherwise needs a mouse.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if has("--check-log") {
        return headless("check-log", upload::cli::check_log(&args));
    }
    if has("--watch") {
        return headless("watch", upload::cli::watch(&args));
    }
    if has("--console") {
        return headless("console", upload::cli::console(&args));
    }
    if has("--network") {
        return headless("network", upload::cli::network(&args));
    }
    if has("--card-image") || has("--card-write") || has("--flash") {
        return headless("board", card::cli(&args));
    }
    if has("--push") {
        return headless("push", upload::cli::run(&args));
    }
    let after = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
    };
    let path = args
        .iter()
        .enumerate()
        .find(|(i, a)| {
            !a.starts_with("--")
                && !args
                    .get(i.wrapping_sub(1))
                    .is_some_and(|f| f.starts_with("--"))
        })
        .map(|(_, a)| PathBuf::from(a));
    let select: Vec<String> = after("--select")
        .map(|names| names.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let fresh = has("--new");
    let modes = has("--modes");
    let curve = has("--curve");
    let pins = has("--pins");
    let menus = has("--menus");
    let pane = match after("--pane").map(String::as_str) {
        Some("scene") => Pane::Source,
        Some("values") => Pane::Values,
        _ => Pane::Props,
    };
    eframe::run_native(
        "copilot editor",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
            ..Default::default()
        },
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let mut app = App::new(path, &select);
            app.pane = pane;
            if fresh {
                app.new_doc = Some(newdoc::NewDoc::default());
            }
            if modes && let Some(showing) = app.rig.as_ref().map(|r| r.mode) {
                app.modes = Some(modes_ui::ModesDialog::new(showing));
            }
            if menus && let Some(r) = app.rig.as_ref() {
                let names: Vec<String> = r.rig.menus.iter().map(|m| m.name.clone()).collect();
                app.menus_dialog = Some(menus_ui::MenusDialog::new(&r.text, &names, &r.rig.modes));
            }
            if pins && let Some(r) = app.rig.as_ref() {
                let (d, count) = (r.active, r.display().pins.count());
                app.pins_dialog = Some(pins_ui::PinsDialog::new(d, count));
            }
            if curve
                && let Some(id) = app.selected
                && let Some((shape, field)) = app
                    .preview
                    .tree
                    .as_ref()
                    .and_then(|t| t.get(id))
                    .and_then(|n| curve::Shape::of(&n.kind))
            {
                app.start_curve(id, shape, field);
            }
            Ok(Box::new(app))
        }),
    )
}

struct App {
    path: Option<PathBuf>,
    text: String,
    dirty: bool,
    /// Separate temporary property drafts when documents reuse a path or node ID.
    document_epoch: u64,
    preview: Preview,
    driver: Driver,
    texture: Option<egui::TextureHandle>,
    started: Instant,
    last_us: u64,
    status: String,
    /// Where a drag started, the primary's rect when it began, and what was
    /// grabbed.
    drag: Option<(copilot::Point, copilot::Rect, Handle)>,
    /// Every widget the current drag is moving, with where each began.
    group: Vec<(NodeId, copilot::Rect)>,
    /// What the arranging tools remember between presses.
    tools: arrange::Tools,
    /// The corners of a rubber-band selection in progress, in scene pixels.
    marquee: Option<(copilot::Point, copilot::Point)>,
    /// Whether a drag is pulled onto its neighbours' lines.
    snapping: bool,
    /// How the preview is framed.
    camera: view::Camera,
    /// The scene pixel in the middle of the canvas, where a new widget lands.
    look_at: Option<copilot::Point>,
    /// Grid spacing in scene pixels. 0 turns it off.
    grid: i32,
    /// The scene size the resolution dialog is proposing, while it is open.
    resize_to: Option<(u32, u32)>,
    /// The scene the new-document dialog is proposing, while it is open.
    new_doc: Option<newdoc::NewDoc>,
    /// The new-cluster dialog, while it is open.
    new_rig: Option<newrig::NewRig>,
    /// The window that sends what is open to the car, and the push it is
    /// carrying if one is running.
    uploader: upload::ui::Uploader,
    /// The window that watches the car, and the link it is watching over.
    monitor: upload::ui::Monitor,
    /// The rig this document is one display of, with the others parked, or
    /// `None` for a scene opened on its own.
    rig: Option<rig::RigSession>,
    /// The Modes dialog, while it is open.
    modes: Option<modes_ui::ModesDialog>,
    /// The Pins dialog, while a display's loom is being edited.
    pins_dialog: Option<pins_ui::PinsDialog>,
    /// The card maker, while its window is open.
    card: Option<card::CardDialog>,
    /// The Check window's findings, while it is open.
    check: Option<Vec<check::Finding>>,
    /// Widgets copied, as scene text, and whether the system clipboard has
    /// yet to be given them.
    clipboard: (String, bool),
    /// The Menus dialog, while one of the rig's menus is being edited.
    menus_dialog: Option<menus_ui::MenusDialog>,
    /// The mode a switch is waiting on an answer about, while the prompt
    /// asking what to do with the unsaved work is up.
    switching: Option<usize>,
    /// A document replacement awaiting Save, Discard or Cancel.
    pending_action: Option<document::Action>,
    /// Whether the built-in editor guide is open.
    help_open: bool,
    /// The curve being shaped on the preview, while one is.
    curve: Option<curve::CurveEdit>,
    /// Whether the unsaved-changes prompt is up.
    asking_close: bool,
    /// Whether a close has been answered and may go through.
    closing: bool,
    /// Which of the side panel's panes is showing.
    pane: Pane,
    /// The lines the current drag snapped to, for drawing guides.
    guides: Guides,
    /// Previous document states, most recent last.
    undo: Vec<String>,
    /// States undone, for redo. Cleared by any new edit.
    redo: Vec<String>,
    /// The gesture the last undo snapshot was taken for, while it continues.
    ///
    /// A drag writes the document every frame; edits that continue the same
    /// gesture share the one snapshot taken when it began, so it undoes whole.
    gesture: Option<egui::Id>,
    /// The primary selection: what the properties pane shows, what the resize
    /// handles belong to, and what a snap is measured from.
    ///
    /// An index into the tree the current text produced, dropped rather than
    /// remapped when the tree changes shape: a stale index would silently
    /// select the wrong widget.
    selected: Option<NodeId>,
    /// The rest of the selection, which moves and is edited with the primary.
    extra: Vec<NodeId>,
    /// The widget under the pointer, on the preview or in the outliner.
    /// Recomputed every frame and never remapped, like `selected`.
    hover: Option<NodeId>,
    /// Whether the outliner should scroll to the selection this frame. Set
    /// by a selection made on the preview and consumed by the outliner.
    reveal: bool,
}

impl App {
    fn new(path: Option<PathBuf>, select: &[String]) -> Self {
        let mut app = Self {
            path,
            uploader: upload::ui::Uploader::default(),
            monitor: upload::ui::Monitor::default(),
            text: String::new(),
            dirty: false,
            document_epoch: 0,
            preview: Preview::new(),
            driver: Driver::default(),
            texture: None,
            started: Instant::now(),
            last_us: 0,
            status: String::new(),
            drag: None,
            group: Vec::new(),
            tools: arrange::Tools::default(),
            marquee: None,
            snapping: true,
            camera: view::Camera::default(),
            look_at: None,
            grid: 0,
            resize_to: None,
            new_doc: None,
            new_rig: None,
            rig: None,
            modes: None,
            pins_dialog: None,
            menus_dialog: None,
            check: None,
            card: None,
            clipboard: (String::new(), false),
            switching: None,
            pending_action: None,
            help_open: false,
            curve: None,
            asking_close: false,
            closing: false,
            pane: Pane::Props,
            guides: Guides::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            gesture: None,
            selected: None,
            extra: Vec::new(),
            hover: None,
            reveal: false,
        };
        // A rig on the command line opens as a rig: the file says what it is
        // by its extension, the one thing knowable before it is read.
        if let Some(p) = app
            .path
            .take_if(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("rig")))
        {
            app.open_rig(p);
        } else if app.path.is_some() {
            app.open_current();
        } else {
            app.text = STARTER.to_string();
            app.reload();
        }
        let ids: Vec<NodeId> = select
            .iter()
            .filter_map(|name| app.preview.tree.as_ref()?.find(name))
            .collect();
        if !ids.is_empty() {
            app.select_many(ids);
        }
        app
    }

    fn base(&self) -> PathBuf {
        self.path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn open_current(&mut self) {
        let Some(p) = self.path.clone() else { return };
        match std::fs::read_to_string(&p) {
            Ok(t) => {
                self.text = t;
                self.dirty = false;
                self.reload();
                self.status = format!(
                    "Opened {}",
                    p.file_name().unwrap_or(p.as_os_str()).to_string_lossy()
                );
            }
            Err(e) => self.status = format!("Cannot read {}: {e}", p.display()),
        }
    }

    fn reload(&mut self) {
        let base = self.base();
        self.preview.load(&self.text, &base);
        self.sync_driver();
        if let Some(t) = &self.preview.tree {
            // A NodeId that no longer exists would select some other widget,
            // so a shrinking tree drops the selection rather than moving it.
            if self.selected.is_some_and(|id| t.get(id).is_none()) {
                self.selected = None;
            }
            self.extra.retain(|&id| t.get(id).is_some());
        }
    }

    /// The rects a drag on `id` should snap against, in `id`'s parent's space.
    ///
    /// The parent's own box comes first, at the origin, then every other
    /// visible widget in the scene: a readout is lined up with the bar in the
    /// next panel as often as with its own siblings. Whatever moves with the
    /// drag is left out, since it would snap the drag to itself.
    fn snap_targets(&self, id: NodeId) -> Vec<copilot::Rect> {
        let Some(tree) = self.preview.tree.as_ref() else {
            return Vec::new();
        };
        let Some(parent_id) = tree.get(id).and_then(|n| n.parent) else {
            return Vec::new();
        };
        let (Some(parent), Some(origin)) = (tree.get(parent_id), tree.absolute_rect(parent_id))
        else {
            return Vec::new();
        };
        let moving = self.members();
        let mut out = vec![copilot::Rect::new(
            0,
            0,
            parent.rect.size.w,
            parent.rect.size.h,
        )];
        for i in 0..tree.len() {
            let Some(other) = u32::try_from(i).ok().map(NodeId) else {
                continue;
            };
            if other == parent_id
                || other == ROOT
                || moving.contains(&other)
                || moving.iter().any(|&m| is_inside(tree, other, m))
            {
                continue;
            }
            if !tree.get(other).is_some_and(|n| n.visible) {
                continue;
            }
            let Some(abs) = tree.absolute_rect(other) else {
                continue;
            };
            out.push(copilot::Rect::new(
                abs.left().saturating_sub(origin.left()),
                abs.top().saturating_sub(origin.top()),
                abs.size.w,
                abs.size.h,
            ));
        }
        out
    }

    /// The document's root widget: the tree root's only child, the one the
    /// file spells `root`.
    fn doc_root(&self) -> Option<NodeId> {
        self.preview
            .tree
            .as_ref()?
            .get(ROOT)?
            .children
            .first()
            .copied()
    }

    /// The widget a click at `p` means, or `None` for the background.
    ///
    /// The document root covers the whole scene, so it is filtered out: a
    /// click that lands on nothing else has to be able to select nothing.
    fn pick(&self, p: copilot::Point) -> Option<NodeId> {
        let tree = self.preview.tree.as_ref()?;
        copilot::widget::hit_test(tree, p)
            .filter(|&id| Some(id) != self.doc_root())
            .or_else(|| copilot::widget::reflection_at(tree, p))
    }

    /// A widget's name and kind, the way the outliner shows it.
    fn describe(&self, id: NodeId) -> String {
        match self.preview.tree.as_ref().and_then(|t| t.get(id)) {
            Some(node) => describe_node(node),
            None => format!("node {}", id.0),
        }
    }
}
