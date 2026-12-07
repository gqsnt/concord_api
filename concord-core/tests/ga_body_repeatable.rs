//! Socket-free GA regressions for buffered and one-shot request bodies.

use concord_core::__private::{refused_plain, Core, Draft, Idempotent, Options, Run};
use concord_core::bytes::Bytes;
use concord_core::error::Kind;
use concord_core::{Answer, Body, Error, Retry};
use concord_testkit::{script::UploadState, Script};
use futures_util::stream;
use http::{Method, StatusCode};
use std::io;

const PAYLOAD: &[u8] = b"payload\0\xff";

fn one_shot_body() -> Body {
    Body::stream(stream::once(async {
        Ok::<_, io::Error>(Bytes::from_static(PAYLOAD))
    }))
}

async fn put(script: &Script, body: Body) -> Result<Answer<()>, Error> {
    let core = Core::default()
        .with_transport(script.clone())
        .with_retry(Retry::standard().tries(2));
    let options = Options::default();
    let run = Run::start(&core, &options, "ga.body.put");
    let mut draft = Draft::from_literal(Method::PUT, "https://example.test/items");
    draft.body(body);
    draft
        .prepare(
            run,
            core,
            options,
            Idempotent::ByMethod,
            |response, info| async move {
                let status = response.status();
                if !status.is_success() {
                    return Err(refused_plain(response, &info).await);
                }
                Ok(Answer::new(status, response.headers().clone().into(), ()))
            },
        )?
        .send()
        .await
}

#[tokio::test(start_paused = true)]
async fn buffered_body_replays_identical_bytes_after_503() -> Result<(), Error> {
    let script = Script::new();
    script.answer(503).read_upload();
    script.answer(200).read_upload();

    let answer = put(&script, Body::from(Bytes::from_static(PAYLOAD))).await?;

    assert_eq!(answer.status(), StatusCode::OK);
    let requests = script.requests();
    assert_eq!(requests.len(), 2);
    for (request, attempt) in requests.iter().zip(1..=2) {
        assert_eq!(request.info().number(), attempt);
        assert_eq!(request.upload().state(), &UploadState::Ended);
        assert_eq!(request.upload().bytes(), PAYLOAD);
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn as_bytes_exposes_buffered_bodies_only() {
    let buffered = Body::from(Bytes::from_static(PAYLOAD));
    assert_eq!(buffered.as_bytes(), Some(PAYLOAD));
    assert_eq!(one_shot_body().as_bytes(), None);
}

#[tokio::test(start_paused = true)]
async fn consumed_one_shot_body_is_not_resent_after_503() {
    let script = Script::new();
    script.answer(503).read_upload();
    script.answer(200).read_upload();

    let result = put(&script, one_shot_body()).await;

    assert!(
        matches!(&result, Err(error) if error.kind() == Kind::Refused
            && error.status() == Some(StatusCode::SERVICE_UNAVAILABLE) && error.tries() == 1),
        "expected a 503 refusal after one attempt, got {result:?}"
    );
    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    for request in &requests {
        assert_eq!(request.upload().state(), &UploadState::Ended);
        assert_eq!(request.upload().bytes(), PAYLOAD);
    }
}
