use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    path::Path,
};

use crate::{Error, Record, Statement, assemble::Statements, record};

/// Bounds for one parse operation. PHP parser equivalents have no configurable limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    max_bytes: usize,
    max_records: usize,
}

impl Limits {
    /// Sets the maximum encoded bytes and non-empty records per call.
    ///
    /// ```
    /// use laravel_rust_coda_core::{Error, Limits, Parser};
    /// let parser = Parser::new(Limits::new(1024, 8));
    /// assert_eq!(parser.parse_bytes(&[b' '; 1025]), Err(Error::InputTooLarge));
    /// ```
    pub const fn new(max_bytes: usize, max_records: usize) -> Self {
        Self {
            max_bytes,
            max_records,
        }
    }

    /// Maximum encoded bytes, including delimiters that were supplied.
    pub const fn max_bytes(self) -> usize {
        self.max_bytes
    }

    /// Maximum number of non-empty records.
    pub const fn max_records(self) -> usize {
        self.max_records
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new(16 * 1024 * 1024, 100_000)
    }
}

/// A reusable parser for the statement view and the raw record view. PHP: simple and raw parsers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Parser {
    limits: Limits,
}

impl Parser {
    /// Creates a parser with limits for every input method.
    pub const fn new(limits: Limits) -> Self {
        Self { limits }
    }

    /// Returns the limits used by this parser.
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// Parses statements from a trusted local path as ISO-8859-1. PHP: simple file parser.
    ///
    /// For an upload, use a framework-owned handle or pass the already available bytes.
    ///
    /// # Errors
    ///
    /// Returns an error if the path cannot be read or the input is invalid or exceeds a limit.
    pub fn parse_file(&self, path: impl AsRef<Path>) -> Result<Vec<Statement>, Error> {
        self.file::<Statements>(path.as_ref())
    }

    /// Parses raw records from a trusted local path as ISO-8859-1. PHP: raw file parser.
    ///
    /// # Errors
    ///
    /// Returns an error if the path cannot be read or the input is invalid or exceeds a limit.
    pub fn parse_raw_file(&self, path: impl AsRef<Path>) -> Result<Vec<Record>, Error> {
        self.file::<Vec<Record>>(path.as_ref())
    }

    /// Parses statements from ISO-8859-1 bytes. PHP: simple file parser with in-memory input.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is invalid or exceeds a limit.
    pub fn parse_bytes(&self, bytes: &[u8]) -> Result<Vec<Statement>, Error> {
        self.check_size(bytes.len())?;
        self.reader::<Statements>(bytes)
    }

    /// Parses raw records from ISO-8859-1 bytes. PHP: raw file parser with in-memory input.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is invalid or exceeds a limit.
    pub fn parse_raw_bytes(&self, bytes: &[u8]) -> Result<Vec<Record>, Error> {
        self.check_size(bytes.len())?;
        self.reader::<Vec<Record>>(bytes)
    }

    /// Reads ISO-8859-1 incrementally and assembles statements. PHP: simple file parser.
    ///
    /// # Errors
    ///
    /// Returns an error if reading fails or the input is invalid or exceeds a limit.
    pub fn parse_reader(&self, reader: impl BufRead) -> Result<Vec<Statement>, Error> {
        self.reader::<Statements>(reader)
    }

    /// Reads ISO-8859-1 incrementally and returns raw records. PHP: raw file parser.
    ///
    /// # Errors
    ///
    /// Returns an error if reading fails or the input is invalid or exceeds a limit.
    pub fn parse_raw_reader(&self, reader: impl BufRead) -> Result<Vec<Record>, Error> {
        self.reader::<Vec<Record>>(reader)
    }

    /// Parses statements from newline-delimited UTF-8. PHP: simple parser over split lines.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is invalid or exceeds a limit.
    pub fn parse_str(&self, text: &str) -> Result<Vec<Statement>, Error> {
        self.text::<Statements>(text)
    }

    /// Parses raw records from newline-delimited UTF-8. PHP: raw parser over split lines.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is invalid or exceeds a limit.
    pub fn parse_raw_str(&self, text: &str) -> Result<Vec<Record>, Error> {
        self.text::<Vec<Record>>(text)
    }

    /// Parses already split UTF-8 lines into statements. PHP: simple line parser.
    ///
    /// Supply each record without a line ending. The byte limit counts the sum of line lengths.
    /// A separate limit of `max_bytes + 1` items bounds runs of empty lines.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is invalid or exceeds a limit.
    pub fn parse_lines(
        &self,
        lines: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Result<Vec<Statement>, Error> {
        self.lines::<Statements>(lines)
    }

    /// Parses already split UTF-8 lines into raw records. PHP: raw line parser.
    ///
    /// Supply each record without a line ending. The byte limit counts the sum of line lengths.
    /// A separate limit of `max_bytes + 1` items bounds runs of empty lines.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is invalid or exceeds a limit.
    pub fn parse_raw_lines(
        &self,
        lines: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Result<Vec<Record>, Error> {
        self.lines::<Vec<Record>>(lines)
    }

    fn check_size(&self, size: usize) -> Result<(), Error> {
        if size > self.limits.max_bytes {
            Err(Error::InputTooLarge)
        } else {
            Ok(())
        }
    }

    fn file<T: Output>(&self, path: &Path) -> Result<T::Value, Error> {
        let file = File::open(path)?;
        if file.metadata()?.len() > self.limits.max_bytes as u64 {
            return Err(Error::InputTooLarge);
        }
        self.reader::<T>(BufReader::new(file))
    }

    fn reader<T: Output>(&self, mut reader: impl BufRead) -> Result<T::Value, Error> {
        let mut output = Bounded::<T>::new(self.limits);
        // 128 Latin-1 characters, optional CR, and LF. The extra byte in the
        // byte budget detects overflow without buffering the rest of the input.
        let mut bytes = Vec::with_capacity(130);
        loop {
            let cap = output.remaining.saturating_add(1).min(130);
            let len = reader.by_ref().take(cap as u64).read_until(b'\n', &mut bytes)?;
            if len == 0 {
                return output.finish();
            }
            output.count_bytes(len)?;
            let line = bytes
                .strip_suffix(b"\n")
                .map_or(bytes.as_slice(), |line| line.strip_suffix(b"\r").unwrap_or(line));
            let text: String = line.iter().copied().map(char::from).collect();
            output.push(&text)?;
            bytes.clear();
        }
    }

    fn text<T: Output>(&self, text: &str) -> Result<T::Value, Error> {
        self.check_size(text.len())?;
        self.lines::<T>(text.split_inclusive('\n').map(|line| {
            line.strip_suffix('\n')
                .map_or(line, |line| line.strip_suffix('\r').unwrap_or(line))
        }))
    }

    fn lines<T: Output>(&self, lines: impl IntoIterator<Item = impl AsRef<str>>) -> Result<T::Value, Error> {
        let mut output = Bounded::<T>::new(self.limits);
        // An empty iterator item costs no payload bytes or records. Bound
        // physical items by the maximum that the same budget could separate
        // with one-byte delimiters.
        let max_lines = self.limits.max_bytes.saturating_add(1);
        for line in lines {
            if output.line >= max_lines {
                return Err(Error::TooManyLines {
                    line: output.line.saturating_add(1),
                });
            }
            let line = line.as_ref();
            output.count_bytes(line.len())?;
            output.push(line)?;
        }
        output.finish()
    }
}

pub(crate) trait Output: Default {
    type Value;

    fn push(&mut self, record: Record);
    fn finish(self) -> Self::Value;
}

impl Output for Vec<Record> {
    type Value = Self;

    fn push(&mut self, record: Record) {
        self.push(record);
    }

    fn finish(self) -> Self {
        self
    }
}

struct Bounded<T> {
    output: T,
    remaining: usize,
    remaining_records: usize,
    line: usize,
    has_records: bool,
}

impl<T: Output> Bounded<T> {
    fn new(limits: Limits) -> Self {
        Self {
            output: T::default(),
            remaining: limits.max_bytes,
            remaining_records: limits.max_records,
            line: 0,
            has_records: false,
        }
    }

    fn count_bytes(&mut self, count: usize) -> Result<(), Error> {
        self.remaining = self.remaining.checked_sub(count).ok_or(Error::InputTooLarge)?;
        Ok(())
    }

    fn push(&mut self, text: &str) -> Result<(), Error> {
        self.line = self.line.saturating_add(1);
        if !text.is_empty() {
            if self.remaining_records == 0 {
                return Err(Error::TooManyRecords { line: self.line });
            }
            self.output.push(record::parse(text, self.line)?);
            self.remaining_records -= 1;
            self.has_records = true;
        }
        Ok(())
    }

    fn finish(self) -> Result<T::Value, Error> {
        if self.has_records {
            Ok(self.output.finish())
        } else {
            Err(Error::EmptyInput)
        }
    }
}
