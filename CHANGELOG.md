# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.4.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.3
Update both dependencies if you use the Laravel adapter.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-coda = "0.3"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-coda = "0.4"
```

If you use only `laravel-rust-coda-core`, update it to `"0.4"`. The core crate remains independent of Laravel.

## [0.3.0] - 2026-12-23

Requires `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Migration from 0.2

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-coda = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-coda = "0.3"
```

If you use only `laravel-rust-coda-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).

### Migration from 0.1

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-coda = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-coda = "0.2"
```

If you use only `laravel-rust-coda-core`, update it to `"0.2"`. The core crate remains independent of Laravel.

## [0.1.1] - 2026-12-12

### Changed

- Describe both crates as independent implementations of the upstream PHP behaviour in the docs and registry metadata.
- Adopt package kit v0.3.21.
- Replay four PHP fixtures covering communication indicators, detail grouping, record 3.1 SEPA family, and short type 105 payloads.

## [0.1.0] - 2026-12-12

### Added

- Parse Belgian CODA files as statements or as individual typed records in the framework-free core.
- Assemble transaction groups and communications, including SEPA direct-debit details.
- Keep balances and movement amounts in exact thousandths of the currency unit.
- Register a configured parser in Laravel for Rust 0.3 and parse multipart uploads.

### Security

- Bound input bytes, non-empty records, and physical items from line iterators.
- Reject impossible calendar dates with a typed error. PHP can roll such dates over to a different day.
- Omit statement contents from parser errors and model debug output.
