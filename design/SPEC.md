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

1. **Simple (statement-level) parser** — The primary entry point. Accepts a file path, raw Latin-1 bytes, a UTF-8 string containing newline-delimited CODA records, or a sequence of individual UTF-8 record lines, and returns an ordered list of parsed statements.
2. **Raw (record-level) parser** — Accepts the same inputs and returns the flat ordered list of typed 128-character CODA records (`0`, `1`, `2.1`, `2.2`, `2.3`, `3.1`, `3.2`, `3.3`, `4`, `8`, `9`) without grouping them into statements or filtering globalized movements.

### 2.1 Public models (simple view)

- **Statement**
  - `date`: creation date from Header record (`0`), or sentinel `0001-01-01` if absent.
  - `account`: the statement holder's `Account` (all string fields default to `""` when Record `0` or Record `1` is absent).
  - `sequence_number`: statement sequence number from Old Balance record (`1`), formatted as a string (defaults to `"0"` if absent).
  - `initial_balance`: signed opening balance from Old Balance record (`1`), in currency units (defaults to `0.0` if absent).
  - `new_balance`: signed closing balance from New Balance record (`8`), in currency units (defaults to `0.0` if absent).
  - `new_date`: closing balance date from New Balance record (`8`), or sentinel `0001-01-01` if absent.
  - `informational_message`: free communication text assembled from Free Communication records (`4`), or `""` if none.
  - `transactions`: ordered list of `Transaction` items.
- **Account** (statement holder)
  - `name`: account holder name (from Record `1`, trimmed; `""` if Record `1` is absent).
  - `bic`: account-holding bank BIC (from Record `0`, trimmed; `""` if Record `0` is absent).
  - `company_identification_number`: company identification number (from Record `0`, trimmed; `""` if Record `0` is absent).
  - `number`: account number or IBAN (from Record `1`; **trailing padding from the fixed-width slice is preserved as in the PHP oracle**, `""` if Record `1` is absent).
  - `currency_code`: ISO 4217 currency code (from Record `1`, trimmed; `""` if Record `1` is absent).
  - `country_code`: ISO 3166-1 alpha-2 country code (from Record `1`, trimmed; `"BE"` for Belgian IBAN structure `2`; `""` if Record `1` is absent).
  - `description`: account description (from Record `1`, trimmed; `""` if Record `1` is absent).
- **Transaction**
  - `account`: `CounterpartyAccount` (all fields default to `""` when Records `2.2` and `2.3` are absent).
  - `statement_sequence`: statement sequence number from Record `2.1` (integer).
  - `transaction_sequence`: continuous sequence number from Record `2.1` (integer).
  - `transaction_sequence_detail`: detail sequence number from Record `2.1` (integer).
  - `transaction_date`: entry/booking date from Record `2.1`.
  - `valuta_date`: value date from Record `2.1`.
  - `amount`: signed transaction amount in currency units (positive for credit, negative for debit).
  - `message`: assembled free-text communication (trimmed of ASCII whitespace).
  - `structured_message`: extracted structured communication string, or `""` if none.
  - `sepa_direct_debit`: optional `SepaDirectDebit` metadata when Record `2.1` carries structured communication type `127` with transaction code family `05`.
  - `transaction_code`: `TransactionCode` (`type`, `family`, `operation`, `category`).
  - `client_reference`: customer reference from Record `2.2` (trimmed), or `""` if Record `2.2` is absent.
- **CounterpartyAccount**
  - `name`: counterparty name from Record `2.3` (trimmed; `""` if Record `2.3` is absent).
  - `bic`: counterparty bank BIC from Record `2.2` (trimmed; `""` if Record `2.2` is absent).
  - `number`: counterparty account number or IBAN from Record `2.3` (trimmed; `""` if Record `2.3` is absent).
  - `currency_code`: counterparty currency code split from Record `2.3` (trimmed; `""` if Record `2.3` is absent or contains no space).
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
  - `mandate_reference`: trimmed mandate reference (remaining characters after creditor ID: up to 6 characters in Record `2.1`'s 50-character payload, or up to 26 characters in Record `3.1`'s 70-character payload).

### 2.2 Public models (raw record view)

Each raw record corresponds directly to one of the 11 Febelfin CODA 2.6 record/article types listed in §4, exposing the parsed fields of that record.

## 3. Input handling, encodings, and error rules

1. **Line splitting and empty lines:**
   - File and byte-slice input splits on `\r\n` or `\n` (ignoring trailing line terminators) and skips completely empty lines.
   - Line-array input skips empty string entries (`""`).
   - If no non-empty lines remain, parsing fails with an empty-input error.
2. **Character encoding:**
   - CODA files are historically encoded in ISO-8859-1. File-based and raw-byte parsing decodes bytes as ISO-8859-1 into UTF-8 before slicing characters.
   - String/line-array parsing accepts UTF-8 strings directly and slices by Unicode scalar value (character), not raw byte offset. In Go, invalid UTF-8 strings passed to string APIs are rejected with an encoding error.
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
   - **Calendar dates (documented divergence):** The PHP oracle passes `20YY-MM-DD` to PHP's `DateTime`, which silently rolls over impossible calendar dates (for example `310226` becomes `2026-03-03`). The Rust and Go ports **diverge** by rejecting impossible calendar dates with an invalid-value error.
   - **Globalization code:** Any 1-character field at Record `2.1` offset 124 is accepted; ASCII digits `'0'`–`'9'` parse as `0`–`9`, and a blank space `' '` (or other non-digit) parses as `0`, matching the PHP oracle.
   - **Input limits:** See `design/threat-model.md` for default byte and record-count limits enforced across all entry points.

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
- Structure `"0"` (Belgian BBAN): number `0..12` (12 chars, padding preserved), currency `13..16` (3 chars, trimmed), country `17..19` (2 chars, trimmed), `is_iban = false`.
- Structure `"1"` (Foreign account): number `0..34` (34 chars, padding preserved), currency `34..37` (3 chars, trimmed), country `""`, `is_iban = false`.
- Structure `"2"` (Belgian IBAN): number `0..31` (31 chars, padding preserved), currency `34..37` (3 chars, trimmed), country `"BE"`, `is_iban = true`.
- Structure `"3"` (Foreign IBAN): number `0..34` (34 chars, padding preserved), currency `34..37` (3 chars, trimmed), country `""`, `is_iban = true`.
- Any other structure code: number `""`, currency `""`, country `""`, `is_iban = false`.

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
| Globalization code | 124 | 1 | 1 char -> integer (`'0'`–`'9'` or blank -> `0`) |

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
- Sign digit `"1"` means negative (debit); any other ASCII digit (standard `"0"`, and matching the PHP oracle for any non-`"1"` digit such as `"2"`) means positive (credit).
- Unsigned amounts (Record `9`) are 15 ASCII digits representing thousandths of the currency unit.
- Value = `magnitude * sign / 1000.0` (implementations may also offer exact integer milli-units alongside `f64` for parity with PHP's `float`).

### 5.2 Dates

- Every CODA date field is 6 ASCII digits `DDMMYY`.
- The year is always interpreted in the 21st century: `20YY-MM-DD`.
- When a statement lacks a Header record (`0`), `statement.date` defaults to `0001-01-01`. When it lacks a New Balance record (`8`), `statement.new_date` defaults to `0001-01-01`.
- Impossible calendar dates (e.g. `310226`) are rejected with an invalid-value error (documented divergence from PHP's `DateTime` rollover).

### 5.3 Structured communications and SEPA Direct Debit

When the communication indicator in Record `2.1` (54 chars) or Record `3.1` (74 chars) is `"1"`, the remaining 53 or 73 characters form a structured communication. Any other indicator value — including `"0"`, a space `" "`, or another character such as `"2"` — is treated as unstructured free text, not an error.

For structured communications (indicator `"1"`):
- **Type code:** first 3 characters (`0..3`).
- **Payload:** remaining 50 or 70 characters (`3..`).
- **Extracted structured message:**
  - Type `"101"` or `"102"`: first 12 characters of payload (`0..12`).
  - Type `"105"`: if payload length is at least 57 characters (i.e. in Record `3.1` where payload is 70 chars), 12 characters starting at payload offset 45 (`45..57`). In Record `2.1` (where the payload is 50 chars), type `"105"` always yields `""`.
  - Type `"127"` with transaction code family `"05"`: parsed as SEPA Direct Debit (for Record `3.1`, this check uses that Record `3.1`'s own transaction code family, not the preceding Record `2.1`'s):
    - `settlement_date`: payload `0..6` (`DDMMYY`)
    - `direct_debit_type`: payload `6..7` as integer
    - `scheme`: payload `7..8` as integer
    - `paid_reason`: payload `8..9` as integer
    - `creditor_identification_code`: payload `9..44` (35 chars), trimmed
    - `mandate_reference`: payload `44..` (remaining chars in that record's payload), trimmed. Note that continuation records (`2.2`, `2.3`) are not appended to `mandate_reference`.
  - All other structured types: extracted structured message is `""`, `sepa_direct_debit` is `None`.
- For a `Transaction`, `structured_message` is taken from the first Record `2.1` in the group if non-empty; otherwise from the first Record `3.1` in the group if non-empty; otherwise `""`. `sepa_direct_debit` is taken from the first Record `2.1` only.

### 5.4 Free-text normalization and message assembly

- **Single-line normalization:** On each free-text slice (Records `2.1` unstructured, `2.2`, `2.3`, `3.1` unstructured, `3.2`, `3.3`, `4`), collapse any run of one or more leading ASCII spaces to a single space `" "`, collapse any run of one or more trailing ASCII spaces to a single space `" "`, and if the resulting string is exactly `" "`, replace it with `""`.
- **Transaction message assembly:**
  1. Concatenate the normalized unstructured message fragments from all Movement records (`2.1`, `2.2`, `2.3`) in the group in order, with no extra separator.
  2. If that concatenation is empty:
     - Start with `client_reference` from the first Record `2.2` in the group if non-empty.
     - Concatenate the normalized unstructured message fragments from all Information records (`3.1`, `3.2`, `3.3`) in the group in order.
     - If `client_reference` was non-empty, insert a single space `" "` before the information concatenation.
  3. Trim leading and trailing ASCII whitespace (`' '`, `'\t'`, `'\n'`, `'\r'`, `'\0'`, `'\x0B'`) from the final result.
- **Statement informational message assembly:**
  - For each Record `4` in the statement, trim its normalized content; join all non-empty fragments with a single space `" "`.

### 5.5 Counterparty account parsing and duplicate record precedence

- From the first Record `2.3` in a transaction group (offset 10 length 37, trimmed):
  - If the trimmed string contains an ASCII space, split at the **last** ASCII space: the trimmed substring before the last space is `number`, and the trimmed substring after it is `currency_code`.
  - If it contains no space, `number` is the trimmed string and `currency_code` is `""`.
- When a statement or transaction group contains multiple records of the same scalar-bearing type (e.g. repeated `0`, `1`, `8`, `2.1`, `2.2`, `2.3`, or `3.1`), the **first** record of that type supplies the scalar fields, while all `2.1`–`2.3`, `3.1`–`3.3`, and `4` records contribute to message concatenation in order.

## 6. Statement grouping, transaction grouping, and globalization filtering

1. **Multi-statement grouping:**
   - Iterate through the parsed raw records in order.
   - Start a new statement group on the first record and whenever a Header record (`0`) is encountered.
   - All subsequent records until the next Record `0` belong to that statement. Sequence numbers may reset or repeat across separate statements.
2. **Transaction grouping within a statement:**
   - Collect all Movement (`2.1`, `2.2`, `2.3`) and Information (`3.1`, `3.2`, `3.3`) records in order.
   - Records with the same continuous sequence number stay in the same transaction group, **except** that a new group is also started when the incoming record's detail number differs from the group's **opening** detail number AND the incoming record is either:
     - a collective operation (Record `2.1` or Record `3.1` carrying transaction code operation `"07"`), or
     - a totalized detail movement (Record `2.1` carrying transaction code type `"5"`, `"6"`, or `"7"`).
   - Continuation records (`2.2`, `2.3`, `3.2`, `3.3`) never start a new group on a detail-number change.
   - Example: sequence `0001` detail `0000` (Record `2.1` type `1`, summary) followed by sequence `0001` detail `0001` (Record `2.1` type `5`, detail) and sequence `0001` detail `0002` (Record `2.1` type `5`, detail) produces three separate groups.
3. **Globalization filtering:**
   - Any transaction group without a Record `2.1` is dropped.
   - A summary movement (a group whose first Record `2.1` has globalization code `> 0` and either operation `"07"` or transaction code type `"1"` or `"2"`) is dropped whenever the **next** group that contains a Record `2.1` has a strictly smaller globalization code and either operation `"07"` or transaction code type `"5"`, `"6"`, or `"7"`.
   - Note that this lookahead inspects the next group with a Record `2.1` even if that next group has a different continuous sequence number (matching the PHP oracle). If no such following detail group exists, the summary movement is kept.

## 7. Conformance fixture contract

Conformance cases live under `conformance/cases/`:
- `conformance/cases/coda/*.cod` — Hand-authored synthetic 128-character CODA files.
- `conformance/cases/statements.json`, `raw_lines.json`, `errors.json` — Case manifests.

Running `conformance/generate.sh` invokes the pinned PHP package (`codelicious/php-coda-parser` `v2.8`) and writes deterministic JSON fixtures to `conformance/fixtures/statements.json`, `raw_lines.json`, and `errors.json`.

- All IBANs, BBANs, BICs, company IDs, and names are provably unassignable synthetic placeholders (for example `BE00000000000000` with invalid ISO 13616 check digits `00`, `TESTBEBB`, `00000000000`, `EXAMPLE CORP`, `JANE VAN PLACEHOLDER`). No real bank statements, real IBANs, or upstream sample files are used.
- Each fixture file has top-level keys:
  - `generated_by`: `{ generator, php, packages }`.
  - `group`: manifest basename (`"statements"`, `"raw_lines"`, or `"errors"`).
  - `cases`: array of `{ id, out }`.
- In `out`:
  - Success for `parse_file` / `parse_lines`: `{ ok: true, statements: [...] }`.
  - Success for `raw_parse_file` / `raw_parse_lines`: `{ ok: true, lines: [...] }`. Each line object carries integer `type` (`0` = Record 0, `10` = Record 1, `21` = 2.1, `22` = 2.2, `23` = 2.3, `31` = 3.1, `32` = 3.2, `33` = 3.3, `40` = Record 4, `80` = Record 8, `90` = Record 9) plus that record's fields (`message`, `structured_type`, and `structured_message` are `null` when the opposite communication mode is active).
  - Error: `{ ok: false, error_class, error_message }`.

## 8. Provenance log

| Date | Role | Actor / Session | Notes |
| --- | --- | --- | --- |
| 2026-12-12 | Spec writer | GLM spec-writer session | Read `codelicious/php-coda-parser@v2.8` (`63036848ab2e2bf96e19a9f9e571406656a8aee2`, GPL-2.0) to author this prose specification, `design/threat-model.md`, `parity.toml`, and `conformance/` synthetic cases + PHP-generated fixtures. Wrote no Rust or Go implementation code. Deleted upstream checkout after writing the spec. |
| 2026-12-12 | Spec reviewer | Codex `gpt-6.2-sol` (`high`) | Read-only review of spec completeness, PHP oracle parity, independent-implementation hygiene, threat model, and fixture contract. Findings folded into `design/SPEC.md`, `design/threat-model.md`, `kit.toml`, `parity.toml`, and `conformance/`. |
| 2026-12-12 | Implementer | Codex implementation session | Implemented from this specification, the synthetic fixtures and public references. Did not read the upstream source or tests. |
| 2026-12-12 | Spec writer (Q&A) | OSS Orchestrator | Answered four implementer questions in prose after reading the upstream source; wrote no implementation code. |
| 2026-12-12 | Spec writer (Q&A fixtures) | GLM spec-writer session | Added 4 synthetic conformance cases and PHP-generated fixtures for the four Q&A clarifications and updated §5.3 and §6 prose. Wrote no implementation code. |
