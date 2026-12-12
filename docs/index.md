# laravel-rust-coda

Independent Rust implementation of the behaviour of [`codelicious/php-coda-parser`](https://github.com/wimverstuyf/php-coda-parser) for parsing Belgian CODA bank statements.

Read complete statements with accounts, exact milliunit balances and grouped
transactions, or inspect each of the 11 record types in file order. The
framework-free parser accepts Latin-1 files and UTF-8 text. The Laravel adapter
also accepts uploaded files.

| If you want to… | Read |
| --- | --- |
| Install the package and read a file or upload | [Getting started](getting-started.md) |
| Find the Rust equivalent of a PHP call | [Migrating from PHP](migrating-from-php.md) |

The independent implementation follows the record layout in the
[Febelfin CODA 2.6 standard](https://febelfin.be/media/pages/publicaties/2021/gecodeerde-berichtgeving-coda/ed86acf67d-1694763197/standard-coda-2.6-en.pdf).
The [parity matrix](../parity.toml) links the tests and recorded PHP outputs.

Community package, not affiliated with Laravel.
