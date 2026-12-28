// SPDX-License-Identifier: GPL-3.0-only
//! Board files: one that reads, and one for each way of not reading.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::*;

#[test]
fn a_whole_file_reads_with_comments_and_a_trailing_comma() {
    let board = parse(
        r#"// The CM3 daughter board.
           {
             "display": [2400, 900],
             "pins": [26, 19, 31, 0, 53],
             "lamps": "high", // through a high-side driver
           }"#,
    )
    .unwrap();
    assert_eq!(board.display, Some(Size { w: 2400, h: 900 }));
    assert_eq!(
        board.pins.map(|p| p.as_slice().to_vec()),
        Some(Vec::from([26, 19, 31, 0, 53]))
    );
    assert_eq!(board.lamps, Level::High);
}

#[test]
fn an_empty_object_leaves_everything_to_the_firmware() {
    let board = parse("{}").unwrap();
    assert_eq!(board.display, None);
    assert_eq!(board.pins, None);
    assert_eq!(board.lamps, Level::Low);
}

#[test]
fn a_null_field_is_an_absent_one() {
    let board = parse(r#"{ "display": null, "pins": null, "lamps": null }"#).unwrap();
    assert_eq!(board, Board::default());
}

#[test]
fn a_board_may_have_no_pins_or_as_many_as_the_word_has_bits() {
    let none = parse(r#"{ "pins": [] }"#).unwrap();
    assert_eq!(none.pins.map(|p| p.as_slice().len()), Some(0));

    let all: Vec<String> = (0..MAX_PINS).map(|g| format!("{g}")).collect();
    let full = parse(&format!(r#"{{ "pins": [{}] }}"#, all.join(","))).unwrap();
    let table = full.pins.expect("the file gave a table");
    assert_eq!(table.as_slice().len(), MAX_PINS);
    assert_eq!(table.as_slice()[MAX_PINS - 1], 31);
}

#[test]
fn text_that_is_not_a_document_is_a_parse_error() {
    assert!(matches!(
        parse(r#"{ "pins": [1, 2"#),
        Err(BoardError::Parse(_))
    ));
    assert!(matches!(parse(""), Err(BoardError::Parse(_))));
}

#[test]
fn a_document_that_is_not_an_object_is_refused() {
    assert_eq!(parse("[26, 19]"), Err(BoardError::NotAnObject));
}

#[test]
fn a_misspelt_field_is_named_rather_than_skipped() {
    assert_eq!(
        parse(r#"{ "pin": [26] }"#),
        Err(BoardError::UnknownField(String::from("pin")))
    );
}

#[test]
fn a_display_must_be_two_whole_positive_numbers() {
    const BAD: Result<Board, BoardError> = Err(BoardError::BadField { field: "display" });
    assert_eq!(parse(r#"{ "display": 2400 }"#), BAD);
    assert_eq!(parse(r#"{ "display": [2400] }"#), BAD);
    assert_eq!(parse(r#"{ "display": [2400, 900, 60] }"#), BAD);
    assert_eq!(parse(r#"{ "display": [2400, "900"] }"#), BAD);
    assert_eq!(parse(r#"{ "display": [2400.5, 900] }"#), BAD);
    assert_eq!(parse(r#"{ "display": [-2400, 900] }"#), BAD);
    assert_eq!(parse(r#"{ "display": [4294967296, 900] }"#), BAD);
}

#[test]
fn a_display_of_no_size_is_its_own_error() {
    assert_eq!(
        parse(r#"{ "display": [0, 900] }"#),
        Err(BoardError::ZeroDisplay)
    );
    assert_eq!(
        parse(r#"{ "display": [2400, 0] }"#),
        Err(BoardError::ZeroDisplay)
    );
}

#[test]
fn pins_must_be_a_list_of_whole_numbers() {
    const BAD: Result<Board, BoardError> = Err(BoardError::BadField { field: "pins" });
    assert_eq!(parse(r#"{ "pins": 26 }"#), BAD);
    assert_eq!(parse(r#"{ "pins": [26, "19"] }"#), BAD);
    assert_eq!(parse(r#"{ "pins": [26, 19.5] }"#), BAD);
}

#[test]
fn one_pin_more_than_the_word_holds_is_too_many() {
    let pins: Vec<String> = (0..=MAX_PINS).map(|g| format!("{g}")).collect();
    assert_eq!(
        parse(&format!(r#"{{ "pins": [{}] }}"#, pins.join(","))),
        Err(BoardError::TooManyPins(MAX_PINS + 1))
    );
}

#[test]
fn a_gpio_the_chip_does_not_have_names_the_pin_that_asked_for_it() {
    assert_eq!(
        parse(r#"{ "pins": [26, 54] }"#),
        Err(BoardError::GpioOutOfRange { pin: 2, gpio: 54 })
    );
    assert_eq!(
        parse(r#"{ "pins": [-1] }"#),
        Err(BoardError::GpioOutOfRange { pin: 1, gpio: -1 })
    );
    assert_eq!(
        parse(r#"{ "pins": [26, 19, 1000] }"#),
        Err(BoardError::GpioOutOfRange { pin: 3, gpio: 1000 })
    );
}

#[test]
fn one_gpio_under_two_pins_is_refused() {
    assert_eq!(
        parse(r#"{ "pins": [26, 19, 26] }"#),
        Err(BoardError::DuplicateGpio(26))
    );
}

#[test]
fn lamps_light_low_or_high_and_nothing_else() {
    const BAD: Result<Board, BoardError> = Err(BoardError::BadField { field: "lamps" });
    assert_eq!(parse(r#"{ "lamps": "low" }"#).unwrap().lamps, Level::Low);
    assert_eq!(parse(r#"{ "lamps": "high" }"#).unwrap().lamps, Level::High);
    assert_eq!(parse(r#"{ "lamps": "HIGH" }"#), BAD);
    assert_eq!(parse(r#"{ "lamps": true }"#), BAD);
}

#[test]
fn a_board_is_a_client_unless_it_says_it_stands_alone() {
    assert_eq!(parse("{}").unwrap().role, Role::Client);
    let alone = parse(r#"{ "name": "CM3 daughter board", "role": "standalone" }"#).unwrap();
    assert_eq!(alone.role, Role::Standalone);
    assert_eq!(
        parse(r#"{ "role": "server" }"#),
        Err(BoardError::BadField { field: "role" })
    );
    assert_eq!(
        parse(r#"{ "name": 3 }"#),
        Err(BoardError::BadField { field: "name" })
    );
}

#[test]
fn the_console_the_bus_and_the_card_keep_their_pins() {
    for gpio in [8, 9, 10, 11, 14, 15, 48, 53] {
        assert!(fixed_use(gpio).is_some(), "GPIO {gpio}");
    }
    for gpio in [0, 7, 12, 13, 16, 26, 47] {
        assert_eq!(fixed_use(gpio), None, "GPIO {gpio}");
    }
}
