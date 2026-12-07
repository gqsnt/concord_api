//! Socket-free GA regressions for JSON error envelopes and raw response bodies.

#![cfg(feature = "json")]

use concord::error::{Kept, Kind};
use concord::Error;
use concord_extras::read::Json;
use concord_testkit::Script;
use serde::Deserialize;
use std::io;

#[derive(Debug, Deserialize)]
struct ErrorEnvelope {
    error: Problem,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Problem {
    code: String,
    message: String,
}

concord::api! {
    client Api {
        base "https://envelopes.test";
        read Json;
        problem ErrorEnvelope read Json.strict();

        GET item() -> u64 { path "item"; }
    }
}

async fn refused(
    status: u16,
    content_type: &str,
    body: &'static str,
    additional_headers: &[(&str, &str)],
) -> io::Result<Error<ErrorEnvelope>> {
    let request_id = format!("request-{status}");
    let script = Script::new();
    let mut response = script
        .answer(status)
        .header("content-type", content_type)
        .header("x-request-id", &request_id);
    for (name, value) in additional_headers {
        response = response.header(name, value);
    }
    response.body(body);

    let error = Api::new()
        .with_transport(script)
        .item()
        .await
        .err()
        .ok_or_else(|| io::Error::other(format!("expected refusal for HTTP {status}")))?;

    assert_eq!(error.kind(), Kind::Refused, "{error}");
    assert!(error.is_status(status), "{error}");
    let headers = error
        .headers()
        .ok_or_else(|| io::Error::other(format!("missing headers for HTTP {status}")))?;
    assert_eq!(headers.get("content-type"), Some(content_type));
    assert_eq!(headers.get("x-request-id"), Some(request_id.as_str()));
    for (name, value) in additional_headers {
        assert_eq!(headers.get(name), Some(*value), "HTTP {status}, {name}");
    }
    assert_eq!(error.body(), Some(body.as_bytes()), "HTTP {status}");
    assert_eq!(error.kept(), Some(Kept::Complete), "HTTP {status}");
    Ok(error)
}

#[tokio::test]
async fn bad_request_and_validation_errors_decode_nested_problems() -> io::Result<()> {
    for (status, body, code, message) in [
        (
            400,
            r#"{"error":{"code":"bad_request","message":"Invalid request"}}"#,
            "bad_request",
            "Invalid request",
        ),
        (
            422,
            r#"{"error":{"code":"invalid_quantity","message":"Quantity must be positive"}}"#,
            "invalid_quantity",
            "Quantity must be positive",
        ),
    ] {
        let error = refused(status, "application/json", body, &[]).await?;
        assert_eq!(
            error.problem().map(|envelope| &envelope.error),
            Some(&Problem {
                code: code.into(),
                message: message.into(),
            }),
            "HTTP {status}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn rate_limit_error_decodes_its_problem_and_preserves_retry_after() -> io::Result<()> {
    let error = refused(
        429,
        "application/problem+json",
        r#"{"error":{"code":"rate_limited","message":"Try again later"}}"#,
        &[("retry-after", "17")],
    )
    .await?;
    assert_eq!(
        error.problem().map(|envelope| &envelope.error),
        Some(&Problem {
            code: "rate_limited".into(),
            message: "Try again later".into(),
        })
    );
    Ok(())
}

#[tokio::test]
async fn plain_text_and_truncated_json_are_retained_as_raw_error_bodies() -> io::Result<()> {
    for (status, content_type, body) in [
        (404, "text/plain", "Item not found\n"),
        (500, "application/json", r#"{"error":{"code":"internal"#),
    ] {
        let error = refused(status, content_type, body, &[]).await?;
        assert!(error.problem().is_none(), "HTTP {status}");
    }
    Ok(())
}
