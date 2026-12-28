// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the store of pictures: how each is laid out, and who keeps one.

use super::*;
use crate::Rect;

fn size(w: u32, h: u32) -> Size {
    Size { w, h }
}

#[test]
fn a_picture_covers_the_spread_and_carries_no_light_past_it() {
    for spread in 1..=super::super::MAX_SPREAD {
        for side in [1, 2, 3, 7, 16, 33, 100, 257] {
            let at = Layout::of(size(side, 2 * side), spread).expect("a layout");
            let (x, y) = at.inset(size(side, 2 * side));
            assert!(x >= spread as i32 && y >= spread as i32, "{at:?}");
            // The cells the box rounds up to overhang it, and stretching
            // carries half a cell more.
            let over = (at.w - 2 * at.pad) * at.scale - side - (x as u32 - at.pad * at.scale);
            let carried = 2 * (at.reach * at.scale + over) + at.scale * u32::from(at.scale > 1);
            assert!(carried <= 2 * spread, "{spread} round {side}: {at:?}");
            assert!(at.reach <= at.pad && at.reach <= 7, "{at:?}");
            // Wide enough to blur over, and a narrow haze is not stretched.
            assert!(at.reach >= 3.min(spread), "{at:?}");
            assert_eq!(at.scale == 1, spread < 8, "{at:?}");
        }
    }
}

#[test]
fn nothing_to_spread_is_no_picture() {
    assert_eq!(Layout::of(size(10, 10), 0), None);
    assert_eq!(Layout::of(size(0, 10), 4), None);
    assert_eq!(Layout::of(size(10, 0), 4), None);
}

#[test]
fn a_widget_too_large_for_one_picture_is_drawn_coarser() {
    for (w, h, spread) in [(2400, 900, 4), (4000, 4000, 2), (300_000, 2000, 8)] {
        let at = Layout::of(size(w, h), spread).expect("a layout");
        assert!(at.cells() <= MAX_GLOW_CELLS, "{at:?}");
        assert!(at.scale > spread / 4 && at.scale <= MAX_SCALE, "{at:?}");
    }
    // Past any sense, there is none: no cell may cover that much.
    assert_eq!(Layout::of(size(u32::MAX, u32::MAX), 200), None);
    assert_eq!(Layout::of(size(u32::MAX, 1), 1), None);
}

const A: NodeId = NodeId(1);
/// The widget the store is told its pictures are of, which it only compares.
const SIZE: Size = Size { w: 40, h: 20 };
const B: NodeId = NodeId(2);
const C: NodeId = NodeId(3);

#[test]
fn a_picture_is_stale_until_drawn_and_again_once_its_widget_changes() {
    let mut store = Store::default();
    let at = Layout::of(size(40, 20), 6);
    let need = at.expect("a layout").cells();
    store.fit(A, Effect::Haze, at, SIZE, Change::Whole);
    assert!(store.open(A, Effect::Shadow, need).is_none());
    assert!(store.open(A, Effect::Haze, need + 1).is_none());

    let picture = store.open(A, Effect::Haze, need).expect("a picture");
    assert_eq!((picture.work.len(), picture.cells.len()), (need, need));
    assert_eq!(*picture.fresh, None);
    *picture.fresh = Some(true);
    assert_eq!(
        *store.open(A, Effect::Haze, need).unwrap().fresh,
        Some(true)
    );

    store.fit(A, Effect::Haze, at, SIZE, Change::Whole);
    assert_eq!(*store.open(A, Effect::Haze, need).unwrap().fresh, None);

    store.fit(A, Effect::Haze, None, SIZE, Change::Whole);
    assert!(store.open(A, Effect::Haze, need).is_none());
    assert_eq!(store.kept, 0);
}

#[test]
fn widgets_past_what_may_be_kept_share_one_picture() {
    let mut store = Store::default();
    // Each a little under the most one picture may be, so nine fill what
    // may be kept and the tenth does not fit.
    let big = Layout::of(size(500, 500), 2);
    let need = big.expect("a layout").cells();
    let most = GLOW_CACHE_CELLS / need;
    for i in 0..most as u32 {
        store.fit(NodeId(10 + i), Effect::Haze, big, SIZE, Change::Whole);
    }
    assert_eq!(store.kept, most * need);
    store.fit(A, Effect::Haze, big, SIZE, Change::Whole);
    store.fit(B, Effect::Haze, big, SIZE, Change::Whole);
    assert_eq!(store.kept, most * need, "more was kept than may be");
    assert_eq!(store.spill.len(), need);
    assert_eq!(store.bytes(), need * 8 + (most + 1) * need * 4);

    let draw = |store: &mut Store, node: NodeId| {
        let picture = store.open(node, Effect::Haze, need).expect("a picture");
        let was = *picture.fresh;
        *picture.fresh = Some(false);
        was
    };
    assert_eq!(draw(&mut store, A), None);
    assert_eq!(draw(&mut store, A), Some(false), "A's own picture was lost");
    assert_eq!(draw(&mut store, B), None);
    assert_eq!(draw(&mut store, A), None, "A was shown B's picture");
    assert_eq!(draw(&mut store, NodeId(10)), None);
    assert_eq!(draw(&mut store, NodeId(10)), Some(false));
    assert_eq!(
        draw(&mut store, A),
        Some(false),
        "a kept picture took the spill"
    );

    // One that goes makes room for the next to come, not for those here.
    store.fit(NodeId(10), Effect::Haze, None, SIZE, Change::Whole);
    store.fit(C, Effect::Haze, big, SIZE, Change::Whole);
    assert_eq!(store.kept, most * need);
    assert_eq!(draw(&mut store, C), None);
    assert_eq!(draw(&mut store, B), None);
    assert_eq!(draw(&mut store, C), Some(false));
}

#[test]
fn a_change_to_part_of_a_widget_keeps_the_rest_of_its_picture() {
    let mut store = Store::default();
    let (size, spread) = (size(800, 200), 3);
    let at = Layout::of(size, spread).expect("a layout");
    let need = at.cells();
    store.fit(A, Effect::Haze, Some(at), size, Change::Whole);
    *store.open(A, Effect::Haze, need).unwrap().fresh = Some(true);

    // A cell to the pixel, and the widget's corner three cells in.
    let part = Change::Within(Rect::new(100, 50, 20, 10));
    store.fit(A, Effect::Haze, Some(at), size, part);
    let picture = store.open(A, Effect::Haze, need).unwrap();
    assert_eq!(*picture.fresh, Some(true), "the whole picture was dropped");
    assert_eq!(picture.stale.spans(), [[103, 122, 53, 62]]);
    picture.stale.clear();

    // Off the picture altogether is nothing to redraw.
    let off = Change::Within(Rect::new(-500, 0, 20, 10));
    store.fit(A, Effect::Haze, Some(at), size, off);
    assert!(
        store
            .open(A, Effect::Haze, need)
            .unwrap()
            .stale
            .spans()
            .is_empty()
    );

    // More parts than are held become the one block round them all.
    for i in 0..=MAX_STALE as i32 {
        let part = Change::Within(Rect::new(10 * i, 5 * i, 4, 4));
        store.fit(A, Effect::Haze, Some(at), size, part);
    }
    let picture = store.open(A, Effect::Haze, need).unwrap();
    let last = MAX_STALE as u32;
    assert_eq!(picture.stale.spans(), [[3, 10 * last + 6, 3, 5 * last + 6]]);

    // The same cells laid over a widget of another size are another picture.
    let part = Change::Within(Rect::new(0, 0, 4, 4));
    let other = Size { w: 200, h: 800 };
    let turned = Layout {
        w: at.w,
        h: at.h,
        ..Layout::of(other, spread).expect("a layout")
    };
    store.fit(A, Effect::Haze, Some(turned), other, part);
    assert_eq!(*store.open(A, Effect::Haze, need).unwrap().fresh, None);
}

#[test]
fn the_cells_under_a_change_are_those_its_pixels_fall_in() {
    let size = size(100, 40);
    let at = Layout::of(size, 16).expect("a layout");
    assert_eq!(at.scale, 4);
    let (dx, dy) = at.inset(size);
    let under = |x: i32, y: i32, w: u32, h: u32| at.under(size, Rect::new(x, y, w, h));
    let (col, row) = ((dx / 4) as u32, (dy / 4) as u32);
    assert_eq!(under(0, 0, 1, 1), Some([col, col, row, row]));
    assert_eq!(under(0, 0, 4, 5), Some([col, col, row, row + 1]));
    assert_eq!(under(-1, -1, 2, 2), Some([col - 1, col, row - 1, row]));
    assert_eq!(under(-4000, 0, 8000, 1), Some([0, at.w - 1, row, row]));
    assert_eq!(under(0, 0, 0, 5), None);
    assert_eq!(under(4000, 0, 5, 5), None);
    assert_eq!(under(i32::MIN, i32::MAX, u32::MAX, 1), None);
    assert_eq!(at.around([1, 2, 0, at.h - 1], 3), [0, 5, 0, at.h - 1]);
}
