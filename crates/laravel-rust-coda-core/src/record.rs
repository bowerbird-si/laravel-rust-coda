use crate::{
    Amount, ClosingBalance, Date, Error, Header, Information, MessageFragment, Movement,
    MovementContinuation, MovementCounterparty, OpeningBalance, SepaDirectDebit, Trailer,
};

/// An identified 128-character record. PHP: the raw parser's record list elements.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Record {
    /// Record 0, file identification.
    Header(Header),
    /// Record 1, opening balance.
    OpeningBalance(OpeningBalance),
    /// Record 2.1, primary movement.
    Movement(Movement),
    /// Record 2.2, movement continuation.
    MovementContinuation(MovementContinuation),
    /// Record 2.3, movement counterparty.
    MovementCounterparty(MovementCounterparty),
    /// Record 3.1, information.
    Information(Information),
    /// Record 3.2, first information continuation.
    InformationContinuation(MessageFragment),
    /// Record 3.3, second information continuation.
    InformationEnd(MessageFragment),
    /// Record 4, statement-level communication.
    FreeCommunication(MessageFragment),
    /// Record 8, closing balance.
    ClosingBalance(ClosingBalance),
    /// Record 9, trailer totals.
    Trailer(Trailer),
}

/// Continuous and detail sequence numbers. PHP: sequence and detail fields.
#[derive(Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Sequence {
    /// Continuous sequence.
    pub number: u16,
    /// Detail within the continuous sequence.
    pub detail: u16,
}

/// The four parts of a CODA transaction code, including leading zeroes. PHP: transaction code.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TransactionCode {
    /// One-digit type.
    pub kind: char,
    /// Two-digit family.
    pub family: String,
    /// Two-digit operation.
    pub operation: String,
    /// Three-digit category.
    pub category: String,
}

impl TransactionCode {
    pub(crate) fn collective(&self) -> bool {
        self.operation == "07"
    }

    pub(crate) fn detail(&self) -> bool {
        matches!(self.kind, '5' | '6' | '7')
    }
}

/// Communication on a primary movement or information record. PHP: free or structured message.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Communication {
    /// A fragment with normalized edge spaces.
    Free(String),
    /// A structured payload with any recognized metadata.
    Structured(StructuredCommunication),
}

/// Structured communication on record 2.1 or 3.1. PHP: structured communication.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct StructuredCommunication {
    /// Three-character structured communication type.
    pub kind: String,
    /// Full fixed-width payload, excluding the type.
    pub payload: String,
    /// Recognized reference for types 101, 102 and 105.
    pub reference: String,
    /// Parsed type 127 metadata for transaction family 05.
    pub sepa_direct_debit: Option<SepaDirectDebit>,
}

redacted_debug!(
    Record,
    Sequence,
    TransactionCode,
    Communication,
    StructuredCommunication
);

/// PHP's default trim set includes NUL and vertical tab, but excludes form feed.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
}

fn fragment(text: &str) -> String {
    let middle = text.trim_matches(' ');
    if middle.is_empty() {
        return String::new();
    }
    let mut result = String::new();
    if text.starts_with(' ') {
        result.push(' ');
    }
    result.push_str(middle);
    if text.ends_with(' ') {
        result.push(' ');
    }
    result
}

struct Fields<'a> {
    text: &'a str,
    offsets: [usize; 129],
    line: usize,
}

impl<'a> Fields<'a> {
    fn new(text: &'a str, line: usize) -> Result<Self, Error> {
        let mut offsets = [text.len(); 129];
        let mut chars = text.char_indices();
        for offset in &mut offsets[..128] {
            *offset = chars.next().ok_or(Error::InvalidLineLength { line })?.0;
        }
        if chars.next().is_some() {
            return Err(Error::InvalidLineLength { line });
        }
        Ok(Self { text, offsets, line })
    }

    fn slice(&self, start: usize, len: usize) -> &'a str {
        &self.text[self.offsets[start]..self.offsets[start + len]]
    }

    fn character(&self, start: usize) -> char {
        self.slice(start, 1).chars().next().unwrap_or_default()
    }

    fn clean(&self, start: usize, len: usize) -> String {
        trim(self.slice(start, len)).to_owned()
    }

    fn numeric(&self, start: usize, len: usize, field: &'static str) -> Result<&'a str, Error> {
        let digits = self.slice(start, len);
        if digits.bytes().all(|byte| byte.is_ascii_digit()) {
            Ok(digits)
        } else {
            Err(Error::InvalidField {
                line: self.line,
                field,
            })
        }
    }

    fn number<T: std::str::FromStr>(
        &self,
        start: usize,
        len: usize,
        field: &'static str,
    ) -> Result<T, Error> {
        self.numeric(start, len, field)?
            .parse()
            .map_err(|_| Error::InvalidField {
                line: self.line,
                field,
            })
    }

    fn date(&self, start: usize, field: &'static str) -> Result<Date, Error> {
        let day = self.number(start, 2, field)?;
        let month = self.number(start + 2, 2, field)?;
        let year: i32 = self.number(start + 4, 2, field)?;
        chrono::NaiveDate::from_ymd_opt(2000 + year, month, day)
            .map(Date)
            .ok_or(Error::InvalidDate {
                line: self.line,
                field,
            })
    }

    fn amount(&self, start: usize, signed: bool, field: &'static str) -> Result<Amount, Error> {
        let magnitude: i64 = self.number(start + usize::from(signed), 15, field)?;
        let debit = signed && self.number::<u8>(start, 1, field)? == 1;
        Ok(Amount(if debit { -magnitude } else { magnitude }))
    }

    fn sequence(&self) -> Result<Sequence, Error> {
        Ok(Sequence {
            number: self.number(2, 4, "continuous sequence")?,
            detail: self.number(6, 4, "detail sequence")?,
        })
    }

    fn code(&self, start: usize) -> Result<TransactionCode, Error> {
        self.numeric(start, 8, "transaction code")?;
        Ok(TransactionCode {
            kind: self.character(start),
            family: self.slice(start + 1, 2).into(),
            operation: self.slice(start + 3, 2).into(),
            category: self.slice(start + 5, 3).into(),
        })
    }

    fn communication(
        &self,
        start: usize,
        len: usize,
        code: &TransactionCode,
    ) -> Result<Communication, Error> {
        if self.character(start) != '1' {
            return Ok(Communication::Free(fragment(self.slice(start + 1, len - 1))));
        }
        let kind = self.slice(start + 1, 3);
        let payload = start + 4;
        let payload_len = len - 4;
        let reference = match kind {
            "101" | "102" => self.slice(payload, 12),
            "105" if payload_len >= 57 => self.slice(payload + 45, 12),
            _ => "",
        };
        let sepa_direct_debit = if kind == "127" && code.family == "05" {
            Some(SepaDirectDebit {
                settlement_date: self.date(payload, "settlement date")?,
                direct_debit_type: self.number(payload + 6, 1, "direct debit type")?,
                scheme: self.number(payload + 7, 1, "direct debit scheme")?,
                paid_reason: self.number(payload + 8, 1, "direct debit reason")?,
                creditor_identification_code: self.clean(payload + 9, 35),
                mandate_reference: self.clean(payload + 44, payload_len - 44),
            })
        } else {
            None
        };
        Ok(Communication::Structured(StructuredCommunication {
            kind: kind.into(),
            payload: self.slice(payload, payload_len).into(),
            reference: reference.into(),
            sepa_direct_debit,
        }))
    }

    fn header(&self) -> Result<Header, Error> {
        Ok(Header {
            creation_date: self.date(5, "creation date")?,
            bank_id: self.clean(11, 3),
            application_code: self.clean(14, 2),
            is_duplicate: self.character(16) == 'D',
            file_reference: self.clean(24, 10),
            account_name: self.clean(34, 26),
            bic: self.clean(60, 11),
            company_id: self.clean(71, 11),
            external_application_code: self.clean(83, 5),
            transaction_reference: self.clean(88, 16),
            related_reference: self.clean(104, 16),
            version: self.character(127),
        })
    }

    fn opening_balance(&self) -> Result<OpeningBalance, Error> {
        let structure = self.character(1);
        let (account_number, currency, country) = match structure {
            '0' => (self.slice(5, 12), self.clean(18, 3), self.clean(22, 2)),
            '1' | '3' => (self.slice(5, 34), self.clean(39, 3), String::new()),
            '2' => (self.slice(5, 31), self.clean(39, 3), "BE".into()),
            _ => ("", String::new(), String::new()),
        };
        Ok(OpeningBalance {
            structure,
            statement_sequence: self.number(2, 3, "statement sequence")?,
            account_number: account_number.into(),
            currency,
            country,
            is_iban: matches!(structure, '2' | '3'),
            amount: self.amount(42, true, "opening balance")?,
            date: self.date(58, "opening balance date")?,
            holder: self.clean(64, 26),
            description: self.clean(90, 35),
            paper_sequence: self.number(125, 3, "paper statement sequence")?,
        })
    }

    fn movement(&self) -> Result<Movement, Error> {
        let code = self.code(53)?;
        Ok(Movement {
            sequence: self.sequence()?,
            bank_reference: self.clean(10, 21),
            amount: self.amount(31, true, "movement amount")?,
            value_date: self.date(47, "value date")?,
            communication: self.communication(61, 54, &code)?,
            code,
            booking_date: self.date(115, "booking date")?,
            statement_sequence: self.number(121, 3, "statement sequence")?,
            globalization: self.character(124).to_digit(10).unwrap_or_default() as u8,
        })
    }

    fn movement_continuation(&self) -> Result<MovementContinuation, Error> {
        Ok(MovementContinuation {
            sequence: self.sequence()?,
            message: fragment(self.slice(10, 53)),
            client_reference: self.clean(63, 35),
            bic: self.clean(98, 11),
            return_type: self.character(112),
            return_reason: self.clean(113, 4),
            category_purpose: self.clean(117, 4),
            purpose: self.clean(121, 4),
        })
    }

    fn movement_counterparty(&self) -> Result<MovementCounterparty, Error> {
        Ok(MovementCounterparty {
            sequence: self.sequence()?,
            account_and_currency: self.clean(10, 37),
            name: self.clean(47, 35),
            message: fragment(self.slice(82, 43)),
        })
    }

    fn information(&self) -> Result<Information, Error> {
        let code = self.code(31)?;
        Ok(Information {
            sequence: self.sequence()?,
            bank_reference: self.clean(10, 21),
            communication: self.communication(39, 74, &code)?,
            code,
        })
    }

    fn message_fragment(&self, start: usize, len: usize) -> Result<MessageFragment, Error> {
        Ok(MessageFragment {
            sequence: self.sequence()?,
            text: fragment(self.slice(start, len)),
        })
    }

    fn closing_balance(&self) -> Result<ClosingBalance, Error> {
        Ok(ClosingBalance {
            statement_sequence: self.number(1, 3, "statement sequence")?,
            account_and_currency: self.clean(4, 37),
            amount: self.amount(41, true, "closing balance")?,
            date: self.date(57, "closing balance date")?,
        })
    }

    fn trailer(&self) -> Result<Trailer, Error> {
        Ok(Trailer {
            debit: self.amount(22, false, "total debit")?,
            credit: self.amount(37, false, "total credit")?,
        })
    }
}

pub(crate) fn parse(text: &str, line: usize) -> Result<Record, Error> {
    let fields = Fields::new(text, line)?;
    match fields.character(0) {
        '0' => fields.header().map(Record::Header),
        '1' => fields.opening_balance().map(Record::OpeningBalance),
        '2' => match fields.character(1) {
            '1' => fields.movement().map(Record::Movement),
            '2' => fields.movement_continuation().map(Record::MovementContinuation),
            '3' => fields.movement_counterparty().map(Record::MovementCounterparty),
            _ => Err(Error::UnknownRecordType { line }),
        },
        '3' => match fields.character(1) {
            '1' => fields.information().map(Record::Information),
            '2' => fields
                .message_fragment(10, 105)
                .map(Record::InformationContinuation),
            '3' => fields.message_fragment(10, 90).map(Record::InformationEnd),
            _ => Err(Error::UnknownRecordType { line }),
        },
        '4' => fields.message_fragment(32, 80).map(Record::FreeCommunication),
        '8' => fields.closing_balance().map(Record::ClosingBalance),
        '9' => fields.trailer().map(Record::Trailer),
        _ => Err(Error::UnknownRecordType { line }),
    }
}
