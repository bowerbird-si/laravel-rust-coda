#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_coda_core::{Limits, Parser};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let parser = Parser::new(Limits::new(1024, 1));
    let _ = parser.parse_raw_bytes(data);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = parser.parse_raw_lines([text]);
    }
});
