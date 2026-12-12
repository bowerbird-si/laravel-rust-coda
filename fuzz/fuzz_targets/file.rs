#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_coda_core::{Limits, Parser};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let parser = Parser::new(Limits::new(32 * 1024, 200));
    let streamed = parser.parse_reader(data);
    if data.len() <= parser.limits().max_bytes() {
        assert_eq!(parser.parse_bytes(data), streamed);
    }
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = parser.parse_str(text);
    }
});
