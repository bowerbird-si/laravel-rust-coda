use crate::{
    Account, ClosingBalance, Communication, CounterpartyAccount, Header, Movement, MovementContinuation,
    MovementCounterparty, OpeningBalance, Record, Sequence, Statement, Transaction, input::Output,
    record::trim,
};

#[derive(Default)]
pub(crate) struct Statements {
    finished: Vec<Statement>,
    current: Option<StatementBuilder>,
}

impl Output for Statements {
    type Value = Vec<Statement>;

    fn push(&mut self, record: Record) {
        if matches!(record, Record::Header(_)) {
            self.close_statement();
        }
        self.current.get_or_insert_with(Default::default).push(record);
    }

    fn finish(mut self) -> Self::Value {
        self.close_statement();
        self.finished
    }
}

impl Statements {
    fn close_statement(&mut self) {
        if let Some(statement) = self.current.take() {
            self.finished.push(statement.finish());
        }
    }
}

#[derive(Default)]
struct StatementBuilder {
    header: Option<Header>,
    opening: Option<OpeningBalance>,
    closing: Option<ClosingBalance>,
    message: String,
    transactions: Vec<Transaction>,
    current: Option<Group>,
    pending: Option<PendingMovement>,
}

impl StatementBuilder {
    fn push(&mut self, record: Record) {
        let (sequence, separates_detail) = match &record {
            Record::Movement(movement) => (
                movement.sequence,
                movement.code.collective() || movement.code.detail(),
            ),
            Record::Information(info) => (info.sequence, info.code.collective()),
            Record::MovementContinuation(part) => (part.sequence, false),
            Record::MovementCounterparty(part) => (part.sequence, false),
            Record::InformationContinuation(part) | Record::InformationEnd(part) => (part.sequence, false),
            _ => {
                self.push_statement_record(record);
                return;
            }
        };
        if self.current.as_ref().is_some_and(|group| {
            group.starts_at.number != sequence.number
                || (separates_detail && group.starts_at.detail != sequence.detail)
        }) {
            self.close_group();
        }
        self.current
            .get_or_insert_with(|| Group::new(sequence))
            .push(record);
    }

    fn push_statement_record(&mut self, record: Record) {
        match record {
            Record::Header(header) => {
                self.header.get_or_insert(header);
            }
            Record::OpeningBalance(opening) => {
                self.opening.get_or_insert(opening);
            }
            Record::ClosingBalance(closing) => {
                self.closing.get_or_insert(closing);
            }
            Record::FreeCommunication(part) => {
                let text = trim(&part.text);
                if !text.is_empty() {
                    if !self.message.is_empty() {
                        self.message.push(' ');
                    }
                    self.message.push_str(text);
                }
            }
            _ => {}
        }
    }

    fn close_group(&mut self) {
        let Some(next) = self.current.take().and_then(Group::finish) else {
            return;
        };
        // One movement of lookahead suffices. Groups without a 2.1 never
        // change the pending movement, even across a sequence change.
        if let Some(previous) = self.pending.replace(next) {
            let hidden = self.pending.as_ref().is_some_and(|next| previous.hidden_by(next));
            if !hidden {
                self.transactions.push(previous.transaction);
            }
        }
    }

    fn finish(mut self) -> Statement {
        self.close_group();
        if let Some(last) = self.pending {
            self.transactions.push(last.transaction);
        }
        let mut account = Account::default();
        let date = self.header.map_or_else(Default::default, |header| {
            account.bic = header.bic;
            account.company_identification_number = header.company_id;
            header.creation_date
        });
        let (sequence_number, initial_balance) =
            self.opening.map_or(("0".into(), Default::default()), |opening| {
                account.name = opening.holder;
                account.number = opening.account_number;
                account.currency_code = opening.currency;
                account.country_code = opening.country;
                account.description = opening.description;
                (opening.statement_sequence.to_string(), opening.amount)
            });
        let (new_balance, new_date) = self
            .closing
            .map_or_else(Default::default, |closing| (closing.amount, closing.date));
        Statement {
            date,
            account,
            sequence_number,
            initial_balance,
            new_balance,
            new_date,
            informational_message: self.message,
            transactions: self.transactions,
        }
    }
}

struct PendingMovement {
    transaction: Transaction,
    globalization: u8,
}

impl PendingMovement {
    fn hidden_by(&self, next: &Self) -> bool {
        let code = &self.transaction.transaction_code;
        let next_code = &next.transaction.transaction_code;
        self.globalization > next.globalization
            && (code.collective() || matches!(code.kind, '1' | '2'))
            && (next_code.collective() || next_code.detail())
    }
}

struct Group {
    starts_at: Sequence,
    movement: Option<Movement>,
    continuation: Option<MovementContinuation>,
    counterparty: Option<MovementCounterparty>,
    information_reference: Option<String>,
    movement_text: String,
    information_text: String,
}

impl Group {
    fn new(starts_at: Sequence) -> Self {
        Self {
            starts_at,
            movement: None,
            continuation: None,
            counterparty: None,
            information_reference: None,
            movement_text: String::new(),
            information_text: String::new(),
        }
    }

    fn push(&mut self, record: Record) {
        match record {
            Record::Movement(movement) => {
                if let Communication::Free(text) = &movement.communication {
                    self.movement_text.push_str(text);
                }
                self.movement.get_or_insert(movement);
            }
            Record::MovementContinuation(part) => {
                self.movement_text.push_str(&part.message);
                self.continuation.get_or_insert(part);
            }
            Record::MovementCounterparty(part) => {
                self.movement_text.push_str(&part.message);
                self.counterparty.get_or_insert(part);
            }
            Record::Information(info) => {
                let reference = match info.communication {
                    Communication::Free(text) => {
                        self.information_text.push_str(&text);
                        String::new()
                    }
                    Communication::Structured(message) => message.reference,
                };
                self.information_reference.get_or_insert(reference);
            }
            Record::InformationContinuation(part) | Record::InformationEnd(part) => {
                self.information_text.push_str(&part.text);
            }
            _ => {}
        }
    }

    fn finish(self) -> Option<PendingMovement> {
        let movement = self.movement?;
        let mut account = CounterpartyAccount::default();
        let client_reference = self.continuation.map_or_else(String::new, |part| {
            account.bic = part.bic;
            part.client_reference
        });
        if let Some(part) = self.counterparty {
            account.name = part.name;
            let (number, currency) = part
                .account_and_currency
                .rsplit_once(' ')
                .unwrap_or((&part.account_and_currency, ""));
            account.number = trim(number).to_owned();
            account.currency_code = trim(currency).to_owned();
        }
        let (mut reference, sepa_direct_debit) = match movement.communication {
            Communication::Free(_) => (String::new(), None),
            Communication::Structured(message) => (message.reference, message.sepa_direct_debit),
        };
        if reference.is_empty() {
            reference = self.information_reference.unwrap_or_default();
        }
        let message = if self.movement_text.is_empty() && !client_reference.is_empty() {
            format!("{client_reference} {}", self.information_text)
        } else if self.movement_text.is_empty() {
            self.information_text
        } else {
            self.movement_text
        };

        Some(PendingMovement {
            transaction: Transaction {
                account,
                statement_sequence: movement.statement_sequence,
                transaction_sequence: movement.sequence.number,
                transaction_sequence_detail: movement.sequence.detail,
                transaction_date: movement.booking_date,
                valuta_date: movement.value_date,
                amount: movement.amount,
                message: trim(&message).into(),
                structured_message: reference,
                sepa_direct_debit,
                transaction_code: movement.code,
                client_reference,
            },
            globalization: movement.globalization,
        })
    }
}
