//! Exercise record fields and grouping rules beyond the PHP fixtures.

use laravel_rust_coda_core::{Communication, Error, Parser, Record};

fn movement(detail: &str, code: &str, communication: &str) -> String {
    format!("210001{detail}BANKREF000000000000010000000000000750290224{code}{communication:<54}290224001 000")
}

fn information(detail: &str, code: &str, communication: &str) -> String {
    format!(
        "310001{detail}BANKREF00000000000001{code}{communication:<74}{:15}",
        ""
    )
}

#[test]
fn any_indicator_other_than_one_is_free_text() -> Result<(), Error> {
    let line = movement("0000", "00101000", "X Café");
    let statements = Parser::default().parse_lines([line])?;
    assert_eq!(statements[0].transactions[0].message, "Café");
    assert_eq!(statements[0].transactions[0].amount.milliunits(), 750);
    assert_eq!(
        statements[0].transactions[0].valuta_date.to_string(),
        "2024-02-29"
    );
    Ok(())
}

#[test]
fn short_type_105_keeps_payload_without_reference() -> Result<(), Error> {
    let line = movement("0000", "00101000", "1105SYNTHETIC");
    let records = Parser::default().parse_raw_lines([line])?;
    let [Record::Movement(m)] = records.as_slice() else {
        panic!("one movement required");
    };
    let Communication::Structured(message) = &m.communication else {
        panic!("structured message required");
    };
    assert_eq!(message.kind, "105");
    assert_eq!(message.payload.len(), 50);
    assert!(message.payload.starts_with("SYNTHETIC"));
    assert!(message.reference.is_empty());
    Ok(())
}

#[test]
fn information_sepa_uses_its_own_family_and_stays_in_raw_view() -> Result<(), Error> {
    let debit = format!("1127290224120{:<35}MANDATE-PLACEHOLDER", "BE00ZZZ0000000000");
    let lines = [
        movement("0000", "00503000", "0"),
        information("0000", "00101000", &debit),
        information("0000", "00503000", &debit),
    ];
    let parser = Parser::default();
    let records = parser.parse_raw_lines(&lines)?;
    let [_, Record::Information(other), Record::Information(sepa)] = records.as_slice() else {
        panic!("one movement and two information records required");
    };
    let (Communication::Structured(other), Communication::Structured(sepa)) =
        (&other.communication, &sepa.communication)
    else {
        panic!("structured messages required");
    };
    assert!(other.sepa_direct_debit.is_none());
    assert_eq!(
        sepa.sepa_direct_debit
            .as_ref()
            .map(|sepa| sepa.mandate_reference.as_str()),
        Some("MANDATE-PLACEHOLDER")
    );
    let statements = parser.parse_lines(&lines)?;
    assert!(statements[0].transactions[0].sepa_direct_debit.is_none());
    Ok(())
}

#[test]
fn incoming_code_compares_detail_to_the_group_opener() -> Result<(), Error> {
    let lines = [
        movement("0000", "00107000", "0START"),
        format!("2200010001{:<118}", " CONTINUED"),
        movement("0001", "00101000", "0JOINED"),
        information("0001", "50101000", "0"),
        movement("0001", "50101000", "0DETAIL"),
        information("0002", "00107000", "0"),
        movement("0002", "00101000", "0COLLECTIVE"),
    ];
    let statements = Parser::default().parse_lines(&lines)?;
    let transactions = &statements[0].transactions;
    assert_eq!(transactions.len(), 3);
    assert_eq!(transactions[0].message, "START  CONTINUED JOINED");
    assert_eq!(transactions[1].message, "DETAIL");
    assert_eq!(transactions[2].message, "COLLECTIVE");
    Ok(())
}
