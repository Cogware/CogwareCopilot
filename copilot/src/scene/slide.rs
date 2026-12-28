// SPDX-License-Identifier: GPL-3.0-only
//! A page sliding into place when its pager turns.
//!
//! The page being left is hidden at once, as a turn has always done, and the
//! one arriving starts a pager's width away and is animated home. Nothing is
//! composited twice: it is an ordinary position animation on one node.

use crate::Rect;
use crate::anim::{Animation, Animator, Easing, Property, Repeat};
use crate::input::Axis;
use crate::widget::{Kind, Tree};

use super::Event;

/// Slide the page `event` turned to into place, if its pager has a `slide`.
/// For a host that dispatches touches itself; [`Scene::touch`] already does
/// it.
///
/// [`Scene::touch`]: crate::asset::Scene::touch
pub fn slide(tree: &mut Tree, anims: &mut Animator, event: &Event) {
    let Event::Paged { pager, page, from } = *event else {
        return;
    };
    let Some(node) = tree.get(pager) else { return };
    let Kind::Pager { axis, slide, .. } = node.kind else {
        return;
    };
    let (size, left) = (node.rect.size, node.children.get(from as usize).copied());
    let Some(arriving) = node.children.get(page as usize).copied() else {
        return;
    };
    // A turn made while the last one was still sliding: both pages go home
    // first, so neither is left part way across.
    for page in [left, Some(arriving)].into_iter().flatten() {
        anims.settle(tree, page);
    }
    let Some(home) = tree.get(arriving).map(|n| n.rect) else {
        return;
    };
    if slide == 0 || from == page {
        return;
    }
    let (property, at, span) = match axis {
        Axis::Horizontal => (Property::X, home.left(), size.w as i32),
        Axis::Vertical => (Property::Y, home.top(), size.h as i32),
    };
    // The next page follows the last one off, so it comes from ahead.
    let start = if page > from { at + span } else { at - span };
    // Put there now: the frame before the first tick must not show it home.
    tree.set_rect(
        arriving,
        match axis {
            Axis::Horizontal => Rect::new(start, home.top(), home.size.w, home.size.h),
            Axis::Vertical => Rect::new(home.left(), start, home.size.w, home.size.h),
        },
    );
    anims.push(Animation::new(
        arriving,
        property,
        start as f32,
        at as f32,
        slide,
        Easing::OutCubic,
        Repeat::Once,
    ));
}
