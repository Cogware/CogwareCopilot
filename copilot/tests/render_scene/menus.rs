// SPDX-License-Identifier: GPL-3.0-only
//! A scene's menu widget drawing a menu the rig owns.

use super::*;

const MENU_SCENE: &str = include_str!("../../../examples/menu.scene");

/// Render the menu scene with the rig's menus, or without them.
fn menu_render(with_rig: bool) -> MemorySurface {
    let doc = copilot::scene::parse(MENU_SCENE).expect("the menu scene must parse");
    let tree = copilot::scene::build(&doc).expect("the menu scene must build");
    let menus = if with_rig {
        copilot::rig::parse(MENU_RIG)
            .expect("the rig must parse")
            .menus
    } else {
        Vec::new()
    };
    let bounds = tree.get(ROOT).unwrap().rect;
    let mut s = MemorySurface::new(bounds.size, PixelFormat::Bgrx8888);
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    compose_all(
        &mut s,
        &tree,
        Resources {
            images: &images,
            anims: &anims,
            font: FONT.get_or_init(default_font),
            menus: &menus,
            fonts: &[],
        },
    );
    s
}

#[test]
fn a_menu_widget_draws_the_rigs_menu() {
    // The scene names a menu, the rig owns it, and the two only meet here.
    let s = menu_render(true);
    assert_eq!(count_of(&s, [255, 0, 255]), 0, "drew the placeholder");
    assert!(count_of(&s, [255, 255, 255]) > 0, "drew no selected text");
}

#[test]
fn a_menu_widget_whose_menu_is_missing_draws_the_placeholder() {
    // Same scene, no rig: a typo in the menu name has to be visible on the
    // screen it was authored for, not silently blank.
    let s = menu_render(false);
    assert!(count_of(&s, [255, 0, 255]) > 0, "drew nothing at all");
}
