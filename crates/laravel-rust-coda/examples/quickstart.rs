//! Parse the trailer of a synthetic CODA statement.

use laravel_rust_coda::{Error, Parser, Record};

fn main() -> Result<(), Error> {
    let mut line = format!("9{:127}", "");
    line.replace_range(22..52, "000000000000000000000000000500");
    let records = Parser::default().parse_raw_str(&line)?;
    if let [Record::Trailer(trailer)] = records.as_slice() {
        assert_eq!(trailer.credit.milliunits(), 500);
        println!("{}", trailer.credit.units());
    }
    Ok(())
}
