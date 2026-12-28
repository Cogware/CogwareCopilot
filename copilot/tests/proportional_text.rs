// SPDX-License-Identifier: GPL-3.0-only
//! A label in a proportional font repaints as a whole one would.
//!
//! Its glyphs stand where the advances of those before them put them, so a
//! change of one letter moves every letter after it, and under centring or
//! right alignment every letter before it as well.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::{BUILTIN, Font, default_font};
use copilot::render::{Resources, compose, compose_all};
use copilot::widget::{Align, Kind, Node, ROOT, Tree, VAlign};
use copilot::{Color, MemorySurface, PixelFormat, Rect, Size};

const W: u32 = 120;
const H: u32 = 40;

/// A point, a stroke and the digits in a 6x7 cell, the pen one pixel into
/// it. Each glyph is a block as wide as its advance less a gap, and `1` and
/// the point are narrow, so no two strings here set to the same picture.
fn atlas() -> Vec<u8> {
    let mut bytes = b"CPFN".to_vec();
    bytes.extend_from_slice(&3u16.to_le_bytes());
    bytes.extend_from_slice(&[6, 7, 5, 9]);
    bytes.extend_from_slice(&u32::from('.').to_le_bytes());
    bytes.extend_from_slice(&12u32.to_le_bytes());
    bytes.push(1);
    let advance = |ch: char| match ch {
        '.' | '1' => 2u8,
        '/' => 3,
        _ => 5,
    };
    let glyphs = ('.'..='9').collect::<Vec<char>>();
    bytes.extend(glyphs.iter().map(|ch| advance(*ch)));
    for (n, ch) in glyphs.iter().enumerate() {
        for y in 0..7u8 {
            // A notch that differs by glyph, so two of one width still differ.
            let ink = advance(*ch) - 1 - u8::from(usize::from(y) == n % 7);
            let mut row = [0u8; 3];
            // The stroke overhangs its pen, as an italic or a `j` does.
            let from = u8::from(*ch != '/');
            for x in from..=ink {
                row[usize::from(x / 2)] |= 0x0C << (4 - 4 * (x % 2));
            }
            bytes.extend_from_slice(&row);
        }
    }
    bytes
}

fn surface() -> MemorySurface {
    MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888)
}

fn node(rect: Rect, kind: Kind, antialias: bool) -> Node {
    Node {
        rect,
        kind,
        visible: true,
        antialias: Some(antialias),
        lean: 0,
        name: None,
        children: Vec::new(),
        parent: None,
    }
}

#[test]
fn a_proportional_label_repaints_what_a_change_of_text_moved() {
    let bytes = atlas();
    let own = [Font::parse(&bytes).expect("the atlas above is well formed")];
    let (images, anims, host) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &host,
        menus: &[],
        fonts: &own,
    };
    let font = 1 + BUILTIN.len() as u32;
    for (align, scale, antialias) in [
        (Align::Left, 1, false),
        (Align::Center, 1, true),
        (Align::Right, 1, true),
        (Align::Center, 2, true),
        (Align::Right, 2, false),
    ] {
        let mut tree = Tree::new(Rect::new(0, 0, W, H));
        let background = Color::rgb(5, 7, 10);
        let panel = tree
            .push(
                ROOT,
                node(Rect::new(0, 0, W, H), Kind::Panel { background }, false),
            )
            .expect("panel");
        let label = Kind::Label {
            text: String::new(),
            color: Color::rgb(0, 200, 57),
            scale,
            align,
            valign: VAlign::Middle,
            font,
        };
        let id = tree
            .push(panel, node(Rect::new(10, 8, 100, 24), label, antialias))
            .expect("label");
        let mut incremental = surface();
        compose_all(&mut incremental, &tree, res);
        tree.clear_damage();
        let mut seen = Vec::new();
        for text in [
            "0", "1", "10", "11", "111", "88.8", "18.1", "1/2", "", "/7", "9",
        ] {
            tree.set_text(id, text).expect("a label takes text");
            compose(&mut incremental, &tree, tree.damage(), res);
            tree.clear_damage();
            let mut whole = surface();
            compose_all(&mut whole, &tree, res);
            assert!(
                incremental.pixels() == whole.pixels(),
                "{align:?} x{scale}, {text:?}: a partial repaint left old text showing"
            );
            assert!(
                !seen.contains(&whole.pixels().to_vec()),
                "{align:?} x{scale}, {text:?} drew as an earlier string did"
            );
            seen.push(whole.pixels().to_vec());
        }
    }
}
