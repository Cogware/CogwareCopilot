// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the structural text edits.

use super::*;
use crate::scene::parse;

const DOC: &str = r#"{
  // this comment must survive every operation below
  "root": {
    "children": [
      { "type": "bar", "name": "a" },
      { "type": "bar", "name": "b" },
      { "type": "bar", "name": "c" }
    ]
  },
  "empty": [],
  "trailing": [1, 2,]
}"#;

fn kids() -> [Step<'static>; 2] {
    [Step::Key("root"), Step::Key("children")]
}

fn kid(n: usize) -> [Step<'static>; 3] {
    [Step::Key("root"), Step::Key("children"), Step::Index(n)]
}

/// Every result must still parse, or the operation has produced a file the
/// editor can no longer open.
fn valid(s: &str) -> crate::scene::Value {
    parse(s).unwrap_or_else(|e| panic!("result does not parse: {e:?}\n{s}"))
}

fn names(v: &crate::scene::Value) -> alloc::vec::Vec<alloc::string::String> {
    v.get("root")
        .and_then(|r| r.get("children"))
        .and_then(crate::scene::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|c| c.get("name").and_then(|n| n.as_str()))
                .map(alloc::string::String::from)
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn replace_swaps_only_the_targeted_value() {
    let out = replace(DOC, &kid(1), r#"{ "type": "label", "name": "z" }"#).unwrap();
    let v = valid(&out);
    assert_eq!(names(&v), ["a", "z", "c"]);
    assert!(out.contains("must survive"), "the comment was lost");
}

#[test]
fn replace_on_a_missing_path_is_none() {
    assert!(replace(DOC, &[Step::Key("nope")], "1").is_none());
}

#[test]
fn remove_takes_the_first_element_and_its_comma() {
    let out = remove(DOC, &kid(0)).unwrap();
    assert_eq!(names(&valid(&out)), ["b", "c"]);
}

#[test]
fn remove_takes_a_middle_element() {
    let out = remove(DOC, &kid(1)).unwrap();
    assert_eq!(names(&valid(&out)), ["a", "c"]);
}

#[test]
fn remove_takes_the_last_element_and_the_comma_before_it() {
    // The last element has no comma after it, so the preceding one has to
    // go instead or the array is left ending in a dangling separator.
    let out = remove(DOC, &kid(2)).unwrap();
    assert_eq!(names(&valid(&out)), ["a", "b"]);
}

#[test]
fn removing_every_element_leaves_a_valid_empty_array() {
    let mut doc = alloc::string::String::from(DOC);
    for _ in 0..3 {
        doc = remove(&doc, &kid(0)).expect("remove first");
    }
    let v = valid(&doc);
    assert!(names(&v).is_empty());
    assert!(doc.contains("must survive"), "the comment was lost");
}

#[test]
fn remove_preserves_the_comment() {
    let out = remove(DOC, &kid(1)).unwrap();
    assert!(out.contains("must survive"));
}

#[test]
fn remove_requires_an_index_at_the_end_of_the_path() {
    assert!(remove(DOC, &kids()).is_none(), "a key-terminated path");
    assert!(remove(DOC, &[]).is_none(), "an empty path");
}

#[test]
fn append_adds_to_a_populated_array() {
    let out = append(DOC, &kids(), r#"{ "type": "bar", "name": "d" }"#).unwrap();
    assert_eq!(names(&valid(&out)), ["a", "b", "c", "d"]);
}

#[test]
fn append_adds_to_an_empty_array() {
    let out = append(DOC, &[Step::Key("empty")], "42").unwrap();
    let v = valid(&out);
    let arr = v
        .get("empty")
        .and_then(crate::scene::Value::as_array)
        .unwrap();
    let got: alloc::vec::Vec<_> = arr.iter().map(crate::scene::Value::as_i64).collect();
    assert_eq!(got, [Some(42)]);
}

#[test]
fn append_after_a_trailing_comma_does_not_double_it() {
    // "[1, 2,]" already has the separator; adding another makes "[1, 2,,3]"
    // which is not a document any parser will take.
    let out = append(DOC, &[Step::Key("trailing")], "3").unwrap();
    let v = valid(&out);
    let arr = v
        .get("trailing")
        .and_then(crate::scene::Value::as_array)
        .unwrap();
    let got: alloc::vec::Vec<_> = arr.iter().map(crate::scene::Value::as_i64).collect();
    assert_eq!(got, [Some(1), Some(2), Some(3)]);
}

#[test]
fn append_to_a_missing_path_is_none() {
    assert!(append(DOC, &[Step::Key("nope")], "1").is_none());
}

#[test]
fn append_to_something_that_is_not_an_array_is_none() {
    assert!(append(DOC, &[Step::Key("root")], "1").is_none());
}

#[test]
fn append_then_remove_returns_the_original_shape() {
    let with = append(DOC, &kids(), r#"{ "type": "bar", "name": "d" }"#).unwrap();
    let back = remove(&with, &kid(3)).unwrap();
    assert_eq!(names(&valid(&back)), ["a", "b", "c"]);
}

#[test]
fn no_operation_ever_produces_something_that_will_not_parse() {
    // The property that matters: an editor must never write a file it can
    // no longer open.
    for n in 0..3 {
        valid(&remove(DOC, &kid(n)).unwrap());
        valid(&replace(DOC, &kid(n), "true").unwrap());
    }
    valid(&append(DOC, &kids(), "null").unwrap());
    valid(&append(DOC, &[Step::Key("empty")], "null").unwrap());
    valid(&append(DOC, &[Step::Key("trailing")], "null").unwrap());
}

const OBJ: &str = r#"{"a": 1, "b": {"type": "panel", "rect": [0, 0, 4, 4]}}"#;

#[test]
fn setting_an_existing_key_replaces_its_value() {
    let out = set(OBJ, &[Step::Key("b")], "type", r#""label""#).unwrap();
    assert!(out.contains(r#""type": "label""#), "{out}");
    assert!(!out.contains("panel"), "{out}");
}

#[test]
fn setting_a_missing_key_adds_it() {
    let out = set(OBJ, &[Step::Key("b")], "color", r##""#ff0000ff""##).unwrap();
    let parsed = crate::scene::parse(&out).expect("still valid");
    assert_eq!(
        parsed
            .get("b")
            .and_then(|v| v.get("color"))
            .and_then(crate::scene::Value::as_str),
        Some("#ff0000ff"),
        "{out}"
    );
}

#[test]
fn an_added_key_goes_first_where_it_can_be_found() {
    // Not last: the end of a widget is where its `children` array is, and
    // a property after several hundred lines of nested widgets is lost.
    let out = set(OBJ, &[Step::Key("b")], "color", r##""#ff0000ff""##).unwrap();
    let obj = out.find("\"color\"").expect("the new key");
    let existing = out.find("\"type\"").expect("the old key");
    assert!(
        obj < existing,
        "the new key landed after the old ones: {out}"
    );
}

#[test]
fn adding_to_an_empty_object_leaves_no_stray_comma() {
    let src = r#"{"a": {}}"#;
    let out = set(src, &[Step::Key("a")], "x", "1").unwrap();
    assert_eq!(out, r#"{"a": {"x": 1}}"#, "{out}");
    crate::scene::parse(&out).expect("still valid");
}

#[test]
fn setting_a_key_leaves_the_rest_of_the_file_alone() {
    let src = "{\n  // keep me\n  \"a\": {\"n\": 1},\n}";
    let out = set(src, &[Step::Key("a")], "m", "2").unwrap();
    assert!(out.contains("// keep me"), "{out}");
    assert!(out.contains(r#""n": 1"#), "{out}");
    crate::scene::parse(&out).expect("still valid");
}

#[test]
fn setting_on_a_path_that_is_not_an_object_is_refused() {
    // An array has no keys, and quietly writing one into it would produce
    // a document that no longer parses.
    assert!(set(OBJ, &[Step::Key("b"), Step::Key("rect")], "x", "1").is_none());
    assert!(set(OBJ, &[Step::Key("a")], "x", "1").is_none());
}

#[test]
fn setting_on_a_path_that_does_not_exist_is_refused() {
    assert!(set(OBJ, &[Step::Key("nope")], "x", "1").is_none());
}

#[test]
fn a_set_document_still_builds_as_a_scene() {
    let src = r#"{"width":10,"height":10,
                      "root":{"type":"bar","rect":[0,0,10,10]}}"#;
    // `track` is defaulted and absent, which is the case the whole
    // function exists for.
    let out = set(src, &[Step::Key("root")], "track", r##""#102030ff""##).unwrap();
    let doc = crate::scene::parse(&out).expect("parses");
    let tree = crate::scene::build(&doc).expect("builds");
    let root = tree.get(crate::widget::ROOT).unwrap();
    let crate::widget::Kind::Bar { track, .. } = &tree.get(root.children[0]).unwrap().kind else {
        panic!("expected a bar");
    };
    assert_eq!(*track, crate::Color::rgba(0x10, 0x20, 0x30, 0xff));
}

/// A three-element array, with the surrounding document a scene has.
const ARR: &str = r#"{"root": {"children": [{"n": 0}, {"n": 1}, {"n": 2}]}}"#;

/// The path to that array.
fn arr_path() -> [Step<'static>; 2] {
    [Step::Key("root"), Step::Key("children")]
}

/// The `n` of each element, in order, so a move can be read at a glance.
fn order(src: &str) -> alloc::vec::Vec<i64> {
    let doc = crate::scene::parse(src).expect("must still parse");
    doc.get("root")
        .and_then(|r| r.get("children"))
        .and_then(crate::scene::Value::as_array)
        .expect("an array")
        .iter()
        .map(|e| {
            e.get("n")
                .and_then(crate::scene::Value::as_i64)
                .expect("an n")
        })
        .collect()
}

#[test]
fn inserting_at_the_front_puts_it_first() {
    let out = insert(ARR, &arr_path(), 0, r#"{"n": 9}"#).expect("must insert");
    assert_eq!(order(&out), [9, 0, 1, 2]);
}

#[test]
fn inserting_in_the_middle_shifts_the_rest_along() {
    let out = insert(ARR, &arr_path(), 1, r#"{"n": 9}"#).expect("must insert");
    assert_eq!(order(&out), [0, 9, 1, 2]);
}

#[test]
fn inserting_at_the_length_puts_it_last() {
    let out = insert(ARR, &arr_path(), 3, r#"{"n": 9}"#).expect("must insert");
    assert_eq!(order(&out), [0, 1, 2, 9]);
}

#[test]
fn inserting_past_the_end_still_puts_it_last() {
    // Clamping rather than refusing: the caller asked for "after
    // everything", and there is only one place that can mean.
    let out = insert(ARR, &arr_path(), 999, r#"{"n": 9}"#).expect("must insert");
    assert_eq!(order(&out), [0, 1, 2, 9]);
}

#[test]
fn inserting_into_an_empty_array_works() {
    let src = r#"{"root": {"children": []}}"#;
    let out = insert(src, &arr_path(), 0, r#"{"n": 9}"#).expect("must insert");
    assert_eq!(order(&out), [9]);
}

#[test]
fn inserting_after_a_trailing_comma_does_not_double_it() {
    let src = r#"{"root": {"children": [{"n": 0},]}}"#;
    let out = insert(src, &arr_path(), 1, r#"{"n": 9}"#).expect("must insert");
    assert_eq!(order(&out), [0, 9], "{out}");
    assert!(!out.contains(",,"), "{out}");
}

#[test]
fn inserting_leaves_comments_and_layout_alone() {
    let src =
        "{\n  // keep me\n  \"root\": {\n    \"children\": [\n      {\"n\": 0},\n    ],\n  },\n}";
    let out = insert(src, &arr_path(), 0, r#"{"n": 9}"#).expect("must insert");
    assert!(out.contains("// keep me"), "{out}");
    assert_eq!(order(&out), [9, 0]);
}

#[test]
fn inserting_somewhere_that_is_not_an_array_is_refused() {
    assert!(insert(ARR, &[Step::Key("root")], 0, "1").is_none());
}

#[test]
fn inserting_at_a_path_that_does_not_exist_is_refused() {
    assert!(insert(ARR, &[Step::Key("nope")], 0, "1").is_none());
}

#[test]
fn a_removed_then_inserted_element_lands_where_it_was_asked_to() {
    // The move the editor performs: take element 0 out and put it back at
    // the end. Counting the destination in the list it has already left is
    // what makes this land on 2 rather than one short of it.
    let mut elem = alloc::vec::Vec::from(arr_path());
    elem.push(Step::Index(0));
    let without = remove(ARR, &elem).expect("must remove");
    let out = insert(&without, &arr_path(), 2, r#"{"n": 0}"#).expect("must insert");
    assert_eq!(order(&out), [1, 2, 0]);
}

#[test]
fn an_inserted_scene_widget_still_builds() {
    let src = r#"{"width":10,"height":10,"root":{"type":"panel","rect":[0,0,10,10],
                      "children":[{"type":"bar","rect":[0,0,5,5]}]}}"#;
    let path = [Step::Key("root"), Step::Key("children")];
    let out = insert(src, &path, 0, r#"{"type":"led","rect":[1,1,2,2]}"#).expect("must insert");
    let doc = crate::scene::parse(&out).expect("parses");
    let tree = crate::scene::build(&doc).expect("builds");
    assert_eq!(tree.len(), 4, "root, panel, led, bar");
}

#[test]
fn unset_removes_a_middle_key_and_its_comma() {
    let src = r#"{ "type": "bar", "antialias": true, "rect": [0, 0, 1, 1] }"#;
    let out = unset(src, &[], "antialias").expect("removed");
    assert_eq!(out, r#"{ "type": "bar", "rect": [0, 0, 1, 1] }"#);
}

#[test]
fn unset_removes_a_last_key_with_the_comma_before_it() {
    let src = "{\n  \"type\": \"bar\",\n  \"antialias\": false\n}";
    let out = unset(src, &[], "antialias").expect("removed");
    assert_eq!(out, "{\n  \"type\": \"bar\"\n}");
}

#[test]
fn unset_reaches_into_a_nested_widget() {
    let src = r#"{"root":{"type":"panel","children":[{"type":"bar","antialias":true,"rect":[0,0,1,1]}]}}"#;
    let path = [Step::Key("root"), Step::Key("children"), Step::Index(0)];
    let out = unset(src, &path, "antialias").expect("removed");
    assert_eq!(
        out,
        r#"{"root":{"type":"panel","children":[{"type":"bar","rect":[0,0,1,1]}]}}"#
    );
}

#[test]
fn unset_of_a_missing_key_is_none() {
    assert!(unset(r#"{ "type": "bar" }"#, &[], "antialias").is_none());
}

#[test]
fn set_then_unset_is_the_identity() {
    let src = r#"{ "type": "bar", "rect": [0, 0, 1, 1] }"#;
    let with = set(src, &[], "antialias", "true").expect("set");
    assert_ne!(with, src);
    assert_eq!(unset(&with, &[], "antialias").expect("unset"), src);
}

#[test]
fn append_goes_before_a_comment_that_ends_the_array_not_inside_it() {
    let out = append("[1 // one\n]", &[], "2").unwrap();
    assert_eq!(out, "[1, 2 // one\n]");
    let doc = crate::scene::parse(&out).unwrap();
    assert_eq!(doc.as_array().map(<[_]>::len), Some(2));
}

#[test]
fn insert_at_the_end_goes_before_a_trailing_comment() {
    let out = insert("[1 /* one */]", &[], 9, "2").unwrap();
    assert_eq!(out, "[1, 2 /* one */]");
}

#[test]
fn remove_takes_the_separator_past_a_comment() {
    let out = remove("[1 /* one */, 2]", &[Step::Index(0)]).unwrap();
    assert_eq!(out, "[ 2]");
    let out = remove("[1, /* two */ 2]", &[Step::Index(1)]).unwrap();
    assert_eq!(out, "[1]");
}

#[test]
fn a_comma_inside_a_comment_is_not_a_separator() {
    let out = remove("[1 /* , */]", &[Step::Index(0)]).unwrap();
    assert_eq!(out, "[ /* , */]");
}

#[test]
fn unset_finds_its_key_past_a_comment() {
    let out = unset(r#"{"a" /* x */ : 1, "b": 2}"#, &[], "a").unwrap();
    assert_eq!(out, r#"{ "b": 2}"#);
}

#[test]
fn set_into_an_object_holding_only_a_comment_adds_no_comma() {
    let out = set("{ /* empty */ }", &[], "a", "1").unwrap();
    assert_eq!(out, r#"{"a": 1 /* empty */ }"#);
}

#[test]
fn replace_refuses_an_element_an_empty_array_does_not_have() {
    assert_eq!(
        replace(r#"{"a":[]}"#, &[Step::Key("a"), Step::Index(0)], "1"),
        None
    );
}

#[test]
fn insert_into_an_empty_array_leaves_no_stray_comma() {
    assert_eq!(insert("[]", &[], 0, "1").unwrap(), "[1]");
}
