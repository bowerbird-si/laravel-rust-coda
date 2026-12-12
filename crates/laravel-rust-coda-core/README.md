# laravel-rust-coda-core

Independent Rust implementation of the behaviour of `codelicious/php-coda-parser`. It parses Belgian
CODA bank statements without a framework. Use `Parser::parse_bytes` for Latin-1
files and `Parser::parse_str` for text already decoded to UTF-8.

See the [guide](https://oss.bowerbird.si/coda/) for input formats, limits and
differences from PHP. This is an independent implementation under MIT.

Community package, not affiliated with Laravel.
