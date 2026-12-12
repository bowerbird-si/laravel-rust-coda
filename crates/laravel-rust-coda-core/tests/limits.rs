//! Resource limits and privacy tests for untrusted input.

use laravel_rust_coda_core::{Error, Limits, Parser};
use std::io;

const TRAILER: &str = "9               000008000000000000000000000000500000                                                                           2";

#[test]
fn byte_limit_counts_line_endings_and_utf8_bytes() {
    let utf8 = TRAILER.replace(' ', "é");
    let limit = utf8.len();
    let parser = Parser::new(Limits::new(limit, 1));
    assert!(parser.parse_raw_str(&utf8).is_ok());
    assert_eq!(
        parser.parse_raw_str(&format!("{utf8}\n")),
        Err(Error::InputTooLarge)
    );
    assert_eq!(
        parser.parse_raw_reader(io::Cursor::new(format!("{TRAILER}\r\n").into_bytes())),
        Parser::default().parse_raw_lines([TRAILER])
    );
}

#[test]
fn record_limit_ignores_empty_lines_and_reports_physical_line() {
    let parser = Parser::new(Limits::new(1024, 1));
    assert_eq!(
        parser.parse_raw_lines(["", TRAILER, "", TRAILER]),
        Err(Error::TooManyRecords { line: 4 })
    );
}

#[test]
fn long_reader_and_sensitive_errors_are_bounded() {
    let parser = Parser::new(Limits::new(1024, 10));
    assert_eq!(
        parser.parse_raw_reader(io::BufReader::new(io::repeat(b'x'))),
        Err(Error::InvalidLineLength { line: 1 })
    );
    let invalid = "PRIVATE".to_owned() + &" ".repeat(121);
    let error = parser.parse_raw_lines([invalid]);
    assert_eq!(error, Err(Error::UnknownRecordType { line: 1 }));
    assert!(!format!("{error:?}").contains("PRIVATE"));
}

#[test]
fn empty_line_iterators_stop_at_the_first_excess_item_in_both_views() {
    let parser = Parser::new(Limits::new(0, 0));
    let polls = std::cell::Cell::new(0);
    let empty_lines = || std::iter::repeat_n("", 3).inspect(|_| polls.set(polls.get() + 1));

    assert_eq!(
        parser.parse_lines(empty_lines()),
        Err(Error::TooManyLines { line: 2 })
    );
    assert_eq!(polls.get(), 2);

    polls.set(0);
    assert_eq!(
        parser.parse_raw_lines(empty_lines()),
        Err(Error::TooManyLines { line: 2 })
    );
    assert_eq!(polls.get(), 2);
    assert_eq!(parser.parse_lines([""]), Err(Error::EmptyInput));
}
