# Threat model: `laravel-rust-coda`

## 1. Assets and trust boundary

`laravel-rust-coda` parses Belgian CODA bank statement files supplied by external banks, accounting exports, or user file uploads. Every input file or string crosses an untrusted boundary into the parser.

Assets to protect:
- **Process availability** — No panics, out-of-bounds slices, integer overflows, or unbounded memory growth on malformed or oversized inputs.
- **Financial data integrity** — No silent truncation, mis-signed amounts, or mis-attributed transactions when records are malformed.
- **Privacy of financial data** — Error messages and debug output must not leak full bank statement contents into logs unintentionally.

## 2. Threats and mitigations

### 2.1 Oversized or adversarial input (DoS / memory exhaustion)

- **Threat:** An attacker uploads a multi-gigabyte file or a file with millions of records, exhausting memory or CPU.
- **Mitigation:**
  - Reject or bound file/input size before buffering unbounded allocations (document and enforce a configurable maximum input size or streaming line reader in the implementation).
  - Process records in a single linear pass ($O(n)$ in record count); no backtracking regular expressions or quadratic scans.

### 2.2 Malformed record lengths and multibyte UTF-8 boundaries

- **Threat:** A line shorter or longer than 128 characters, or containing multibyte UTF-8 characters (accented names in Latin-1 transcoded to UTF-8, or raw UTF-8 strings), causes a byte-index slice panic in Rust.
- **Mitigation:**
  - Never slice `&str` by raw byte indices assuming ASCII. Slice by `char` count or convert each 128-character record into a fixed-length character view after verifying `line.chars().count() == 128`.
  - Reject any non-empty line whose character length is not exactly 128.
  - Enforce `#![forbid(unsafe_code)]`, `clippy::unwrap_used = "deny"`, and `clippy::expect_used = "deny"`.

### 2.3 Character encoding confusion

- **Threat:** Non-UTF-8 bytes in a CODA file (e.g. ISO-8859-1 accented letters `é`, `è`, `ç`, or invalid UTF-8 sequences) cause decoding errors or shift character offsets.
- **Mitigation:**
  - File-reading APIs decode raw bytes as ISO-8859-1 (every byte `0x00..=0xFF` maps 1:1 to Unicode code point `U+0000..=U+00FF`, so decoding is total and cannot fail or shift character positions).
  - String APIs accept valid Rust `&str` (UTF-8) and index by Unicode scalar value.

### 2.4 Invalid numeric fields, dates, and integer overflow

- **Threat:** Non-digit characters in amounts, dates, or sequence numbers, or impossible calendar dates (e.g. `321399` or `000000`), cause panics or silent corruption.
- **Mitigation:**
  - Validate that every numeric field contains only ASCII digits (`0`–`9`) and has the exact expected width before parsing.
  - Validate calendar dates strictly (valid month `1..=12`, valid day for the month and leap year).
  - Use checked arithmetic or sufficiently wide types (`i64` for 15-digit milli-units, since $10^{15} - 1 < 2^{63} - 1$).

### 2.5 Malformed record ordering and missing records

- **Threat:** A file contains orphaned `2.2`/`2.3`/`3.x` records without a `2.1`, or lacks Record `0`, `1`, `8`, or `9`.
- **Mitigation:**
  - Handle missing header/balance records deterministically using the documented defaults (`0001-01-01`, `0.0`, `"0"`, empty account fields).
  - Drop orphaned movement/information groups without a Record `2.1` rather than panicking.

### 2.6 Path traversal in file-based APIs

- **Threat:** Passing an unsanitized user-controlled path to `parse_file` reads arbitrary local files.
- **Mitigation:**
  - Document that callers must validate file paths or prefer `parse_str` / `parse_lines` on already-read upload bytes.

### 2.7 Fuzzing

- **Requirement for implementation:** Provide fuzz targets covering both the raw record parser and the statement parser over arbitrary byte slices and arbitrary UTF-8 strings, asserting no panics on any input.
