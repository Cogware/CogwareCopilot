// SPDX-License-Identifier: GPL-3.0-only
//! Tests for accent cells, lamp symbols and a label's font.

use super::*;
use crate::widget::{Accent, Symbol};

#[test]
fn an_accent_needs_only_its_colour_and_counts_in_fives_from_the_first_cell() {
    let t = go(&doc(
        r##"{"type":"segbar","rect":[0,0,50,20],"accent":"#00ff00ff"}"##,
    ))
    .unwrap();
    let Kind::SegBar { accent, .. } = &top(&t).kind else {
        panic!("expected a segbar");
    };
    assert_eq!(
        *accent,
        Some(Accent {
            color: Color::rgb(0, 255, 0),
            track: None,
            every: 5,
            from: 0,
        })
    );
}

#[test]
fn an_accent_takes_its_spacing_its_start_and_an_unlit_colour() {
    let t = go(&doc(
        r##"{"type":"sweep","rect":[0,0,50,20],"points":[[0,0],[1,1]],"accent":"#00ff00ff",
            "accent_every":10,"accent_from":3,"accent_track":"#002000ff"}"##,
    ))
    .unwrap();
    let Kind::Sweep(look) = &top(&t).kind else {
        panic!("expected a sweep");
    };
    let a = look.accent.unwrap();
    assert_eq!(
        (a.every, a.from, a.track),
        (10, 3, Some(Color::rgb(0, 32, 0)))
    );
    assert!(a.marks(3) && a.marks(13) && !a.marks(0) && !a.marks(10));
}

#[test]
fn spacing_alone_is_no_accent_and_a_spacing_of_nothing_is_refused() {
    let t = go(&doc(
        r#"{"type":"segbar","rect":[0,0,50,20],"accent_every":4}"#,
    ))
    .unwrap();
    assert!(matches!(&top(&t).kind, Kind::SegBar { accent: None, .. }));
    assert_eq!(
        go(&doc(
            r##"{"type":"segbar","rect":[0,0,50,20],"accent":"#00ff00ff","accent_every":0}"##
        ))
        .unwrap_err(),
        BuildError::BadField {
            field: "accent_every"
        }
    );
}

#[test]
fn a_lamp_takes_a_symbol_by_name_and_a_mask_colour() {
    let t = go(&doc(
        r##"{"type":"led","rect":[0,0,20,20],"symbol":"high_beam","mask":"#101010ff"}"##,
    ))
    .unwrap();
    let Kind::Led { symbol, mask, .. } = &top(&t).kind else {
        panic!("expected a led");
    };
    assert_eq!(*symbol, Some(Symbol::HighBeam));
    assert_eq!(*mask, Some(Color::rgb(16, 16, 16)));

    let plain = go(&doc(r#"{"type":"led","rect":[0,0,20,20],"symbol":"none"}"#)).unwrap();
    assert!(matches!(
        &top(&plain).kind,
        Kind::Led {
            symbol: None,
            mask: None,
            ..
        }
    ));
    assert_eq!(
        go(&doc(
            r#"{"type":"led","rect":[0,0,20,20],"symbol":"teapot"}"#
        ))
        .unwrap_err(),
        BuildError::BadField { field: "symbol" }
    );
}

fn label_font(scene: &str) -> Result<u32, BuildError> {
    let scene = build_scene(&parse(scene).expect("must parse"))?;
    let panel = scene.tree.get(ROOT).unwrap().children[0];
    let id = scene.tree.get(panel).unwrap().children[0];
    match &scene.tree.get(id).unwrap().kind {
        Kind::Label { font, .. } => Ok(*font),
        other => panic!("expected a label, got {other:?}"),
    }
}

#[test]
fn a_label_names_a_compiled_in_font_or_one_of_the_scenes_own() {
    let with = |font: &str| {
        alloc::format!(
            r#"{{"width":10,"height":10,"fonts":["faces/din.cpfn"],
                "root":{{"type":"panel","rect":[0,0,10,10],"children":[
                  {{"type":"label","rect":[0,0,10,10],"text":"x"{font}}}]}}}}"#
        )
    };
    let own = 1 + crate::font::BUILTIN.len() as u32;
    assert_eq!(label_font(&with("")), Ok(0));
    assert_eq!(label_font(&with(r#","font":"default""#)), Ok(0));
    assert_eq!(label_font(&with(r#","font":"hack-bold-24""#)), Ok(6));
    assert_eq!(label_font(&with(r#","font":"din""#)), Ok(own));
    assert_eq!(
        label_font(&with(r#","font":"comic""#)),
        Err(BuildError::UnknownFont("comic".into()))
    );
    assert_eq!(
        label_font(&with(r#","font":3"#)),
        Err(BuildError::BadField { field: "font" })
    );
}

#[test]
fn a_widget_leans_by_whole_degrees_up_to_sixty_either_way() {
    let t = go(&doc(r#"{"type":"bar","rect":[0,0,40,10],"lean":-12}"#)).unwrap();
    assert_eq!(top(&t).lean, -12);
    assert_eq!(
        top(&go(&doc(r#"{"type":"bar","rect":[0,0,40,10]}"#)).unwrap()).lean,
        0
    );
    for bad in ["61", "-61", "1.5", "\"left\""] {
        let src = doc(&alloc::format!(
            r#"{{"type":"bar","rect":[0,0,40,10],"lean":{bad}}}"#
        ));
        assert_eq!(
            go(&src).err(),
            Some(BuildError::BadField { field: "lean" }),
            "{bad}"
        );
    }
}

#[test]
fn a_widget_takes_a_haze_a_soft_shadow_and_a_sunk_edge() {
    let t = go(&doc(
        r##"{"type":"bar","rect":[10,10,40,10],"haze":8,"haze_strength":0.5,"shadow":4,"shadow_blur":3,"sunk":5}"##,
    ))
    .unwrap();
    let id = t.get(ROOT).unwrap().children[0];
    let depth = t.depth(id);
    assert_eq!((depth.glow, depth.soft, depth.sunk), (8, 3, 5));
    assert_eq!(depth.glow_strength, 127);
    let plain = go(&doc(r#"{"type":"bar","rect":[10,10,40,10]}"#)).unwrap();
    let id = plain.get(ROOT).unwrap().children[0];
    assert_eq!(plain.depth(id), crate::widget::shadow::Depth::NONE);
}

#[test]
fn a_change_to_a_hazy_widget_dirties_as_far_as_the_haze_reaches() {
    let mut t = go(&doc(
        r##"{"type":"led","rect":[20,20,10,10],"color":"#ff0000","haze":6}"##,
    ))
    .unwrap();
    let id = t.get(ROOT).unwrap().children[0];
    t.clear_damage();
    t.set_reading(id, 1.0).unwrap();
    let reach = Rect::new(14, 14, 22, 22);
    let covered = t.damage().rects().iter().any(|r| r.contains_rect(reach));
    assert!(covered, "{:?}", t.damage());
}

#[test]
fn a_readout_is_cut_the_usual_way_until_the_scene_says_how() {
    use crate::widget::readout::SegStyle;
    let t = go(&doc(r#"{"type":"sevenseg","rect":[0,0,50,20],"text":"8"}"#)).unwrap();
    let Kind::SevenSeg { style, .. } = &top(&t).kind else {
        panic!("expected a readout");
    };
    assert_eq!(*style, SegStyle::default());
    assert!(style.ghosts && style.backing.is_transparent());

    let t = go(&doc(
        r##"{"type":"sevenseg","rect":[0,0,50,20],"text":"8","ghosts":false,
            "backing":"#102030ff","backing_gap":5,"backing_radius":4,"pad":3,
            "digit_width":9,"segment_gap":2,"slant":-12}"##,
    ))
    .unwrap();
    let Kind::SevenSeg { style, .. } = &top(&t).kind else {
        panic!("expected a readout");
    };
    assert_eq!(
        *style,
        SegStyle {
            ghosts: false,
            backing: Color::rgb(16, 32, 48),
            backing_gap: 5,
            radius: 4,
            pad: 3,
            width: 9,
            gap: 2,
            slant: -12,
        }
    );
}

#[test]
fn a_readout_slanted_past_what_a_lean_may_be_is_refused() {
    for slant in ["61", "-61", "400", "1.5"] {
        let src = alloc::format!(
            r#"{{"type":"sevenseg","rect":[0,0,50,20],"text":"8","slant":{slant}}}"#
        );
        assert_eq!(
            go(&doc(&src)).unwrap_err(),
            BuildError::BadField { field: "slant" },
            "{slant}"
        );
    }
}
