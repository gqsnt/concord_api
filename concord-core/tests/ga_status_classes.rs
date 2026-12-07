//! Socket-free GA regressions for status classification and response bodies.

use concord_core::__private::{answer_read, Core, Draft, Idempotent, Options, PlainRefusal, Run};
use concord_core::bytes::Bytes;
use concord_core::error::{Kept, Kind};
use concord_core::read::{Incoming, ReadError};
use concord_core::{Answer, Error, Reader, Retry};
use concord_testkit::Script;
use http::{Method, StatusCode};
use std::convert::identity;

struct ReadBytes;

impl Reader<Bytes> for ReadBytes {
    async fn read(&self, body: Incoming) -> Result<Bytes, ReadError> {
        body.bytes(1024).await
    }
}

async fn get(script: &Script) -> Result<Answer<Bytes>, Error> {
    let core = Core::default()
        .with_transport(script.clone())
        .with_retry(Retry::none());
    let options = Options::default();
    let run = Run::start(&core, &options, "ga.status.get");
    Draft::from_literal(Method::GET, "https://example.test/items")
        .prepare(
            run,
            core,
            options,
            Idempotent::ByMethod,
            |response, info| answer_read(response, info, || ReadBytes, identity, PlainRefusal),
        )?
        .send()
        .await
}

#[tokio::test]
async fn status_classifies_success_and_refusal() -> Result<(), Error> {
    for status in [StatusCode::OK, StatusCode::CREATED] {
        let script = Script::new();
        script.answer(status.as_u16()).body("created item");

        let answer = get(&script).await?;
        assert_eq!(answer.status(), status);
        assert_eq!(answer.value().as_ref(), b"created item");
    }

    for status in [StatusCode::NOT_FOUND, StatusCode::SERVICE_UNAVAILABLE] {
        let script = Script::new();
        script.answer(status.as_u16()).body("request refused");

        let result = get(&script).await;
        assert!(
            matches!(&result, Err(error) if error.kind() == Kind::Refused
                && error.status() == Some(status)),
            "expected a refusal for {status}, got {result:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn binary_500_preserves_response_evidence() -> Result<(), Box<dyn std::error::Error>> {
    const BODY: &[u8] = b"\xff\0\x80";
    let script = Script::new();
    script
        .answer(500)
        .header("content-type", "application/octet-stream")
        .header("x-request-id", "binary-500")
        .body(Bytes::from_static(BODY));

    let error = get(&script).await.err().ok_or("expected a 500 refusal")?;
    assert_eq!(error.kind(), Kind::Refused);
    assert_eq!(error.status(), Some(StatusCode::INTERNAL_SERVER_ERROR));
    let headers = error.headers().ok_or("missing 500 response headers")?;
    assert_eq!(
        headers.get("content-type"),
        Some("application/octet-stream")
    );
    assert_eq!(headers.get("x-request-id"), Some("binary-500"));
    assert_eq!(error.body(), Some(BODY));
    assert_eq!(error.kept(), Some(Kept::Complete));
    Ok(())
}

#[tokio::test]
async fn no_content_and_empty_ok_decode_to_empty_bytes() -> Result<(), Error> {
    let script = Script::new();
    script.answer(204);
    script.answer(200).declare_length(0);

    for status in [StatusCode::NO_CONTENT, StatusCode::OK] {
        let answer = get(&script).await?;
        assert_eq!(answer.status(), status);
        assert!(
            answer.value().is_empty(),
            "expected an empty body for {status}"
        );
    }
    Ok(())
}
