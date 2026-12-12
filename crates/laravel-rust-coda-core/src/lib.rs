//! Parse Belgian CODA statements and individual records without a framework.
//!
//! ```
//! use laravel_rust_coda_core::{Error, Parser, Record};
//!
//! let mut line = format!("9{:127}", "");
//! line.replace_range(22..52, "000000000000000000000000000500");
//! let records = Parser::default().parse_raw_str(&line)?;
//! if let [Record::Trailer(trailer)] = records.as_slice() {
//!     assert_eq!(trailer.credit.milliunits(), 500);
//! }
//! # Ok::<(), Error>(())
//! ```

macro_rules! redacted_debug {
    ($($type:ty),+ $(,)?) => {
        $(
            impl std::fmt::Debug for $type {
                fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    formatter.debug_struct(stringify!($type)).finish_non_exhaustive()
                }
            }
        )+
    };
}

mod assemble;
mod input;
mod model;
mod record;

use std::{fmt, io};

pub use input::{Limits, Parser};
pub use model::*;
pub use record::{Communication, Record, Sequence, StructuredCommunication, TransactionCode};

/// A CODA amount in exact thousandths of a currency unit. PHP: signed or unsigned amount.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Amount(i64);

impl Amount {
    /// Returns exact thousandths. Divide by 1000 for the PHP amount in currency units.
    ///
    /// ```
    /// use laravel_rust_coda_core::Amount;
    /// assert_eq!(Amount::default().milliunits(), 0);
    /// ```
    pub const fn milliunits(self) -> i64 {
        self.0
    }

    /// Returns the amount as a float in currency units, as in PHP.
    pub fn units(self) -> f64 {
        self.0 as f64 / 1000.0
    }
}

/// A calendar date formatted as YYYY-MM-DD. PHP: the date portion of a CODA DateTime.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date(jiff::civil::Date);

impl Default for Date {
    /// The sentinel for a date absent from the statement, as in PHP.
    fn default() -> Self {
        Self(jiff::civil::date(1, 1, 1))
    }
}

impl fmt::Display for Date {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

redacted_debug!(Amount, Date);

/// CODA parsing failures. PHP: input exceptions or invalid-value exceptions.
/// Errors carry line numbers and static field names so they can be logged without statement contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The input contained no non-empty records.
    EmptyInput,
    /// The input exceeded the configured byte limit.
    InputTooLarge,
    /// The input exceeded the configured non-empty record limit.
    TooManyRecords {
        /// One-based input line number.
        line: usize,
    },
    /// A line iterator exceeded the maximum number of items.
    TooManyLines {
        /// One-based index of the first item beyond the limit.
        line: usize,
    },
    /// A record had a length other than 128 Unicode scalar values.
    InvalidLineLength {
        /// One-based input line number.
        line: usize,
    },
    /// No supported record type matched the input.
    UnknownRecordType {
        /// One-based input line number.
        line: usize,
    },
    /// A numeric field contained a character other than an ASCII digit.
    InvalidField {
        /// One-based input line number.
        line: usize,
        /// Name of the field from the parser's schema.
        field: &'static str,
    },
    /// A numeric date field represented an impossible calendar date.
    InvalidDate {
        /// One-based input line number.
        line: usize,
        /// Name of the date field from the parser's schema.
        field: &'static str,
    },
    /// Reading the input failed. Only the I/O error kind is retained.
    Io(io::ErrorKind),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => formatter.write_str("CODA input contains no records"),
            Self::InputTooLarge => formatter.write_str("CODA input exceeds the byte limit"),
            Self::TooManyRecords { line } => write!(formatter, "CODA record limit exceeded at line {line}"),
            Self::TooManyLines { line } => {
                write!(formatter, "CODA line iterator limit exceeded at line {line}")
            }
            Self::InvalidLineLength { line } => write!(formatter, "CODA line {line} must be 128 characters"),
            Self::UnknownRecordType { line } => write!(formatter, "Unknown CODA record type at line {line}"),
            Self::InvalidField { line, field } => {
                write!(formatter, "Invalid CODA field {field} at line {line}")
            }
            Self::InvalidDate { line, field } => {
                write!(formatter, "Invalid CODA date {field} at line {line}")
            }
            Self::Io(kind) => write!(formatter, "Could not read CODA input ({kind})"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}
