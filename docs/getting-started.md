# Getting started

Install the adapter in your Laravel for Rust 0.3 application.

```toml
[dependencies]
laravel-rust-coda = { git = "https://github.com/bowerbird-si/laravel-rust-coda" }
```

The [quick start](https://github.com/bowerbird-si/laravel-rust-coda#quick-start)
parses one synthetic trailer record. For a statement file, call
`Parser::default().parse_file(path)` with a trusted local path. For a program
without Laravel, use the same `Parser` from `laravel-rust-coda-core`.

## Read a Laravel upload

Register the service provider in the application builder. You can set limits in
the application's config hook. Omit the hook to accept up to 16 MiB and 100,000
non-empty records per parse call.

```rust
use laravel::Application;
use laravel_rust_coda::{CodaConfig, CodaServiceProvider, Limits};

let _builder = Application::configure()
    .with_providers(|providers| {
        providers.add(CodaServiceProvider);
    })
    .with_config(|config, _| {
        config.set(CodaConfig::new(Limits::new(4 * 1024 * 1024, 25_000)));
    });
```

In a handler, inject `Parser` with `Inject<Parser>`. Pass it and a validated
`UploadedFile` to `parse_upload` for statements or `parse_raw_upload` for
individual records. The helpers read Laravel's temporary file on Tokio's
blocking pool. Apply your application's request size limit and upload validation
to the route as well.

## Choose the input method

| Input | Statement method | Raw record method |
| --- | --- | --- |
| Trusted path to a Latin-1 file | `parse_file` | `parse_raw_file` |
| Latin-1 bytes | `parse_bytes` | `parse_raw_bytes` |
| Buffered Latin-1 reader | `parse_reader` | `parse_raw_reader` |
| Newline-delimited UTF-8 | `parse_str` | `parse_raw_str` |
| UTF-8 records without delimiters | `parse_lines` | `parse_raw_lines` |

Files accept LF and CRLF. Each non-empty record must contain exactly 128
characters. File and text limits count actual encoded bytes, including supplied
line endings. Line iterators count the sum of the supplied UTF-8 line lengths.
They also accept at most the byte limit plus one iterator item, including empty
items.

## Handle failures

- `Error::InputTooLarge` and `Error::TooManyRecords` mean the input exceeded a configured limit.
- `Error::TooManyLines` means a line iterator exceeded its item limit.
- `Error::EmptyInput`, `Error::InvalidLineLength` and `Error::UnknownRecordType` indicate input framing or record type problems.
- `Error::InvalidField` indicates a malformed numeric field. `Error::InvalidDate` indicates an impossible calendar date, such as 31 February.
- `Error::Io` carries only the I/O error kind. Read failures omit the upload file name and path.

The errors and the parsed models' `Debug` output omit statement contents. Pass
a framework-owned upload handle or statement bytes when the filename comes from a request.
