// SPDX-License-Identifier: GPL-3.0-only
//! Scaling some widgets together, with everything inside them.
//!
//! The same splice [`super::rescale`] does to a whole scene, kept to the
//! widgets named: a gauge built from a face, a scale and a needle is one
//! thing to the person resizing it, and has to come out as the same gauge.

use copilot::Rect;
use copilot::scene::{Step, locate};
use copilot::widget::{NodeId, Tree};

use super::{Measure, measured, scaled};

/// A scale factor as the two lengths it was measured from: new over old.
type Ratio = (u32, u32);

/// A span of the source and what replaces it.
type Splice = (core::ops::Range<usize>, String);

/// Rewrite `src` so that `roots`, which together filled `from` on the
/// display, fill `to`, their contents scaling with them.
///
/// `None` when `from` is empty or a widget's `rect` cannot be found, and
/// nothing is written then.
pub(crate) fn scale_widgets(
    src: &str,
    tree: &Tree,
    roots: &[NodeId],
    from: Rect,
    to: Rect,
) -> Option<String> {
    if from.size.w == 0 || from.size.h == 0 {
        return None;
    }
    let fx: Ratio = (to.size.w.max(1), from.size.w);
    let fy: Ratio = (to.size.h.max(1), from.size.h);
    // A thickness has no axis, so it follows whichever grew less.
    let thin = if u64::from(fx.0) * u64::from(fy.1) <= u64::from(fy.0) * u64::from(fx.1) {
        fx
    } else {
        fy
    };
    let paths: Vec<Vec<usize>> = roots
        .iter()
        .map(|&id| tree.document_path(id))
        .collect::<Option<_>>()?;

    let mut edits: Vec<Splice> = Vec::new();
    for (&root, path) in roots.iter().zip(&paths) {
        // A widget inside another one being scaled is carried by it.
        let carried = paths
            .iter()
            .any(|p| p.len() < path.len() && path.starts_with(p));
        if carried {
            continue;
        }
        let (node, abs) = (tree.get(root)?, tree.absolute_rect(root)?);
        // Edges rather than a corner and a size, so two widgets that touched
        // still touch afterwards.
        let edge = |v: i32, origin: i32, target: i32, f: Ratio| {
            i64::from(target) + scaled(i64::from(v) - i64::from(origin), f.0, f.1)
        };
        let (l, r) = (
            edge(abs.left(), from.left(), to.left(), fx),
            edge(abs.right(), from.left(), to.left(), fx),
        );
        let (t, b) = (
            edge(abs.top(), from.top(), to.top(), fy),
            edge(abs.bottom(), from.top(), to.top(), fy),
        );
        let off = (
            i64::from(abs.left()) - i64::from(node.rect.left()),
            i64::from(abs.top()) - i64::from(node.rect.top()),
        );
        let rect = [l - off.0, t - off.1, (r - l).max(1), (b - t).max(1)];
        let at = steps(path);
        widget(src, tree, root, &at, rect, (fx, fy, thin), &mut edits)?;
        inside(src, tree, root, &at, (fx, fy, thin), &mut edits)?;
    }

    edits.sort_by_key(|(span, _)| core::cmp::Reverse(span.start));
    let mut out = String::from(src);
    for (span, text) in edits {
        out.replace_range(span, &text);
    }
    Some(out)
}

/// The document path to the widget at `indices` below the root.
fn steps(indices: &[usize]) -> Vec<Step<'static>> {
    let mut path = vec![Step::Key("root")];
    for &i in indices {
        path.push(Step::Key("children"));
        path.push(Step::Index(i));
    }
    path
}

/// Queue the edits for everything inside `id`, whose own path is `at`.
fn inside(
    src: &str,
    tree: &Tree,
    id: NodeId,
    at: &[Step<'static>],
    (fx, fy, thin): (Ratio, Ratio, Ratio),
    edits: &mut Vec<Splice>,
) -> Option<()> {
    for (i, &child) in tree.get(id)?.children.iter().enumerate() {
        let mut path = at.to_vec();
        path.push(Step::Key("children"));
        path.push(Step::Index(i));
        // Already relative to its parent, so each edge scales about zero.
        let r = tree.get(child)?.rect;
        let (l, right) = (
            scaled(i64::from(r.left()), fx.0, fx.1),
            scaled(i64::from(r.right()), fx.0, fx.1),
        );
        let (t, bottom) = (
            scaled(i64::from(r.top()), fy.0, fy.1),
            scaled(i64::from(r.bottom()), fy.0, fy.1),
        );
        let rect = [l, t, (right - l).max(1), (bottom - t).max(1)];
        widget(src, tree, child, &path, rect, (fx, fy, thin), edits)?;
        inside(src, tree, child, &path, (fx, fy, thin), edits)?;
    }
    Some(())
}

/// Queue one widget's new `rect` and its pixel measurements.
fn widget(
    src: &str,
    tree: &Tree,
    id: NodeId,
    at: &[Step<'static>],
    [x, y, w, h]: [i64; 4],
    (fx, fy, thin): (Ratio, Ratio, Ratio),
    edits: &mut Vec<Splice>,
) -> Option<()> {
    let mut path = at.to_vec();
    path.push(Step::Key("rect"));
    let span = locate(src, &path)?;
    edits.push((span.start..span.end, format!("[{x}, {y}, {w}, {h}]")));
    for (field, how) in measured(&tree.get(id)?.kind) {
        let mut p = at.to_vec();
        p.extend(field);
        // A field the author left to its default, or wrote as something
        // other than a whole number, stays as it is.
        let Some(span) = locate(src, &p) else {
            continue;
        };
        let Some(current) = src
            .get(span.start..span.end)
            .and_then(|t| t.trim().parse::<i64>().ok())
        else {
            continue;
        };
        let least = match how {
            Measure::Magnification => 1,
            // A line that was there must not round away to nothing.
            Measure::Thickness | Measure::Across | Measure::Down => current.clamp(0, 1),
            Measure::Shift => i64::MIN,
        };
        let by = match how {
            Measure::Across => fx,
            Measure::Down => fy,
            _ => thin,
        };
        let out = scaled(current, by.0, by.1).max(least);
        edits.push((span.start..span.end, out.to_string()));
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r##"{
  "width": 400, "height": 200,
  "root": { "type": "panel", "rect": [0, 0, 400, 200], "children": [
    // a gauge
    { "type": "panel", "rect": [100, 50, 100, 100], "name": "gauge", "children": [
      { "type": "arc", "rect": [10, 10, 80, 80], "thickness": 6 },
      { "type": "label", "rect": [20, 40, 60, 20], "text": "x", "scale": 2 } ] },
    { "type": "bar", "rect": [200, 50, 50, 100], "name": "beside" },
    { "type": "bar", "rect": [300, 0, 10, 10], "name": "apart" } ] } }"##;

    fn tree() -> Tree {
        copilot::scene::build(&copilot::scene::parse(DOC).unwrap()).unwrap()
    }

    fn named(tree: &Tree, name: &str) -> NodeId {
        (0..tree.len() as u32)
            .map(NodeId)
            .find(|id| {
                tree.get(*id)
                    .is_some_and(|n| n.name.as_deref() == Some(name))
            })
            .unwrap()
    }

    #[test]
    fn a_widget_takes_its_contents_and_their_line_weights_with_it() {
        let t = tree();
        let gauge = named(&t, "gauge");
        let out = scale_widgets(
            DOC,
            &t,
            &[gauge],
            Rect::new(100, 50, 100, 100),
            Rect::new(100, 50, 200, 200),
        )
        .unwrap();
        assert!(out.contains("[100, 50, 200, 200]"), "{out}");
        assert!(out.contains("[20, 20, 160, 160]"), "{out}");
        assert!(out.contains(r#""thickness": 12"#), "{out}");
        assert!(out.contains(r#""scale": 4"#), "{out}");
        assert!(out.contains("// a gauge"), "{out}");
        assert!(out.contains("[300, 0, 10, 10]"), "the rest moved: {out}");
        assert!(copilot::scene::build(&copilot::scene::parse(&out).unwrap()).is_ok());
    }

    #[test]
    fn a_readout_takes_its_segments_and_its_blocks_with_it() {
        let doc = r##"{ "width": 400, "height": 300, "root": { "type": "panel",
          "rect": [0, 0, 400, 300], "children": [
            { "type": "sevenseg", "rect": [10, 10, 100, 40], "name": "n", "text": "88",
              "thickness": 4, "backing": "#101010ff", "backing_gap": 2, "pad": 3,
              "backing_radius": 5, "digit_width": 21, "segment_gap": 1, "slant": 10 } ] } }"##;
        let t = copilot::scene::build(&copilot::scene::parse(doc).unwrap()).unwrap();
        let (from, to) = (Rect::new(10, 10, 100, 40), Rect::new(10, 10, 200, 80));
        let out = scale_widgets(doc, &t, &[named(&t, "n")], from, to).unwrap();
        for grown in [
            r#""thickness": 8"#,
            r#""backing_gap": 4"#,
            r#""pad": 6"#,
            r#""backing_radius": 10"#,
            r#""digit_width": 42"#,
            r#""segment_gap": 2"#,
            // An angle is not a length.
            r#""slant": 10"#,
        ] {
            assert!(out.contains(grown), "{grown}: {out}");
        }
    }

    #[test]
    fn a_ruled_plate_takes_its_ruling_with_it_along_each_axis() {
        let doc = r##"{ "width": 400, "height": 300, "root": { "type": "panel",
          "rect": [0, 0, 400, 300], "children": [
            { "type": "grid", "rect": [10, 10, 100, 40], "name": "n",
              "pitch_x": 10, "pitch_y": 8, "width": 2, "major_every": 4, "major_width": 3 } ] } }"##;
        let t = copilot::scene::build(&copilot::scene::parse(doc).unwrap()).unwrap();
        let (from, to) = (Rect::new(10, 10, 100, 40), Rect::new(10, 10, 300, 80));
        let out = scale_widgets(doc, &t, &[named(&t, "n")], from, to).unwrap();
        for grown in [
            r#""pitch_x": 30, "pitch_y": 16, "width": 4"#,
            r#""major_every": 4, "major_width": 6"#,
        ] {
            assert!(out.contains(grown), "{grown}: {out}");
        }
    }

    #[test]
    fn widgets_scaled_together_keep_their_places_in_the_group() {
        let t = tree();
        let both = [named(&t, "gauge"), named(&t, "beside")];
        let out = scale_widgets(
            DOC,
            &t,
            &both,
            Rect::new(100, 50, 150, 100),
            Rect::new(100, 50, 75, 50),
        )
        .unwrap();
        // Still side by side with no gap between them.
        assert!(out.contains("[100, 50, 50, 50]"), "{out}");
        assert!(out.contains("[150, 50, 25, 50]"), "{out}");
        assert!(out.contains(r#""thickness": 3"#), "{out}");
        assert!(out.contains(r#""scale": 1"#), "{out}");
    }

    #[test]
    fn a_child_selected_with_its_parent_is_scaled_once() {
        let t = tree();
        let gauge = named(&t, "gauge");
        let arc = t.get(gauge).unwrap().children[0];
        let (from, to) = (Rect::new(100, 50, 100, 100), Rect::new(100, 50, 50, 50));
        let alone = scale_widgets(DOC, &t, &[gauge], from, to);
        let with_child = scale_widgets(DOC, &t, &[gauge, arc], from, to);
        assert!(alone.is_some());
        assert_eq!(alone, with_child);
    }

    #[test]
    fn nothing_is_scaled_from_an_empty_box() {
        let t = tree();
        let gauge = named(&t, "gauge");
        let empty = Rect::new(0, 0, 0, 10);
        assert_eq!(scale_widgets(DOC, &t, &[gauge], empty, empty), None);
    }
}
