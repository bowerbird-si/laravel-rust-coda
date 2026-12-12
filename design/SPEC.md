# Specification: Belgian CODA bank statement parser

This document specifies the behaviour of `laravel-rust-coda` (and its Go twin `laravel-go-coda`), an independent MIT-licensed implementation of the public behaviour of `codelicious/php-coda-parser` `v2.8` (`63036848ab2e2bf96e19a9f9e571406656a8aee2`, GPL-2.0).

Implementers must work only from this specification, the public standards listed below, the upstream package's published README, and the generated conformance fixtures under `conformance/fixtures/`. Implementers must never read the upstream PHP source code or upstream PHP test suite.

## 1. Public specifications and references

1. **Febelfin CODA Standard, Version 2.6** — *Coded Statement of Account* (Febelfin / Belgian Financial Sector Federation). Defines the fixed-width 128-character record format, record types `0`, `1`, `2` (articles `2.1`, `2.2`, `2.3`), `3` (articles `3.1`, `3.2`, `3.3`), `4`, `8`, and `9`, field offsets (1-indexed in the standard; 0-indexed character offsets are noted alongside below), transaction code taxonomy (type, family, operation, category), structured communication formats (`101`, `102`, `105`, `127`), and account structure codes (`0`–`3`).
2. **ISO 4217** — Three-letter currency codes (for example `EUR`, `USD`).
3. **ISO 3166-1 alpha-2** — Two-letter country codes (for example `BE`).
4. **ISO 9362** — Business Identifier Codes (BIC, 8 or 11 characters).
5. **ISO 13616** — International Bank Account Number (IBAN).
6. **ISO/IEC 8859-1 (Latin-1)** — Single-byte character encoding historically used by Belgian banks for CODA files.

## 2. Architecture and public API surface

The package provides two parsing levels and a small set of typed domain models:

1. **Simple (statement-level) parser** — The primary entry point. Accepts either a file path, a string containing newline-delimited CODA records, or a sequence of individual record lines, and returns an ordered list of parsed statements.
2. **Raw (record-level) parser** — Accepts the same inputs and returns the flat ordered list of typed 128-character CODA records (`0`, `1`, `2.1`, `2.2`, `2.3`, `3.1`, `3.2`, `3.3`, `4`, `8`, `9`) without grouping them into statements or filtering globalized movements.

### 2.1 Public models (simple view)

- **Statement**
  - `date`: creation date from Header record (`0`), or sentinel `0001-01-01` if absent.
  - `account`: the statement holder's `Account`.
  - `sequence_number`: statement sequence number from Old Balance record (`1`), formatted as a string (defaults to `"0"` if absent).
  - `initial_balance`: signed opening balance from Old Balance record (`1`), in currency units (defaults to `0.0` if absent).
  - `new_balance`: signed closing balance from New Balance record (`8`), in currency units (defaults to `0.0` if absent).
  - `new_date`: closing balance date from New Balance record (`8`), or sentinel `0001-01-01` if absent.
  - `informational_message`: free communication text assembled from Free Communication records (`4`), or empty string if none.
  - `transactions`: ordered list of `Transaction` items.
- **Account** (statement holder)
  - `name`: account holder name (from Record `1`, trimmed).
  - `bic`: account-holding bank BIC (from Record `0`, trimmed).
  - `company_identification_number`: company identification number (from Record `0`, trimmed).
  - `number`: account number or IBAN (from Record `1`, trimmed).
  - `currency_code`: ISO 4217 currency code (from Record `1`, trimmed).
  - `country_code`: ISO 3166-1 alpha-2 country code (from Record `1`, trimmed; `"BE"` for Belgian IBAN structure `2`).
  - `description`: account description (from Record `1`, trimmed).
- **Transaction**
  - `account`: `CounterpartyAccount` (other party's account details).
  - `statement_sequence`: statement sequence number from Record `2.1` (integer).
  - `transaction_sequence`: continuous sequence number from Record `2.1` (integer).
  - `transaction_sequence_detail`: detail sequence number from Record `2.1` (integer).
  - `transaction_date`: entry/booking date from Record `2.1`.
  - `valuta_date`: value date from Record `2.1`.
  - `amount`: signed transaction amount in currency units (positive for credit, negative for debit).
  - `message`: assembled free-text communication (trimmed).
  - `structured_message`: extracted structured communication string, or empty string if none.
  - `sepa_direct_debit`: optional `SepaDirectDebit` metadata when Record `2.1` carries structured communication type `127` with transaction code family `05`.
  - `transaction_code`: `TransactionCode` (`type`, `family`, `operation`, `category`).
  - `client_reference`: customer reference from Record `2.2` (trimmed), or empty string if absent.
- **CounterpartyAccount**
  - `name`: counterparty name from Record `2.3` (trimmed).
  - `bic`: counterparty bank BIC from Record `2.2` (trimmed).
  - `number`: counterparty account number or IBAN from Record `2.3` (trimmed).
  - `currency_code`: counterparty currency code split from Record `2.3` (trimmed).
- **TransactionCode**
  - `type`: 1-digit transaction type code.
  - `family`: 2-digit transaction family code.
  - `operation`: 2-digit transaction operation code.
  - `category`: 3-digit transaction category code.
- **SepaDirectDebit**
  - `settlement_date`: settlement date (`DDMMYY` -> `20YY-MM-DD`).
  - `direct_debit_type`: 1-digit integer type code.
  - `scheme`: 1-digit integer scheme code.
  - `paid_reason`: 1-digit integer paid/reason code.
  - `creditor_identification_code`: trimmed creditor identifier (up to 35 characters).
  - `mandate_reference`: trimmed mandate reference (remaining characters after creditor ID).

### 2.2 Public models (raw record view)

Each raw record corresponds directly to one of the 11 Febelfin CODA 2.6 record/article types listed in §4, exposing the parsed fields of that record.

## 3. Input handling, encodings, and error rules

1. **Line splitting and empty lines:**
   - File input splits on `\r\n` or `\n` (ignoring trailing line terminators) and skips completely empty lines.
   - Line-array input skips empty string entries (`""`).
   - If no non-empty lines remain, parsing fails with an empty-input error.
2. **Character encoding:**
   - CODA files are historically encoded in ISO-8859-1. File-based parsing decodes bytes as ISO-8859-1 into UTF-8 before slicing characters.
   - String/line-array parsing accepts UTF-8 strings directly and slices by Unicode scalar value (character), not raw byte offset.
3. **Record length and dispatch:**
   - Every non-empty record must be **exact length 128 characters**. Shorter or longer lines fail with an invalid-line error.
   - Record dispatch inspects the leading character(s):
     - `"0"` -> Header record (`0`)
     - `"1"` -> Old balance record (`1`)
     - `"21"`, `"22"`, `"23"` -> Movement records (`2.1`, `2.2`, `2.3`)
     - `"31"`, `"32"`, `"33"` -> Information records (`3.1`, `3.2`, `3.3`)
     - `"4"` -> Free communication record (`4`)
     - `"8"` -> New balance record (`8`)
     - `"9"` -> Trailer record (`9`)
   - Any other leading code fails with an invalid-line error.
4. **Field validation:**
   - Numeric fields (dates, amounts, sequence numbers, paper statement sequence numbers, statement sequence numbers, transaction codes) must consist solely of ASCII digits (`0`–`9`) and have the exact expected character width; otherwise parsing fails with an invalid-value error.
   - Calendar dates must be valid calendar dates (e.g. month `01`–`12`, valid day for that month/year); invalid calendar dates fail with an invalid-value error.

## 4. Febelfin CODA 2.6 record layouts

All offsets below are **0-indexed character offsets** (equal to Febelfin 1-indexed position minus 1) with character lengths.

### 4.1 Record 0 — Header (Identification)

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record identification | 0 | 1 | `"0"` |
| Creation date | 5 | 6 | `DDMMYY` -> `20YY-MM-DD` |
| Bank identification number | 11 | 3 | Trimmed |
| Application code | 14 | 2 | Trimmed |
| Duplicate indicator | 16 | 1 | `"D"` => `true`, otherwise `false` |
| File reference | 24 | 10 | Trimmed |
| Addressee / account holder name | 34 | 26 | Trimmed |
| Bank BIC | 60 | 11 | Trimmed |
| Company identification number | 71 | 11 | Trimmed |
| External application code | 83 | 5 | Trimmed |
| Transaction reference | 88 | 16 | Trimmed |
| Related reference | 104 | 16 | Trimmed |
| Version code | 127 | 1 | Exact 1 char |

### 4.2 Record 1 — Old Balance (Initial State)

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record identification | 0 | 1 | `"1"` |
| Account structure | 1 | 1 | `"0"`, `"1"`, `"2"`, or `"3"` |
| Statement sequence number | 2 | 3 | 3 ASCII digits -> integer |
| Account number & currency block | 5 | 37 | Parsed by account structure (see below) |
| Old balance (sign + 15 digits) | 42 | 16 | Signed amount (see §5.1) |
| Old balance date | 58 | 6 | `DDMMYY` -> `20YY-MM-DD` |
| Account holder name | 64 | 26 | Trimmed |
| Account description | 90 | 35 | Trimmed |
| Paper statement sequence number | 125 | 3 | 3 ASCII digits -> integer |

**Account number & currency block (37 characters, relative offsets 0..37):**
- Structure `"0"` (Belgian BBAN): number `0..12` (12 chars), currency `13..16` (3 chars), country `17..19` (2 chars), `is_iban = false`.
- Structure `"1"` (Foreign account): number `0..34` (34 chars), currency `34..37` (3 chars), country `""`, `is_iban = false`.
- Structure `"2"` (Belgian IBAN): number `0..31` (31 chars), currency `34..37` (3 chars), country `"BE"`, `is_iban = true`.
- Structure `"3"` (Foreign IBAN): number `0..34` (34 chars), currency `34..37` (3 chars), country `""`, `is_iban = true`.
- Any other structure code: number `""`, currency `""`, country `""`, `is_iban = false`.
All extracted account number, currency, and country strings are trimmed of surrounding whitespace.

### 4.3 Record 2.1 — Movement Part 1

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record & article code | 0 | 2 | `"21"` |
| Continuous sequence number | 2 | 4 | 4 ASCII digits -> integer |
| Detail number | 6 | 4 | 4 ASCII digits -> integer |
| Bank reference | 10 | 21 | Trimmed |
| Movement sign + amount | 31 | 16 | Signed amount (see §5.1) |
| Value date | 47 | 6 | `DDMMYY` -> `20YY-MM-DD` |
| Transaction code | 53 | 8 | 8 ASCII digits: type(1) + family(2) + operation(2) + category(3) |
| Communication indicator + payload | 61 | 54 | 1-char indicator (`"0"` free, `"1"` structured) + 53-char payload |
| Entry / transaction date | 115 | 6 | `DDMMYY` -> `20YY-MM-DD` |
| Statement sequence number | 121 | 3 | 3 ASCII digits -> integer |
| Globalization code | 124 | 1 | 1 char -> integer (0–9) |

### 4.4 Record 2.2 — Movement Part 2

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record & article code | 0 | 2 | `"22"` |
| Continuous sequence number | 2 | 4 | 4 ASCII digits -> integer |
| Detail number | 6 | 4 | 4 ASCII digits -> integer |
| Communication continuation | 10 | 53 | Free text (space-normalized, see §5.4) |
| Customer reference | 63 | 35 | Trimmed |
| Counterparty bank BIC | 98 | 11 | Trimmed |
| Transaction type (R-transaction) | 112 | 1 | Exact 1 char |
| ISO reason return code | 113 | 4 | Trimmed |
| Category purpose | 117 | 4 | Trimmed |
| Purpose | 121 | 4 | Trimmed |

### 4.5 Record 2.3 — Movement Part 3

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record & article code | 0 | 2 | `"23"` |
| Continuous sequence number | 2 | 4 | 4 ASCII digits -> integer |
| Detail number | 6 | 4 | 4 ASCII digits -> integer |
| Counterparty account & currency | 10 | 37 | Trimmed; split at last space into number and currency (see §5.5) |
| Counterparty name | 47 | 35 | Trimmed |
| Communication continuation | 82 | 43 | Free text (space-normalized, see §5.4) |

### 4.6 Record 3.1 — Information Part 1

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record & article code | 0 | 2 | `"31"` |
| Continuous sequence number | 2 | 4 | 4 ASCII digits -> integer |
| Detail number | 6 | 4 | 4 ASCII digits -> integer |
| Bank reference | 10 | 21 | Trimmed |
| Transaction code | 31 | 8 | 8 ASCII digits |
| Communication indicator + payload | 39 | 74 | 1-char indicator (`"0"` free, `"1"` structured) + 73-char payload |

### 4.7 Record 3.2 — Information Part 2

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record & article code | 0 | 2 | `"32"` |
| Continuous sequence number | 2 | 4 | 4 ASCII digits -> integer |
| Detail number | 6 | 4 | 4 ASCII digits -> integer |
| Communication continuation | 10 | 105 | Free text (space-normalized, see §5.4) |

### 4.8 Record 3.3 — Information Part 3

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record & article code | 0 | 2 | `"33"` |
| Continuous sequence number | 2 | 4 | 4 ASCII digits -> integer |
| Detail number | 6 | 4 | 4 ASCII digits -> integer |
| Communication continuation | 10 | 90 | Free text (space-normalized, see §5.4) |

### 4.9 Record 4 — Free Communication (Statement Message)

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record identification | 0 | 1 | `"4"` |
| Continuous sequence number | 2 | 4 | 4 ASCII digits -> integer |
| Detail number | 6 | 4 | 4 ASCII digits -> integer |
| Free message content | 32 | 80 | Free text (space-normalized, see §5.4) |

### 4.10 Record 8 — New Balance

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record identification | 0 | 1 | `"8"` |
| Statement sequence number | 1 | 3 | 3 ASCII digits -> integer |
| Account number & currency block | 4 | 37 | Preserved as trimmed raw string |
| New balance (sign + 15 digits) | 41 | 16 | Signed amount (see §5.1) |
| New balance date | 57 | 6 | `DDMMYY` -> `20YY-MM-DD` |

### 4.11 Record 9 — Trailer (End Summary)

| Field | Offset | Length | Rules |
| --- | --- | --- | --- |
| Record identification | 0 | 1 | `"9"` |
| Total debit movement | 22 | 15 | Unsigned amount (15 ASCII digits / 1000) |
| Total credit movement | 37 | 15 | Unsigned amount (15 ASCII digits / 1000) |

## 5. Value parsing and assembly rules

### 5.1 Amounts and signs

- Signed amounts (Records `1`, `2.1`, `8`) are 16 ASCII digits: 1 sign digit followed by 15 magnitude digits representing thousandths of the currency unit (3 implied decimal places).
- Sign digit `"1"` means negative (debit); any other digit (standard `"0"`) means positive (credit).
- Unsigned amounts (Record `9`) are 15 ASCII digits representing thousandths of the currency unit.
- Value = `magnitude * sign / 1000.0` (implementations may also offer exact integer milli-units alongside `f64` for parity with PHP's `float`).

### 5.2 Dates

- Every CODA date field is 6 ASCII digits `DDMMYY`.
- The year is always interpreted in the 21st century: `20YY-MM-DD`.
- When a statement lacks a Header record (`0`), `statement.date` defaults to `0001-01-01`. When it lacks a New Balance record (`8`), `statement.new_date` defaults to `0001-01-01`.

### 5.3 Structured communications and SEPA Direct Debit

When the communication indicator in Record `2.1` (54 chars) or Record `3.1` (74 chars) is `"1"`, the remaining 53 or 73 characters form a structured communication:
- **Type code:** first 3 characters (`0..3`).
- **Payload:** remaining 50 or 70 characters (`3..`).
- **Extracted structured message:**
  - Type `"101"` or `"102"`: first 12 characters of payload (`0..12`).
  - Type `"105"`: if payload length is at least 57 characters (i.e. in Record `3.1` where payload is 70 chars), 12 characters starting at payload offset 45 (`45..57`); otherwise empty.
  - Type `"127"` with transaction code family `"05"`: parsed as SEPA Direct Debit:
    - `settlement_date`: payload `0..6` (`DDMMYY`)
    - `direct_debit_type`: payload `6..7` as integer
    - `scheme`: payload `7..8` as integer
    - `paid_reason`: payload `8..9` as integer
    - `creditor_identification_code`: payload `9..44` (35 chars), trimmed
    - `mandate_reference`: payload `44..` (remaining chars), trimmed
  - All other structured types: extracted structured message is `""`, `sepa_direct_debit` is `None`.
- For a `Transaction`, `structured_message` is taken from Record `2.1` if non-empty; otherwise from Record `3.1` if non-empty; otherwise `""`. `sepa_direct_debit` is taken from Record `2.1` only.

### 5.4 Free-text normalization and message assembly

- **Single-line normalization:** On each free-text slice (Records `2.1` unstructured, `2.2`, `2.3`, `3.1` unstructured, `3.2`, `3.3`, `4`), collapse any run of one or more leading ASCII spaces to a single space `" "`, collapse any run of one or more trailing ASCII spaces to a single space `" "`, and if the resulting string is exactly `" "`, replace it with `""`.
- **Transaction message assembly:**
  1. Concatenate the normalized unstructured message fragments from Movement records (`2.1`, `2.2`, `2.3`) in order, with no extra separator.
  2. If that concatenation is empty:
     - Start with `client_reference` from Record `2.2` if non-empty.
     - Concatenate the normalized unstructured message fragments from Information records (`3.1`, `3.2`, `3.3`) in order.
     - If `client_reference` was non-empty, insert a single space `" "` before the information concatenation.
  3. Trim leading and trailing whitespace from the final result.
- **Statement informational message assembly:**
  - For each Record `4` in the statement, trim its normalized content; join all non-empty fragments with a single space `" "`.

### 5.5 Counterparty account parsing

From Record `2.3` offset 10 length 37 (trimmed):
- If the trimmed string contains an ASCII space, split at the **last** ASCII space: the trimmed substring before the last space is `number`, and the trimmed substring after it is `currency_code`.
- If it contains no space, `number` is the trimmed string and `currency_code` is `""`.

## 6. Statement grouping, transaction grouping, and globalization filtering

1. **Multi-statement grouping:**
   - Iterate through the parsed raw records in order.
   - Start a new statement group on the first record and whenever a Header record (`0`) is encountered.
   - All subsequent records until the next Record `0` belong to that statement.
2. **Transaction grouping within a statement:**
   - Collect all Movement (`2.1`, `2.2`, `2.3`) and Information (`3.1`, `3.2`, `3.3`) records in order.
   - Start a new transaction group when:
     - no group exists yet, OR
     - the record's continuous sequence number differs from the current group's sequence number, OR
     - the record is a collective operation (has a transaction code with operation `"07"`) and its detail number differs from the current group's detail number, OR
     - the record is a Record `2.1` with transaction code type `"5"`, `"6"`, or `"7"` (totalized detail) and its detail number differs from the current group's detail number.
3. **Globalization filtering:**
   - Drop any transaction group that has no Record `2.1`.
   - If a group's Record `2.1` has `globalization_code > 0` and either `operation == "07"` or `type` in `{"1", "2"}`, look ahead to the next group that has a Record `2.1`.
   - If that next group's Record `2.1` has `globalization_code < current.globalization_code` and either `operation == "07"` or `type` in `{"5", "6", "7"}`, drop the current (globalized summary) group so only its individual detail transactions are emitted.

## 7. Conformance fixture contract

Conformance cases live under `conformance/cases/` as synthetic CODA files (`.cod`) and a manifest `conformance/cases/manifest.json`. Running `conformance/generate.sh` invokes the pinned PHP package (`codelicious/php-coda-parser` `v2.8`) and writes deterministic JSON fixtures to `conformance/fixtures/`.

- Every CODA file in `conformance/cases/` is synthetic and hand-authored from Febelfin CODA 2.6.
- All IBANs, BBANs, BICs, company IDs, and names are provably unassignable synthetic placeholders (for example `BE00000000000097` or `BE68539007547034`-free synthetic values such as `BE00000000000000`, `TESTBEBB`, `00000000000`, `EXAMPLE CORP`, `JANE VAN PLACEHOLDER`). No real bank statements, real IBANs, or upstream sample files are used.
- Each fixture JSON records:
  - `provenance`: PHP version, package version, generator identifier.
  - `cases`: array of `{ id, file, mode, input_lines?, expect_error, php }`.
  - For `mode = "parse_file"` or `"parse_lines"`: `php` contains the serialized list of statements (`date`, `new_date`, `sequence_number`, `initial_balance`, `new_balance`, `informational_message`, `account`, `transactions`).
  - For `mode = "raw_lines"`: `php` contains the count and type list of parsed raw records, plus key fields (record type, sequence numbers, amounts, dates, structured message type/payload, trailer debit/credit totals).
  - For error cases (`expect_error = true`): `php` records `{ ok: false, error_class, error_message }`.

## 8. Provenance log

| Date | Role | Actor / Session | Notes |
| --- | --- | --- | --- |
| 2026-12-12 | Spec writer | GLM spec-writer session | Read `codelicious/php-coda-parser@v2.8` (`63036848ab2e2bf96e19a9f9e571406656a8aee2`, GPL-2.0) to author this prose specification, `design/threat-model.md`, `parity.toml`, and `conformance/` synthetic cases + PHP-generated fixtures. Wrote no Rust or Go implementation code. Deleted upstream checkout after writing the spec. |
| | Implementer | | |
