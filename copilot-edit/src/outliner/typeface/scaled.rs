// SPDX-License-Identifier: GPL-3.0-only
//! Re-cutting a label's atlas when the label is scaled.
//!
//! A label magnifies its font in whole steps, which is the best an atlas
//! somebody else made can do. One the editor cut has its typeface beside it,
//! so it is cut again at the size the label was scaled to, and at the width
//! a stretch in one direction asks for.

use std::path::Path;

use copilot::scene::{Step, locate};
use copilot::widget::{Kind, NodeId, Tree};

use super::{Cut, SIZES, WIDTHS, cut_atlas, made, source_of, with_font};

/// A scale factor as the two lengths it was measured from: new over old.
type Ratio = (u32, u32);

/// How far from square a scaling may be and still leave a face's width
/// alone. A small box scaled evenly comes out a pixel off square, and that
/// is rounding, not a wish for a wider face.
const SQUARE: f64 = 0.03;

/// The scene as it was before a scaling.
pub(crate) struct Before<'a> {
    /// Its text.
    pub text: &'a str,
    /// The tree that text built.
    pub tree: &'a Tree,
    /// The font files it listed, by which a label's font number is named.
    pub files: &'a [String],
}

/// `cut` as it should be after being scaled by `fx` across and `fy` down.
fn scaled_cut(cut: &Cut, fx: Ratio, fy: Ratio) -> Cut {
    let (fx, fy) = (
        f64::from(fx.0) / f64::from(fx.1.max(1)),
        f64::from(fy.0) / f64::from(fy.1.max(1)),
    );
    let size = (f64::from(cut.size) * fy).round();
    let stretch = if fy > 0.0 { fx / fy } else { 1.0 };
    let width = if (stretch - 1.0).abs() < SQUARE {
        f64::from(cut.width)
    } else {
        (f64::from(cut.width) * stretch).round()
    };
    Cut {
        face: cut.face.clone(),
        size: size.clamp(f64::from(SIZES.0), f64::from(SIZES.1)) as u16,
        width: width.clamp(f64::from(WIDTHS.0), f64::from(WIDTHS.1)) as u16,
        bold: cut.bold,
    }
}

/// `after`, which is `before` scaled by `fx` and `fy`, with every label on an
/// editor-made atlas given one cut at its new size, and the count of labels
/// whose new size could not be cut and were left as the scaling made them.
///
/// `roots` are the widgets that were scaled, or `None` for the whole scene.
/// `None` when no label changes.
pub(crate) fn rescaled(
    before: &Before<'_>,
    after: &str,
    roots: Option<&[NodeId]>,
    (fx, fy): (Ratio, Ratio),
    dir: &Path,
) -> Option<(String, usize)> {
    let tree = before.tree;
    let scaled = |id: NodeId| {
        roots.is_none_or(|roots| {
            roots
                .iter()
                .any(|&r| r == id || crate::node::is_inside(tree, id, r))
        })
    };
    let mut out = after.to_string();
    let (mut changed, mut failed) = (false, 0usize);
    for id in (1..tree.len() as u32).map(NodeId) {
        let Some(Kind::Label { font, .. }) = tree.get(id).map(|n| &n.kind) else {
            continue;
        };
        if !scaled(id) {
            continue;
        }
        let Some(old) = made(*font, before.files) else {
            continue;
        };
        let new = scaled_cut(&old, fx, fy);
        let Some(source) = source_of(dir, &old.face).filter(|_| new != old) else {
            continue;
        };
        let Some(path) = tree.document_path(id).map(|p| crate::ops::doc_path(&p)) else {
            continue;
        };
        let Ok(listed) = cut_atlas(dir, &source, &new) else {
            failed += 1;
            continue;
        };
        let font = format!("\"{}\"", new.name());
        let Some(mut next) = copilot::scene::set(&out, &path, "font", &font) else {
            continue;
        };
        // The size is in the atlas now, so the whole-step magnification the
        // scaling gave the label goes back to what it was.
        let mut at = path.clone();
        at.push(Step::Key("scale"));
        if let Some(was) = locate(before.text, &at).and_then(|s| before.text.get(s.start..s.end))
            && let Some(kept) = copilot::scene::set(&next, &path, "scale", was.trim())
        {
            next = kept;
        }
        if let Some(listing) = with_font(&next, &listed) {
            out = listing;
            changed = true;
        }
    }
    (changed || failed > 0).then_some((out, failed))
}
