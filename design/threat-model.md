# Threat model: `laravel-rust-coda`

## 1. Assets and trust boundary

`laravel-rust-coda` (and its Go twin `laravel-go-coda`) parses Belgian CODA bank statement files supplied by external banks, accounting exports, or user file uploads. Every input file, byte slice, or string crosses an untrusted boundary into the parser.

Assets to protect:
- **Process availability** — No panics, out-of-bounds slices, integer overflows, or unbounded memory growth on malformed or oversized inputs.
- **Financial data integrity** — No silent truncation, mis-signed amounts, impossible calendar dates, or mis-attributed transactions when records are malformed.
- **Privacy of financial data** — Error messages and debug output must never echo raw bank statement lines, IBANs, amounts, or counterparty names.

## 2. Testable input contract and limits

All parser entry points (`parse_file`, `parse_bytes`, `parse_str`, `parse_lines`, and their raw record equivalents) must enforce bounded resource limits, configurable via parser options:

- **Default maximum input size:** `16 MiB` (`16 * 1024 * 1024` bytes). Inputs exceeding the limit fail immediately with a typed `InputTooLarge` error before full buffering.
- **Default maximum record count:** `100_000` non-empty records per parse call. Inputs exceeding the limit fail immediately with a typed `TooManyRecords` error so streaming readers cannot accumulate unbounded statement/transaction vectors.
- **Line iterator cap:** An already-split iterator counts every item against a separate cap of the byte budget plus one. Empty items use neither encoded bytes nor the non-empty-record budget. The item cap bounds work even if empty items keep arriving.
- **Linear time complexity:** Single $O(n)$ pass over records; no backtracking regular expressions or quadratic scans.

## 3. Threats and mitigations

### 3.1 Malformed record lengths and multibyte UTF-8 boundaries

- **Threat:** A line shorter or longer than 128 characters, or containing multibyte UTF-8 characters (accented names in Latin-1 transcoded to UTF-8, or raw UTF-8 strings), causes a byte-index slice panic in Rust or misaligned offsets in Go.
- **Mitigation:**
  - Never slice UTF-8 strings by raw byte indices assuming ASCII. Slice by Unicode scalar value (`char` in Rust, `rune` in Go) after verifying the line has exact length 128 characters.
  - Reject any non-empty line whose character length is not exactly 128.
  - Enforce `#![forbid(unsafe_code)]`, `clippy::unwrap_used = "deny"`, and `clippy::expect_used = "deny"` in Rust.

### 3.2 Character encoding confusion

- **Threat:** Non-UTF-8 bytes in a CODA file (e.g. ISO-8859-1 accented letters `é`, `è`, `ç`, or invalid UTF-8 sequences in Go strings) cause decoding errors or shift character offsets.
- **Mitigation:**
  - File-reading and raw-byte APIs (`parse_file`, `parse_bytes`) decode raw bytes as ISO-8859-1 (every byte `0x00..=0xFF` maps 1:1 to `U+0000..=U+00FF`, total and infallible).
  - String APIs accept UTF-8. In Go (where `string` can hold arbitrary bytes), validate `utf8.ValidString` and return a typed `InvalidEncoding` error rather than silently replacing bytes with `U+FFFD`.

### 3.3 Invalid numeric fields, dates, and integer overflow

- **Threat:** Non-digit characters in amounts, dates, or sequence numbers, or impossible calendar dates (e.g. `310226` or `000000`), cause panics or silent financial corruption.
- **Mitigation:**
  - Validate that every numeric field contains only ASCII digits (`0`–`9`) and has the exact expected width before parsing.
  - Validate calendar dates strictly (valid month `1..=12`, valid day for that month and leap year), rejecting impossible dates with a typed `InvalidDate` error.
  - Use checked arithmetic or `i64` for 15-digit milli-units ($10^{15} - 1 < 2^{63} - 1$).

### 3.4 Privacy in error messages

- **Threat:** Returning raw line contents in parse errors leaks sensitive bank statement data into application logs or error trackers.
- **Mitigation:**
  - Typed errors (`Io`, `InvalidEncoding`, `InputTooLarge`, `TooManyRecords`, `EmptyInput`, `InvalidLineLength`, `UnknownRecordType`, `InvalidField`, `InvalidDate`) report only the 1-based line number, record type, and field name—never the raw line text or raw field value.

### 3.5 Path traversal in file-based APIs

- **Threat:** Passing an unsanitized user-controlled path to `parse_file` reads arbitrary local files.
- **Mitigation:**
  - Document that callers must validate file paths or prefer `parse_bytes` / `parse_str` on already-read upload bytes.

### 3.6 Fuzzing

- **Requirement for implementation:** Provide fuzz targets covering both the raw record parser and the statement parser over arbitrary byte slices and arbitrary UTF-8 strings, asserting no panics and bounded allocations on any input.
