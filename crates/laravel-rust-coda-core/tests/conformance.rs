//! Compare both views with the committed, synthetic PHP oracle fixtures.

use std::{error::Error as StdError, path::Path};

use laravel_rust_coda_core::{Communication, Error, Parser, Record, SepaDirectDebit, Statement};
use serde_json::{Value, json};

const CASES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/cases/");
const MANIFESTS: [(&str, &str); 4] = [
    (
        include_str!("../../../conformance/cases/statements.json"),
        include_str!("../../../conformance/fixtures/statements.json"),
    ),
    (
        include_str!("../../../conformance/cases/raw_lines.json"),
        include_str!("../../../conformance/fixtures/raw_lines.json"),
    ),
    (
        include_str!("../../../conformance/cases/errors.json"),
        include_str!("../../../conformance/fixtures/errors.json"),
    ),
    (
        include_str!("../../../conformance/cases/qa_edge_cases.json"),
        include_str!("../../../conformance/fixtures/qa_edge_cases.json"),
    ),
];

fn sepa_json(debit: SepaDirectDebit) -> Value {
    json!({
        "settlement_date": debit.settlement_date.to_string(),
        "type": debit.direct_debit_type, "scheme": debit.scheme, "paid_reason": debit.paid_reason,
        "creditor_identification_code": debit.creditor_identification_code,
        "mandate_reference": debit.mandate_reference
    })
}

fn statement_json(statement: Statement) -> Value {
    let account = statement.account;
    let transactions: Vec<_> = statement
        .transactions
        .into_iter()
        .map(|t| {
            json!({
                "account": {
                    "name": t.account.name, "bic": t.account.bic, "number": t.account.number,
                    "currency_code": t.account.currency_code
                },
                "statement_sequence": t.statement_sequence,
                "transaction_sequence": t.transaction_sequence,
                "transaction_sequence_detail": t.transaction_sequence_detail,
                "transaction_date": t.transaction_date.to_string(),
                "valuta_date": t.valuta_date.to_string(),
                "amount": t.amount.units(),
                "message": t.message,
                "structured_message": t.structured_message,
                "client_reference": t.client_reference,
                "transaction_code": {
                    "type": t.transaction_code.kind, "family": t.transaction_code.family,
                    "operation": t.transaction_code.operation, "category": t.transaction_code.category
                },
                "sepa_direct_debit": t.sepa_direct_debit.map(sepa_json)
            })
        })
        .collect();
    json!({
        "date": statement.date.to_string(), "new_date": statement.new_date.to_string(),
        "sequence_number": statement.sequence_number, "initial_balance": statement.initial_balance.units(),
        "new_balance": statement.new_balance.units(), "informational_message": statement.informational_message,
        "account": {
            "name": account.name, "bic": account.bic, "company_identification_number": account.company_identification_number,
            "number": account.number, "currency_code": account.currency_code, "country_code": account.country_code,
            "description": account.description
        },
        "transactions": transactions
    })
}

fn communication_json(c: Communication) -> (Option<String>, Option<String>, Option<String>) {
    match c {
        Communication::Free(message) => (Some(message), None, None),
        Communication::Structured(message) => (None, Some(message.kind), Some(message.reference)),
        _ => unreachable!("fixture test needs to handle the new communication variant"),
    }
}

fn record_json(record: Record) -> Value {
    match record {
        Record::Header(h) => json!({
            "type": 0, "creation_date": h.creation_date.to_string(), "bank_id": h.bank_id,
            "is_duplicate": h.is_duplicate, "application_code": h.application_code, "file_reference": h.file_reference,
            "account_name": h.account_name, "account_bic": h.bic, "company_id": h.company_id,
            "external_app_code": h.external_application_code, "transaction_reference": h.transaction_reference,
            "related_reference": h.related_reference, "version_code": h.version
        }),
        Record::OpeningBalance(o) => json!({
            "type": 10, "paper_statement_seq": o.paper_sequence, "statement_seq": o.statement_sequence,
            "account_type": o.structure, "is_iban": o.is_iban, "account_number": o.account_number,
            "currency": o.currency, "country": o.country, "account_name": o.holder, "account_description": o.description,
            "balance": o.amount.units(), "date": o.date.to_string()
        }),
        Record::Movement(m) => {
            let (message, kind, reference) = communication_json(m.communication);
            json!({
                "type": 21, "seq": m.sequence.number, "detail": m.sequence.detail, "bank_reference": m.bank_reference,
                "amount": m.amount.units(), "valuta_date": m.value_date.to_string(), "transaction_date": m.booking_date.to_string(),
                "statement_seq": m.statement_sequence, "globalization_code": m.globalization,
                "message": message, "structured_type": kind, "structured_message": reference
            })
        }
        Record::MovementContinuation(m) => json!({
            "type": 22, "seq": m.sequence.number, "detail": m.sequence.detail, "message": m.message,
            "client_reference": m.client_reference, "other_bic": m.bic, "category_purpose": m.category_purpose,
            "purpose": m.purpose, "iso_reason_return_code": m.return_reason
        }),
        Record::MovementCounterparty(m) => json!({
            "type": 23, "seq": m.sequence.number, "detail": m.sequence.detail,
            "other_account_full": m.account_and_currency, "other_name": m.name, "message": m.message
        }),
        Record::Information(i) => {
            let debit = match &i.communication {
                Communication::Structured(message) => message.sepa_direct_debit.clone(),
                _ => None,
            };
            let (message, kind, reference) = communication_json(i.communication);
            let mut projected = json!({
                "type": 31, "seq": i.sequence.number, "detail": i.sequence.detail, "bank_reference": i.bank_reference,
                "message": message, "structured_type": kind, "structured_message": reference
            });
            if let Some(debit) = debit {
                projected["sepa_direct_debit"] = sepa_json(debit);
            }
            projected
        }
        Record::InformationContinuation(f) => json!({
            "type": 32, "seq": f.sequence.number, "detail": f.sequence.detail, "message": f.text
        }),
        Record::InformationEnd(f) => json!({
            "type": 33, "seq": f.sequence.number, "detail": f.sequence.detail, "message": f.text
        }),
        Record::FreeCommunication(f) => json!({
            "type": 40, "seq": f.sequence.number, "detail": f.sequence.detail, "content": f.text
        }),
        Record::ClosingBalance(c) => json!({
            "type": 80, "statement_seq": c.statement_sequence, "account_full": c.account_and_currency,
            "balance": c.amount.units(), "date": c.date.to_string()
        }),
        Record::Trailer(t) => json!({
            "type": 90, "debet_amount": t.debit.units(), "credit_amount": t.credit.units()
        }),
        _ => unreachable!("fixture test needs to handle the new record variant"),
    }
}

// PHP's JSON encoder emits integral floats as integers. Canonicalize those
// numbers in our projection so equality still compares every field exactly.
fn normalize(value: &mut Value) {
    match value {
        Value::Array(values) => values.iter_mut().for_each(normalize),
        Value::Object(object) => object.values_mut().for_each(normalize),
        Value::Number(number) if number.is_f64() => {
            if let Some(float) = number.as_f64()
                && float.fract() == 0.0
                && float.abs() < 1e15
            {
                *number = (float as i64).into();
            }
        }
        _ => {}
    }
}

fn compare(group: usize, id: &str) -> Result<(), Box<dyn StdError>> {
    let (manifest, expected) = MANIFESTS[group];
    let manifest: Value = serde_json::from_str(manifest)?;
    let expected: Value = serde_json::from_str(expected)?;
    let find = |doc: Value| {
        doc["cases"]
            .as_array()
            .and_then(|cases| cases.iter().find(|case| case["id"] == id))
            .cloned()
            .ok_or_else(|| format!("missing fixture {id}"))
    };
    let case = find(manifest)?;
    let expected = find(expected)?["out"].clone();
    let path = Path::new(CASES).join(case["file"].as_str().unwrap_or_default());
    let lines: Vec<&str> = case["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|line| line.as_str().ok_or("non-string fixture line"))
        .collect::<Result<_, _>>()?;
    let parser = Parser::default();
    let statements = |result: Vec<Statement>| json!({"ok": true, "statements": result.into_iter().map(statement_json).collect::<Vec<_>>()});
    let raw = |result: Vec<Record>| json!({"ok": true, "lines": result.into_iter().map(record_json).collect::<Vec<_>>()});
    let actual = match case["fn"].as_str() {
        Some("parse_file") => parser.parse_file(path).map(statements),
        Some("raw_parse_file") => parser.parse_raw_file(path).map(raw),
        Some("parse_lines") => parser.parse_lines(lines).map(statements),
        Some("raw_parse_lines") => parser.parse_raw_lines(lines).map(raw),
        _ => return Err(format!("unknown fixture entry point in {id}").into()),
    };
    let error = match id {
        "edge-rollover-date-php" => {
            assert_eq!(expected["statements"][0]["date"], "2026-03-03");
            Error::InvalidDate {
                line: 1,
                field: "creation date",
            }
        }
        "error-empty-lines" | "error-only-blank-lines" | "error-raw-empty-lines" => {
            assert_eq!(expected["error_message"], "No data given");
            Error::EmptyInput
        }
        "error-line-too-short" | "error-line-too-long" => {
            assert_eq!(expected["error_message"], "Could not parse");
            Error::InvalidLineLength { line: 1 }
        }
        "error-unknown-record-type" | "error-raw-unknown-record" => {
            assert_eq!(expected["error_message"], "Could not parse");
            Error::UnknownRecordType { line: 1 }
        }
        "error-non-digit-date" | "error-non-digit-amount" | "error-non-digit-txcode" => {
            assert!(
                expected["error_class"]
                    .as_str()
                    .is_some_and(|class| class.ends_with("InvalidValueException"))
            );
            let field = match id {
                "error-non-digit-date" => "creation date",
                "error-non-digit-amount" => "opening balance",
                _ => "transaction code",
            };
            Error::InvalidField { line: 1, field }
        }
        _ => {
            let mut actual = actual?;
            normalize(&mut actual);
            assert_eq!(actual, expected, "{id}");
            return Ok(());
        }
    };
    assert_eq!(actual, Err(error), "{id}");
    Ok(())
}

fn compare_inventory(group: usize, ids: &[&str]) -> Result<(), Box<dyn StdError>> {
    let (manifest, fixtures) = MANIFESTS[group];
    for input in [manifest, fixtures] {
        let doc: Value = serde_json::from_str(input)?;
        let cases = doc["cases"].as_array().ok_or("missing cases")?;
        assert_eq!(cases.len(), ids.len());
        for &id in ids {
            assert_eq!(cases.iter().filter(|case| case["id"] == id).count(), 1, "{id}");
        }
    }
    Ok(())
}

#[test]
fn statements_fixture_inventory() -> Result<(), Box<dyn StdError>> {
    compare_inventory(
        0,
        &[
            "basic-single-statement",
            "account-structures-multi-statement",
            "structured-messages-and-sepa",
            "info-fallback-and-messages",
            "globalization-and-collective",
            "latin1-file-encoding",
            "missing-optional-records",
            "parse-lines-utf8-skips-empty",
            "multi-statement-with-movements",
            "edge-sign-and-blank-glob",
            "edge-rollover-date-php",
            "edge-globalization-cross-sequence",
        ],
    )
}

#[test]
fn basic_single_statement() -> Result<(), Box<dyn StdError>> {
    compare(0, "basic-single-statement")
}

#[test]
fn account_structures_multi_statement() -> Result<(), Box<dyn StdError>> {
    compare(0, "account-structures-multi-statement")
}

#[test]
fn structured_messages_and_sepa() -> Result<(), Box<dyn StdError>> {
    compare(0, "structured-messages-and-sepa")
}

#[test]
fn info_fallback_and_messages() -> Result<(), Box<dyn StdError>> {
    compare(0, "info-fallback-and-messages")
}

#[test]
fn globalization_and_collective() -> Result<(), Box<dyn StdError>> {
    compare(0, "globalization-and-collective")
}

#[test]
fn latin1_file_encoding() -> Result<(), Box<dyn StdError>> {
    compare(0, "latin1-file-encoding")
}

#[test]
fn missing_optional_records() -> Result<(), Box<dyn StdError>> {
    compare(0, "missing-optional-records")
}

#[test]
fn parse_lines_utf8_skips_empty() -> Result<(), Box<dyn StdError>> {
    compare(0, "parse-lines-utf8-skips-empty")
}

#[test]
fn multi_statement_with_movements() -> Result<(), Box<dyn StdError>> {
    compare(0, "multi-statement-with-movements")
}

#[test]
fn edge_sign_and_blank_glob() -> Result<(), Box<dyn StdError>> {
    compare(0, "edge-sign-and-blank-glob")
}

#[test]
fn edge_rollover_date_php() -> Result<(), Box<dyn StdError>> {
    compare(0, "edge-rollover-date-php")
}

#[test]
fn edge_globalization_cross_sequence() -> Result<(), Box<dyn StdError>> {
    compare(0, "edge-globalization-cross-sequence")
}

#[test]
fn raw_lines_fixture_inventory() -> Result<(), Box<dyn StdError>> {
    compare_inventory(
        1,
        &[
            "raw-basic-single-statement",
            "raw-structured-messages",
            "raw-info-fallback",
            "raw-parse-lines-basic",
        ],
    )
}

#[test]
fn raw_basic_single_statement() -> Result<(), Box<dyn StdError>> {
    compare(1, "raw-basic-single-statement")
}

#[test]
fn raw_structured_messages() -> Result<(), Box<dyn StdError>> {
    compare(1, "raw-structured-messages")
}

#[test]
fn raw_info_fallback() -> Result<(), Box<dyn StdError>> {
    compare(1, "raw-info-fallback")
}

#[test]
fn raw_parse_lines_basic() -> Result<(), Box<dyn StdError>> {
    compare(1, "raw-parse-lines-basic")
}

#[test]
fn errors_fixture_inventory() -> Result<(), Box<dyn StdError>> {
    compare_inventory(
        2,
        &[
            "error-empty-lines",
            "error-only-blank-lines",
            "error-line-too-short",
            "error-line-too-long",
            "error-unknown-record-type",
            "error-non-digit-date",
            "error-non-digit-amount",
            "error-non-digit-txcode",
            "error-raw-empty-lines",
            "error-raw-unknown-record",
        ],
    )
}

#[test]
fn error_empty_lines() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-empty-lines")
}

#[test]
fn error_only_blank_lines() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-only-blank-lines")
}

#[test]
fn error_line_too_short() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-line-too-short")
}

#[test]
fn error_line_too_long() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-line-too-long")
}

#[test]
fn error_unknown_record_type() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-unknown-record-type")
}

#[test]
fn error_non_digit_date() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-non-digit-date")
}

#[test]
fn error_non_digit_amount() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-non-digit-amount")
}

#[test]
fn error_non_digit_txcode() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-non-digit-txcode")
}

#[test]
fn error_raw_empty_lines() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-raw-empty-lines")
}

#[test]
fn error_raw_unknown_record() -> Result<(), Box<dyn StdError>> {
    compare(2, "error-raw-unknown-record")
}

#[test]
fn qa_fixture_inventory() -> Result<(), Box<dyn StdError>> {
    compare_inventory(
        3,
        &[
            "edge-non-binary-comm-indicator",
            "edge-detail-change-grouping",
            "raw-info-31-sepa-family",
            "edge-type-105-in-21",
        ],
    )
}

#[test]
fn edge_non_binary_comm_indicator() -> Result<(), Box<dyn StdError>> {
    compare(3, "edge-non-binary-comm-indicator")
}

#[test]
fn edge_detail_change_grouping() -> Result<(), Box<dyn StdError>> {
    compare(3, "edge-detail-change-grouping")
}

#[test]
fn raw_info_31_sepa_family() -> Result<(), Box<dyn StdError>> {
    compare(3, "raw-info-31-sepa-family")
}

#[test]
fn edge_type_105_in_21() -> Result<(), Box<dyn StdError>> {
    compare(3, "edge-type-105-in-21")
}
