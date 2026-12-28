// SPDX-License-Identifier: GPL-3.0-only
//! What each page of a display that turns pages has missed.
//!
//! The page about to be drawn into last held the frame from as many frames
//! ago as there are pages, so bringing it up to date takes this frame's
//! damage and that of every frame between. Kept here, where it can be tested
//! without a display, because getting it wrong shows as several versions of
//! a scene interleaved on the glass.

use super::Damage;

/// The most pages a display may turn between.
pub const MOST_PAGES: usize = 4;

/// The damage of the frames each page other than the newest has missed.
#[derive(Clone, Debug)]
pub struct Pages {
    /// One a frame, the oldest overwritten: as many as there are pages
    /// besides the one being drawn.
    missed: [Damage; MOST_PAGES - 1],
    kept: usize,
    oldest: usize,
}

impl Pages {
    /// For a display turning between `pages` pages, none of which has
    /// missed anything yet. One page, or none, misses nothing ever.
    #[must_use]
    pub fn new(pages: usize) -> Self {
        Self {
            missed: [const { Damage::new() }; MOST_PAGES - 1],
            kept: pages.clamp(1, MOST_PAGES) - 1,
            oldest: 0,
        }
    }

    /// What the page about to be drawn must have repainted to show the
    /// frame that damaged `damage`: that, and what the frames since it was
    /// last drawn damaged. The frame is then remembered for the pages after.
    pub fn turn(&mut self, damage: &Damage) -> Damage {
        let mut repaint = damage.clone();
        for older in &self.missed[..self.kept] {
            older.rects().iter().for_each(|rect| repaint.add(*rect));
        }
        if self.kept > 0 {
            self.missed[self.oldest] = damage.clone();
            self.oldest = (self.oldest + 1) % self.kept;
        }
        repaint
    }

    /// Forget what was missed, for when every page is about to be drawn
    /// whole.
    pub fn forget(&mut self) {
        self.missed.iter_mut().for_each(Damage::clear);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rect;
    use alloc::vec;
    use alloc::vec::Vec;

    const SIDE: usize = 24;

    /// A frame's worth of rectangles, different every frame.
    fn damaged(frame: usize) -> Vec<Rect> {
        let at = |k: usize| ((frame * 7 + k * 5) % (SIDE - 3)) as i32;
        match frame % 4 {
            0 => vec![],
            1 => vec![Rect::new(at(0), at(1), 3, 2)],
            _ => vec![Rect::new(at(0), at(1), 2, 3), Rect::new(at(2), at(3), 3, 1)],
        }
    }

    #[test]
    fn the_page_on_show_is_always_the_latest_frame() {
        for pages in 1..=MOST_PAGES {
            // The frame as it should be, and each page as it was last drawn.
            let mut truth = vec![0u32; SIDE * SIDE];
            let mut glass = vec![truth.clone(); pages];
            let mut carried = Pages::new(pages);
            for frame in 1..=60 {
                let mut damage = Damage::new();
                for rect in damaged(frame) {
                    damage.add(rect);
                    for y in rect.top()..rect.bottom() {
                        for x in rect.left()..rect.right() {
                            truth[y as usize * SIDE + x as usize] = frame as u32;
                        }
                    }
                }
                let page = &mut glass[frame % pages];
                for rect in carried.turn(&damage).rects() {
                    for y in rect.top()..rect.bottom() {
                        let row = y as usize * SIDE;
                        let span = row + rect.left() as usize..row + rect.right() as usize;
                        page[span.clone()].copy_from_slice(&truth[span]);
                    }
                }
                assert!(*page == truth, "{pages} pages, frame {frame}");
            }
        }
    }

    #[test]
    fn one_page_misses_nothing_and_forgetting_empties_the_rest() {
        let mut damage = Damage::new();
        damage.add(Rect::new(1, 1, 2, 2));
        let mut one = Pages::new(1);
        one.turn(&damage);
        assert!(one.turn(&Damage::new()).is_empty());

        let mut three = Pages::new(3);
        three.turn(&damage);
        assert_eq!(three.turn(&Damage::new()).rects(), damage.rects());
        assert_eq!(three.turn(&Damage::new()).rects(), damage.rects());
        assert!(three.turn(&Damage::new()).is_empty());
        three.turn(&damage);
        three.forget();
        assert!(three.turn(&Damage::new()).is_empty());
        // More pages than any display has is as many as are kept.
        assert_eq!(Pages::new(99).kept, MOST_PAGES - 1);
        assert_eq!(Pages::new(0).kept, 0);
    }
}
