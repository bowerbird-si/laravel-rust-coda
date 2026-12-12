//! Exercise config, dependency injection and multipart uploads through the Laravel adapter.

use laravel::{
    Application,
    config::Env,
    container::Inject,
    http::{StatusCode, UploadedFile, client::Attachment},
    testing::MakesHttpRequests,
    validation::{Valid, Validate},
};
use laravel_rust_coda::{
    CodaConfig, CodaServiceProvider, Error, Limits, Parser, Record, parse_raw_upload, parse_upload,
};

#[derive(serde::Deserialize, Validate)]
#[validate(anyone)]
struct ImportForm {
    #[validate(required)]
    statement: UploadedFile,
}

async fn inspect(parser: Inject<Parser>, Valid(form): Valid<ImportForm>) -> (StatusCode, String) {
    match parse_upload(&parser, &form.statement).await {
        Ok(statements) => match parse_raw_upload(&parser, &form.statement).await {
            Ok(records) => match records.first() {
                Some(Record::Header(header)) => (
                    StatusCode::OK,
                    format!("{} · {}", header.account_name, statements.len()),
                ),
                _ => (StatusCode::UNPROCESSABLE_ENTITY, String::new()),
            },
            Err(_) => (StatusCode::UNPROCESSABLE_ENTITY, String::new()),
        },
        Err(Error::InputTooLarge) => (StatusCode::PAYLOAD_TOO_LARGE, String::new()),
        Err(_) => (StatusCode::UNPROCESSABLE_ENTITY, String::new()),
    }
}

#[tokio::test]
async fn multipart_uses_the_configured_parser_for_both_views() -> Result<(), std::io::Error> {
    let dir = tempfile::tempdir()?;
    let latin1 = include_bytes!("../../../conformance/cases/coda/latin1-encoding.cod");
    let app = Application::configure()
        .replace_env(Env::from_iter([
            ("APP_BASE_PATH", dir.path().to_string_lossy().into_owned()),
            ("APP_ENV", "testing".to_owned()),
        ]))
        .with_providers(|providers| {
            providers.add(CodaServiceProvider);
        })
        .with_config(|config, _| {
            config.set(CodaConfig::new(Limits::new(latin1.len(), 20)));
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/inspect", inspect);
            });
        })
        .create();
    app.post("/api/inspect")
        .attach("statement", Attachment::from_data(latin1.to_vec(), "sample.cod"))
        .await
        .assert_ok()
        .assert_see("É")
        .assert_see("· 1");

    app.post("/api/inspect")
        .attach(
            "statement",
            Attachment::from_data(vec![b' '; latin1.len() + 1], "large.cod"),
        )
        .await
        .assert_status(413);
    Ok(())
}
