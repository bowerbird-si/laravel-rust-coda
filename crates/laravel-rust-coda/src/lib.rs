//! Parse Belgian CODA statements from files and Laravel uploads.
//!
//! The framework-free parser and its types are re-exported from this crate.
//! Register [`CodaServiceProvider`] to inject a parser with application limits.

use std::{io::ErrorKind, path::Path};

use laravel::{
    config::{Config, Env},
    container::Registrar,
    foundation::ServiceProvider,
    http::UploadedFile,
};

pub use laravel_rust_coda_core::*;

/// The application's CODA parser settings. PHP: parser construction with default input handling.
///
/// ```
/// use laravel_rust_coda::{CodaConfig, Limits};
/// let config = CodaConfig::new(Limits::new(1024 * 1024, 8000));
/// assert_eq!(config.limits.max_records(), 8000);
/// ```
#[derive(Clone, Copy, Debug, Default)]
#[non_exhaustive]
pub struct CodaConfig {
    /// Maximum bytes and non-empty records accepted per parse call.
    pub limits: Limits,
}

impl CodaConfig {
    /// Configures the limits shared by the statement and raw parsers.
    pub const fn new(limits: Limits) -> Self {
        Self { limits }
    }
}

/// Registers [`CodaConfig`] and a shared [`Parser`] in Laravel's container.
/// PHP applications construct the CODA parser directly.
///
/// ```
/// use laravel::Application;
/// use laravel_rust_coda::{CodaConfig, CodaServiceProvider, Limits};
///
/// let _builder = Application::configure()
///     .with_providers(|providers| {
///         providers.add(CodaServiceProvider);
///     })
///     .with_config(|config, _| {
///         config.set(CodaConfig::new(Limits::new(4 * 1024 * 1024, 25_000)));
///     });
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct CodaServiceProvider;

impl ServiceProvider for CodaServiceProvider {
    fn config(&self, config: &mut Config, _: &Env) {
        config.set(CodaConfig::default());
    }

    fn register(&self, app: &mut Registrar) {
        let limits = app.config().section::<CodaConfig>().limits;
        app.instance(Parser::new(limits));
    }
}

/// Parses an upload on Tokio's blocking pool. PHP: `Parser::parseFile` on an uploaded file.
///
/// ```
/// use laravel::http::UploadedFile;
/// use laravel_rust_coda::{Error, Parser, Statement, parse_upload};
///
/// async fn read(parser: &Parser, file: &UploadedFile) -> Result<Vec<Statement>, Error> {
///     parse_upload(parser, file).await
/// }
/// ```
///
/// # Errors
///
/// Returns an error if the upload cannot be read or contains invalid or excessive input.
pub async fn parse_upload(parser: &Parser, file: &UploadedFile) -> Result<Vec<Statement>, Error> {
    parse_on_worker(parser, file, |parser, path| parser.parse_file(path)).await
}

/// Parses an upload into raw records on Tokio's blocking pool. PHP: raw file parser.
///
/// ```
/// use laravel::http::UploadedFile;
/// use laravel_rust_coda::{Error, Parser, Record, parse_raw_upload};
///
/// async fn read(parser: &Parser, file: &UploadedFile) -> Result<Vec<Record>, Error> {
///     parse_raw_upload(parser, file).await
/// }
/// ```
///
/// # Errors
///
/// Returns an error if the upload cannot be read or contains invalid or excessive input.
pub async fn parse_raw_upload(parser: &Parser, file: &UploadedFile) -> Result<Vec<Record>, Error> {
    parse_on_worker(parser, file, |parser, path| parser.parse_raw_file(path)).await
}

async fn parse_on_worker<T: Send + 'static>(
    parser: &Parser,
    file: &UploadedFile,
    parse: impl FnOnce(Parser, &Path) -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    if file.size() > parser.limits().max_bytes() as u64 {
        return Err(Error::InputTooLarge);
    }

    let runtime = tokio::runtime::Handle::try_current().map_err(|_| Error::Io(ErrorKind::Other))?;
    let parser = *parser;
    // Keep ownership of the temporary file through parsing, even if the request is cancelled.
    let upload = file.clone();
    runtime
        .spawn_blocking(move || parse(parser, upload.path()))
        .await
        .map_err(|_| Error::Io(ErrorKind::Other))?
}

/// Returns the version of the Laravel adapter.
///
/// ```
/// assert_eq!(laravel_rust_coda::version(), env!("CARGO_PKG_VERSION"));
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
