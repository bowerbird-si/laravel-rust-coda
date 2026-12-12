//! Rust port of codelicious/php-coda-parser: TODO: one sentence on what laravel-rust-coda does.
//!
//! Upstream: <https://github.com/wimverstuyf/php-coda-parser>
//!
//! ```
//! assert_eq!(laravel_rust_coda::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_coda::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
