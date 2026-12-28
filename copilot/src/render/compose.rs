// SPDX-License-Identifier: GPL-3.0-only
//! Painting a widget tree into a surface.
//!
//! The compositor walks the tree once, in document order, so a later sibling
//! paints over an earlier one, and draws each widget clipped to each damage
//! rectangle in turn. A widget straddling two dirty rectangles has to be
//! drawn clipped to each separately: drawing it once against their union
//! would repaint the gap between them, half-erasing a widget there that was
//! never dirty. The rectangles are first made not to overlap, because what
//! is blended where two did would be blended twice; and it is one walk
//! rather than one a rectangle because most of a scene misses most of the
//! damage, and finding that out is most of what a small repaint costs.

use crate::surface::Primitive;
use crate::widget::{Kind, Node, NodeId, ROOT, Tree};
use crate::{Color, Rect, Surface};

use super::draw::draw_kind;
use super::{Damage, Resources};

/// Repaint everything in `tree` that `damage` says has changed.
///
/// The caller is expected to follow this with [`Surface::present`] and then
/// [`Tree::clear_damage`]; keeping those separate lets a double-buffered
/// backend decide for itself when a frame is finished.
pub fn compose<S: Surface + ?Sized>(
    surface: &mut S,
    tree: &Tree,
    damage: &Damage,
    res: Resources<'_>,
) {
    let apart = damage.apart();
    if !apart.is_empty() {
        let clips = apart.rects();
        paint(surface, tree, ROOT, Rect::ZERO, clips, res, Around::ROOT);
    }
}

/// Repaint the whole tree, ignoring damage.
///
/// For the first frame, and for a backend that has just been handed a buffer
/// whose previous contents it cannot vouch for.
pub fn compose_all<S: Surface + ?Sized>(surface: &mut S, tree: &Tree, res: Resources<'_>) {
    let size = surface.size();
    let all = [Rect::new(0, 0, size.w, size.h)];
    paint(surface, tree, ROOT, Rect::ZERO, &all, res, Around::ROOT);
}

/// Repaint the whole tree, moved by (`dx`, `dy`) and clipped to `clip`.
///
/// For a transition, which puts two trees in different places in one frame.
pub fn compose_moved<S: Surface + ?Sized>(
    surface: &mut S,
    tree: &Tree,
    res: Resources<'_>,
    dx: i32,
    dy: i32,
    clip: Rect,
) {
    let from = Rect::new(dx, dy, 0, 0);
    paint(surface, tree, ROOT, from, &[clip], res, Around::ROOT);
}

/// What a node takes from those it is inside.
#[derive(Clone, Copy)]
struct Around {
    /// The antialiasing a node draws with when it has no setting of its
    /// own: its parent's, all the way up to the document root.
    antialias: bool,
    /// The nearest fill behind it, which a fading node is taken towards.
    behind: Color,
}

impl Around {
    const ROOT: Self = Self {
        antialias: false,
        behind: Color::BLACK,
    };
}

/// Lay `color` over `area` by its alpha.
fn veil<S: Surface + ?Sized>(surface: &mut S, area: Rect, color: Color) {
    let whole = Primitive::Rect {
        left: area.left() as f32,
        top: area.top() as f32,
        right: area.right() as f32,
        bottom: area.bottom() as f32,
    };
    if surface.draw_primitive(whole, area, color, true) {
        return;
    }
    let run = [color; 64];
    for y in area.top()..area.bottom() {
        let mut x = area.left();
        while x < area.right() {
            let count = ((area.right() - x) as usize).min(run.len());
            surface.blend_span(x, y, &run[..count]);
            x += count as i32;
        }
    }
}

/// Draw `node`, which is `id`, alone and standing as it is, at `at`.
#[allow(clippy::too_many_arguments)] // The node, where, and how it is lit.
fn paint_upright<S: Surface + ?Sized>(
    surface: &mut S,
    node: &Node,
    id: NodeId,
    lift: u8,
    at: Rect,
    clip: Rect,
    res: Resources<'_>,
    antialias: bool,
) {
    // A widget a finger is on, or the tab of the page on show, is drawn with
    // its fill taken towards white; see `widget::feedback`.
    let lit = |c: Color| super::gradient::mix(c, Color::WHITE, i32::from(lift), 255);
    match node.kind {
        Kind::Panel { background } if lift > 0 && !background.is_transparent() => {
            let kind = Kind::Panel {
                background: lit(background),
            };
            draw_kind(surface, &kind, at, clip, res, antialias);
        }
        Kind::RoundRect {
            background,
            ref outline,
        } if lift > 0 && !background.is_transparent() => {
            super::draw::round_rect::block(surface, at, clip, outline, lit(background), antialias);
        }
        // A face the backend holds as a picture is one quad; otherwise it is
        // shaded here like anything else.
        Kind::Bezel(_) | Kind::Dial(_) | Kind::Metal(_)
            if super::bake::draw(surface, id, at, clip) => {}
        _ => draw_kind(surface, &node.kind, at, clip, res, antialias),
    }
}

/// Draw the children of `node`, which stands at `at`, through whatever it
/// holds them with: leaning as one picture, cut to its outline, or both.
///
/// Through `dyn Surface`, because a held widget inside a held widget would
/// otherwise be a surface type with no end to it.
#[allow(clippy::too_many_arguments)] // The node, how it holds, where, and how it is lit.
fn held<S: Surface + ?Sized>(
    surface: &mut S,
    tree: &Tree,
    node: &Node,
    hold: crate::widget::hold::Hold,
    at: Rect,
    clip: Rect,
    res: Resources<'_>,
    inside: Around,
) {
    let smooth = inside.antialias;
    let each = |surface: &mut dyn Surface, clip: Rect| {
        for child in &node.children {
            paint(surface, tree, *child, at, &[clip], res, inside);
        }
    };
    // The lean outermost: what is inside is cut where it stands upright,
    // and the cut edge then leans with the rest.
    let leans = hold.lean && !matches!(node.kind, Kind::Needle { .. });
    if leans
        && let Some((mut leaned, upright, within)) =
            super::lean::Lean::new(surface, at, clip, node.lean, smooth)
    {
        if hold.clip {
            let mut cut = super::cut::Cut::new(&mut leaned, &node.kind, upright, smooth);
            each(&mut cut, within);
        } else {
            each(&mut leaned, within);
        }
        return;
    }
    // Told to lean its contents while standing upright, or with no room to
    // lean in: they are drawn as they stand.
    if hold.clip {
        let mut cut = super::cut::Cut::new(surface, &node.kind, at, smooth);
        each(&mut cut, clip);
    } else {
        for child in &node.children {
            paint(surface, tree, *child, at, &[clip], res, inside);
        }
    }
}

/// Draw the node `id` and everything under it, within each of `clips`,
/// none of which may overlap another.
fn paint<S: Surface + ?Sized>(
    surface: &mut S,
    tree: &Tree,
    id: NodeId,
    parent_origin: Rect,
    clips: &[Rect],
    res: Resources<'_>,
    around: Around,
) {
    let turn = tree.turn(id);
    if turn.is_none() {
        return paint_standing(surface, tree, id, parent_origin, clips, res, around, true);
    }
    let Some(node) = tree.get(id) else { return };
    if !node.visible || tree.opacity(id) == 0 {
        return;
    }
    let at = node
        .rect
        .translate(parent_origin.left(), parent_origin.top());
    let smooth = node.antialias.unwrap_or(around.antialias);
    // Upright into its picture, through `dyn Surface` as a held widget's
    // children are, and the picture turned onto the surface.
    let mut upright = |canvas: &mut dyn Surface, shift: (i32, i32), clip: Rect| {
        let from = parent_origin.translate(shift.0, shift.1);
        paint_standing(canvas, tree, id, from, &[clip], res, around, turn.contents);
    };
    if !super::turn::paint(surface, tree, id, at, clips, smooth, &mut upright) {
        return paint_standing(surface, tree, id, parent_origin, clips, res, around, true);
    }
    if !turn.contents {
        let inside = Around {
            antialias: smooth,
            behind: own_fill(&node.kind).unwrap_or(around.behind),
        };
        for child in &node.children {
            paint(surface, tree, *child, at, clips, res, inside);
        }
    }
}

/// The fill a widget of `kind` puts behind what is inside it, if it has one.
fn own_fill(kind: &Kind) -> Option<Color> {
    match *kind {
        Kind::Panel { background } | Kind::RoundRect { background, .. }
            if !background.is_transparent() =>
        {
            Some(background)
        }
        _ => None,
    }
}

/// Draw the node `id` as it stands, and everything under it when `within`,
/// within each of `clips`, none of which may overlap another.
#[allow(clippy::too_many_arguments)] // The node, where, how it is lit and how deep to go.
fn paint_standing<S: Surface + ?Sized>(
    surface: &mut S,
    tree: &Tree,
    id: NodeId,
    parent_origin: Rect,
    clips: &[Rect],
    res: Resources<'_>,
    around: Around,
    within: bool,
) {
    let Some(node) = tree.get(id) else { return };
    let opacity = tree.opacity(id);
    if !node.visible || opacity == 0 {
        return;
    }

    let at = node
        .rect
        .translate(parent_origin.left(), parent_origin.top());
    let antialias = node.antialias.unwrap_or(around.antialias);
    let (depth, lift) = (tree.depth(id), tree.lift(id));

    // Under the widget and over whatever was drawn before it.
    if depth.reach() > 0 || tree.shadow(id).is_some() {
        for clip in clips {
            super::shadow::under(surface, tree, id, at, *clip, res, antialias);
        }
    }

    // Deliberately no cull of subtrees outside the clips: nothing confines a
    // child to its parent's rectangle, so a parent that misses the damage may
    // still have descendants inside it. draw_kind rejects the ones that miss.
    for clip in clips {
        if depth.glow_only {
            // Only its haze, which is already down.
            continue;
        }
        // A pointer swings outside its box, so there is no box to lean within.
        if !matches!(node.kind, Kind::Needle { .. })
            && let Some((mut leaned, upright, within)) =
                super::lean::Lean::new(surface, at, *clip, node.lean, antialias)
        {
            draw_kind(&mut leaned, &node.kind, upright, within, res, antialias);
            continue;
        }
        paint_upright(surface, node, id, lift, at, *clip, res, antialias);
    }
    let own_fill = own_fill(&node.kind);

    let inside = Around {
        antialias,
        behind: own_fill.unwrap_or(around.behind),
    };
    let hold = tree.hold(id);
    if !within {
        // Its children stand as they are, and are drawn after it.
    } else if (hold.clip || hold.lean) && !node.children.is_empty() {
        for clip in clips {
            held(surface, tree, node, hold, at, *clip, res, inside);
        }
    } else {
        for child in &node.children {
            paint(surface, tree, *child, at, clips, res, inside);
        }
    }

    if within
        && !node.children.is_empty()
        && !depth.glow_only
        && matches!(node.kind, Kind::Polygon { ref rim, .. } if rim.color.is_some())
    {
        for clip in clips {
            let lean = super::lean::Lean::new(surface, at, *clip, node.lean, antialias);
            if let Some((mut leaned, upright, within)) = lean {
                super::stroke::edge_over(&mut leaned, &node.kind, upright, within, antialias);
            } else {
                super::stroke::edge_over(surface, &node.kind, at, *clip, antialias);
            }
        }
    }

    // A widget with no fill of its own to lighten gets a veil over it and
    // whatever it holds, half as strong since it covers the ink as well.
    let lifted = lift > 0 && own_fill.is_none();
    if depth.sunk == 0 && !lifted && opacity == 255 {
        return;
    }
    for clip in clips {
        // Over the widget and everything in it, as the surround's shade is.
        super::sunk::sunk(
            surface,
            at,
            *clip,
            depth.sunk,
            depth.sunk_color,
            tree.light(),
        );
        let Some(area) = at.intersection(*clip) else {
            continue;
        };
        if lifted {
            veil(surface, area, Color::rgba(255, 255, 255, lift / 2));
        }
        if opacity < 255 {
            let Color { r, g, b, .. } = around.behind;
            veil(surface, area, Color::rgba(r, g, b, 255 - opacity));
        }
    }
}

#[cfg(test)]
mod tests;
