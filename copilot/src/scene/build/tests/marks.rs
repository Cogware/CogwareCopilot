// SPDX-License-Identifier: GPL-3.0-only
//! Tests for building what a ruler's marks are drawn as and stand on, and
//! a bank's own dashes and floor.

use super::*;
use crate::widget::ruler::{MarkShape, Ruler};

fn ruler_of(t: &Tree, name: &str) -> Ruler {
    match &t.get(t.find(name).expect("the ruler")).unwrap().kind {
        Kind::Ruler(ruler) => (**ruler).clone(),
        other => panic!("expected a ruler, got {other:?}"),
    }
}

fn beside(extra: &str, bar: &str) -> alloc::string::String {
    doc(&alloc::format!(
        r##"{{"type":"panel","rect":[0,0,100,50],"children":[
            {{"type":"ruler","name":"marks","rect":[0,0,100,50],"follows":"revs"{extra}}},
            {bar}]}}"##
    ))
}

#[test]
fn a_ruler_reads_what_its_marks_are_drawn_as_and_where_they_stand() {
    let bank = r#"{"type":"segbar","name":"revs","rect":[2,3,70,20],"segments":14,"gap":3}"#;
    let r = ruler_of(&go(&beside("", bank)).unwrap(), "marks");
    assert_eq!(
        (r.shape, r.length_at_middle, r.on_cells),
        (MarkShape::Cut, false, false)
    );
    assert_eq!(r.track.expect("the bank").cells, (14, 3));
    let r = ruler_of(
        &go(&beside(
            r#","mark_shape":"round","length_at":"middle","marks_on":"cells""#,
            bank,
        ))
        .unwrap(),
        "marks",
    );
    assert_eq!(
        (r.shape, r.length_at_middle, r.on_cells),
        (MarkShape::Round, true, true)
    );
    assert!(!r.is_plain());
    for (extra, field) in [
        (r#","mark_shape":"oval""#, "mark_shape"),
        (r#","length_at":3"#, "length_at"),
        (r#","marks_on":"bars""#, "marks_on"),
    ] {
        assert_eq!(
            go(&beside(extra, bank)).unwrap_err(),
            BuildError::BadField { field },
        );
    }
}

#[test]
fn a_smooth_bar_has_no_cells_and_a_path_bar_has_its_own() {
    let bar = r#"{"type":"bar","name":"revs","rect":[2,3,70,20]}"#;
    let r = ruler_of(&go(&beside("", bar)).unwrap(), "marks");
    assert_eq!(r.track.expect("the bar").cells, (0, 0));
    let path = r#"{"type":"sweep","name":"revs","rect":[2,3,70,40],"segments":9,"gap":2,
        "points":[[0,1],[1,0]]}"#;
    let r = ruler_of(&go(&beside("", path)).unwrap(), "marks");
    assert_eq!(r.track.expect("the path").cells, (9, 2));
}

#[test]
fn one_colour_given_for_the_major_ticks_colours_the_rest() {
    let of = |extra: &str| {
        let src = alloc::format!(r##"{{"type":"ruler","name":"r","rect":[0,0,50,10]{extra}}}"##);
        let r = ruler_of(&go(&doc(&src)).unwrap(), "r");
        (r.color, r.major_color)
    };
    let (green, red) = (Color::rgb(0, 255, 0), Color::rgb(255, 0, 0));
    assert_eq!(of(""), (Color::WHITE, Color::WHITE));
    assert_eq!(of(r##","major_color":"#00ff00ff""##), (green, green));
    assert_eq!(
        of(r##","major_color":"#00ff00ff","color":"#ff0000ff""##),
        (red, green)
    );
    assert_eq!(of(r##","color":"#ff0000ff""##), (red, Color::WHITE));
}

#[test]
fn a_bank_reads_dashes_for_every_cell_or_for_each_and_a_floor() {
    let columns = |extra: &str| {
        let src = alloc::format!(r##"{{"type":"segbar","rect":[0,0,50,20]{extra}}}"##);
        go(&doc(&src)).map(|t| match &top(&t).kind {
            Kind::SegBar { columns, .. } => (**columns).clone(),
            other => panic!("expected a bank, got {other:?}"),
        })
    };
    assert!(columns("").unwrap().is_plain());
    assert!(columns(r#","dashes":[]"#).unwrap().is_plain());
    let one = columns(r#","dashes":[1,3],"height_min":28"#).unwrap();
    assert_eq!((one.count(), one.height_min), (1, 28));
    assert_eq!(one.cuts(5), [0.0, 0.25, 1.0]);
    let two = columns(r#","dashes":[[1,3],[2,2,4]]"#).unwrap();
    assert_eq!(two.count(), 2);
    assert_eq!(two.cuts(3), [0.0, 0.25, 0.5, 1.0]);
    for bad in [
        r#","dashes":3"#,
        r#","dashes":[1,0]"#,
        r#","dashes":[1,"x"]"#,
        r#","dashes":[[1,2],3]"#,
        r#","dashes":[[]]"#,
        r#","dashes":[[1,-2]]"#,
    ] {
        assert_eq!(
            columns(bad).unwrap_err(),
            BuildError::BadField { field: "dashes" },
            "{bad}"
        );
    }
    // A negative floor is no floor, as with any pixel measurement.
    assert!(columns(r#","height_min":-1"#).unwrap().is_plain());
    assert_eq!(
        columns(r#","height_min":"tall""#).unwrap_err(),
        BuildError::BadField {
            field: "height_min"
        }
    );
}

#[test]
fn a_ruler_stands_its_marks_on_the_cells_of_a_bank_in_groups() {
    for on in ["readings", "cells"] {
        let t = go(&doc(&alloc::format!(
            r##"{{"type":"panel","rect":[0,0,220,60],"children":[
            {{"type":"segbar","name":"revs","rect":[10,10,200,20],"segments":10,"gap":4,
              "group":5,"group_gap":24,"bind":{{"gauge":"RPM","max":10000}}}},
            {{"type":"ruler","name":"marks","rect":[0,0,220,60],"follows":"revs","marks_on":"{on}"}}]}}"##
        )))
        .unwrap();
        let Some(Kind::Ruler(ruler)) = t.find("marks").and_then(|id| t.get(id)).map(|n| &n.kind)
        else {
            panic!("no ruler");
        };
        let track = ruler.track.as_ref().unwrap();
        assert_eq!((track.cells, track.groups), ((10, 4), (5, 24)));
        let bank = crate::widget::bank::Bank::new(track.rect, 10, 4, 0, 0, false)
            .and_then(|b| b.grouped(5, 24))
            .unwrap();
        for cell in 0..10 {
            // The reading half way through this cell's share of the scale.
            let at = ruler.fraction(cell as f32 * 1000.0 + 500.0);
            let along = 200.0
                * match on {
                    "cells" => track.cell_middle(at, 200.0),
                    _ => track.reached(at, 200.0),
                };
            let (c0, c1) = bank.cell(cell);
            assert!(along > c0 && along < c1, "{on}: {along} misses cell {cell}");
        }
    }
    // Said without a gap, a group stands three gaps apart.
    let t = go(&doc(
        r#"{"type":"segbar","rect":[0,0,200,20],"gap":3,"group":4}"#,
    ))
    .unwrap();
    let Kind::SegBar { columns, .. } = &top(&t).kind else {
        panic!("no bank");
    };
    assert_eq!((columns.group, columns.group_gap), (4, 9));
}
