use crate::{Amount, Communication, Date, Sequence, TransactionCode};

/// A statement assembled from records between two headers. PHP: simple parser statement.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Statement {
    /// Creation date, or year 1 when the header is absent.
    pub date: Date,
    /// Statement holder.
    pub account: Account,
    /// Statement sequence in decimal, without leading zeroes.
    pub sequence_number: String,
    /// Opening balance.
    pub initial_balance: Amount,
    /// Closing balance.
    pub new_balance: Amount,
    /// Closing date, or year 1 when the closing balance is absent.
    pub new_date: Date,
    /// Joined record 4 messages.
    pub informational_message: String,
    /// Movements in statement order.
    pub transactions: Vec<Transaction>,
}

/// The statement holder. PHP: simple statement account.
#[derive(Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Account {
    /// Holder name from the opening balance.
    pub name: String,
    /// Bank BIC from the header.
    pub bic: String,
    /// Company identifier from the header.
    pub company_identification_number: String,
    /// Account number, including fixed-width padding.
    pub number: String,
    /// Account currency.
    pub currency_code: String,
    /// Account country.
    pub country_code: String,
    /// Account description.
    pub description: String,
}

/// One assembled movement. PHP: simple statement transaction.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Transaction {
    /// Counterparty details.
    pub account: CounterpartyAccount,
    /// Statement sequence from the primary movement.
    pub statement_sequence: u16,
    /// Continuous transaction sequence.
    pub transaction_sequence: u16,
    /// Transaction detail sequence.
    pub transaction_sequence_detail: u16,
    /// Booking date.
    pub transaction_date: Date,
    /// Value date.
    pub valuta_date: Date,
    /// Signed amount.
    pub amount: Amount,
    /// Assembled free text, including fallback when needed.
    pub message: String,
    /// Recognized structured reference, or an empty string.
    pub structured_message: String,
    /// SEPA direct debit details from the primary movement.
    pub sepa_direct_debit: Option<SepaDirectDebit>,
    /// Primary movement code.
    pub transaction_code: TransactionCode,
    /// Customer reference from the first movement continuation.
    pub client_reference: String,
}

/// The other party in a movement. PHP: simple transaction account.
#[derive(Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CounterpartyAccount {
    /// Counterparty name.
    pub name: String,
    /// Counterparty BIC.
    pub bic: String,
    /// Counterparty account number with padding removed.
    pub number: String,
    /// Counterparty currency.
    pub currency_code: String,
}

/// Structured type 127 for family 05. PHP: SEPA direct debit details.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SepaDirectDebit {
    /// Settlement date.
    pub settlement_date: Date,
    /// One-digit direct debit type.
    pub direct_debit_type: u8,
    /// One-digit scheme.
    pub scheme: u8,
    /// One-digit paid or reason code.
    pub paid_reason: u8,
    /// Creditor identifier.
    pub creditor_identification_code: String,
    /// Mandate reference from the originating record.
    pub mandate_reference: String,
}

/// Record 0. PHP: identification record.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Header {
    /// Creation date of the file.
    pub creation_date: Date,
    /// Bank identifier.
    pub bank_id: String,
    /// Application code.
    pub application_code: String,
    /// Whether the file is a duplicate.
    pub is_duplicate: bool,
    /// Bank file reference.
    pub file_reference: String,
    /// Addressee name.
    pub account_name: String,
    /// Bank BIC.
    pub bic: String,
    /// Company identifier.
    pub company_id: String,
    /// External application code.
    pub external_application_code: String,
    /// Transaction reference.
    pub transaction_reference: String,
    /// Related reference.
    pub related_reference: String,
    /// Version character.
    pub version: char,
}

/// Record 1. PHP: initial state record.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct OpeningBalance {
    /// Account structure code.
    pub structure: char,
    /// Statement sequence.
    pub statement_sequence: u16,
    /// Account number, including fixed-width padding.
    pub account_number: String,
    /// Account currency.
    pub currency: String,
    /// Account country.
    pub country: String,
    /// Whether the structure identifies an IBAN.
    pub is_iban: bool,
    /// Opening balance.
    pub amount: Amount,
    /// Opening balance date.
    pub date: Date,
    /// Account holder name.
    pub holder: String,
    /// Account description.
    pub description: String,
    /// Paper statement sequence.
    pub paper_sequence: u16,
}

/// Record 2.1. PHP: first movement record.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Movement {
    /// Continuous and detail sequence numbers.
    pub sequence: Sequence,
    /// Bank reference.
    pub bank_reference: String,
    /// Signed movement amount.
    pub amount: Amount,
    /// Value date.
    pub value_date: Date,
    /// Transaction code.
    pub code: TransactionCode,
    /// Free or structured communication.
    pub communication: Communication,
    /// Booking date.
    pub booking_date: Date,
    /// Statement sequence.
    pub statement_sequence: u16,
    /// Globalization level, with non-digits represented as zero.
    pub globalization: u8,
}

/// Record 2.2. PHP: second movement record.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MovementContinuation {
    /// Continuous and detail sequence numbers.
    pub sequence: Sequence,
    /// Communication continuation.
    pub message: String,
    /// Customer reference.
    pub client_reference: String,
    /// Counterparty bank BIC.
    pub bic: String,
    /// R-transaction type.
    pub return_type: char,
    /// ISO reason return code.
    pub return_reason: String,
    /// Category purpose.
    pub category_purpose: String,
    /// Purpose.
    pub purpose: String,
}

/// Record 2.3. PHP: third movement record.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MovementCounterparty {
    /// Continuous and detail sequence numbers.
    pub sequence: Sequence,
    /// Trimmed account and currency block.
    pub account_and_currency: String,
    /// Counterparty name.
    pub name: String,
    /// Communication continuation.
    pub message: String,
}

/// Record 3.1. PHP: first information record.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Information {
    /// Continuous and detail sequence numbers.
    pub sequence: Sequence,
    /// Bank reference.
    pub bank_reference: String,
    /// Transaction code.
    pub code: TransactionCode,
    /// Free or structured communication.
    pub communication: Communication,
}

/// Record 3.2, 3.3 or 4 text. PHP: information continuation or free communication.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MessageFragment {
    /// Continuous and detail sequence numbers.
    pub sequence: Sequence,
    /// Communication text with normalized edge spaces.
    pub text: String,
}

/// Record 8. PHP: new state record.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClosingBalance {
    /// Statement sequence.
    pub statement_sequence: u16,
    /// Trimmed account and currency block.
    pub account_and_currency: String,
    /// Closing balance.
    pub amount: Amount,
    /// Closing balance date.
    pub date: Date,
}

/// Record 9. PHP: end summary record.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Trailer {
    /// Total debit movement, as a positive magnitude.
    pub debit: Amount,
    /// Total credit movement, as a positive magnitude.
    pub credit: Amount,
}

redacted_debug!(
    Statement,
    Account,
    Transaction,
    CounterpartyAccount,
    SepaDirectDebit,
    Header,
    OpeningBalance,
    Movement,
    MovementContinuation,
    MovementCounterparty,
    Information,
    MessageFragment,
    ClosingBalance,
    Trailer
);
