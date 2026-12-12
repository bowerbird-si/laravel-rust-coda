# Migrating from PHP

| PHP | Rust |
| --- | --- |
| `Parser::parseFile($path)` | `Parser::default().parse_file(path)` |
| Simple parser over a list of lines | `Parser::default().parse_lines(lines)` |
| Raw parser over a file | `Parser::default().parse_raw_file(path)` |
| Raw parser over a list of lines | `Parser::default().parse_raw_lines(lines)` |
| `$statement->getDate()->format('Y-m-d')` | `statement.date.to_string()` |
| `$statement->getTransactions()` | `statement.transactions` |
| `$statement->getNewBalance()` | `statement.new_balance.units()` |
| `$transaction->getAccount()->getName()` | `transaction.account.name` |
| `$transaction->getAmount()` | `transaction.amount.units()` |

`Amount::milliunits()` returns the exact signed integer amount in thousandths
of the currency unit. Use `Amount::units()` to obtain the equivalent of PHP's
floating-point amount. `Date` displays as `YYYY-MM-DD`.

Impossible calendar dates return `Error::InvalidDate`. PHP's `DateTime` can
normalize the same input to a different date. A missing header or closing balance uses
the `0001-01-01` sentinel for the corresponding statement date.

The Rust parser bounds each operation and returns typed errors without
including any raw statement values. See [Getting started](getting-started.md#handle-failures)
for the error variants.
