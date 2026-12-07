//! Socket-free GA regressions for request replay and status-based retry decisions.

use concord_core::__private::{refused_plain, Core, Draft, Idempotent, Options, Piece, Run};
use concord_core::error::Kind;
use concord_core::{Answer, Body, Error, Retry};
use concord_testkit::Script;
use http::{Method, StatusCode};

fn draft(method: Method) -> Draft {
    Draft::from_literal(method, "https://example.test/items")
}

async fn send(script: &Script, draft: Draft, max_attempts: u32) -> Result<Answer<()>, Error> {
    let core = Core::default()
        .with_transport(script.clone())
        .with_retry(Retry::standard().tries(max_attempts));
    let options = Options::default();
    let run = Run::start(&core, &options, "ga.items");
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

fn assert_refused(result: Result<Answer<()>, Error>, status: StatusCode, tries: u32) {
    assert!(
        matches!(&result, Err(error) if error.kind() == Kind::Refused
            && error.status() == Some(status) && error.tries() == tries),
        "expected refusal with status {status} after {tries} attempt(s), got {result:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn post_without_retry_opt_in_stops_after_503() {
    let script = Script::new();
    script.answer(503);
    script.answer(200);
    let mut request = draft(Method::POST);
    request.body(Body::from("repeatable payload"));

    assert_refused(
        send(&script, request, 3).await,
        StatusCode::SERVICE_UNAVAILABLE,
        1,
    );
    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests.first().map(|request| request.method()),
        Some(&Method::POST)
    );
}

#[tokio::test(start_paused = true)]
async fn get_retries_503_up_to_the_configured_attempt_limit() -> Result<(), Error> {
    for max_attempts in [2, 4] {
        let script = Script::new();
        script.answer(503);
        script.answer(503);
        script.answer(503);
        script.answer(200);

        let result = send(&script, draft(Method::GET), max_attempts).await;
        if max_attempts == 2 {
            assert_refused(result, StatusCode::SERVICE_UNAVAILABLE, max_attempts);
        } else {
            assert_eq!(result?.status(), StatusCode::OK);
        }
        let attempts: Vec<_> = script
            .requests()
            .iter()
            .map(|request| request.info().number())
            .collect();
        assert_eq!(attempts, (1..=max_attempts).collect::<Vec<_>>());
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn get_does_not_retry_400_or_404() {
    for status in [StatusCode::BAD_REQUEST, StatusCode::NOT_FOUND] {
        let script = Script::new();
        script.answer(status.as_u16());
        script.answer(200);

        assert_refused(send(&script, draft(Method::GET), 3).await, status, 1);
        assert_eq!(script.requests().len(), 1, "status {status}");
    }
}

#[tokio::test(start_paused = true)]
async fn retries_preserve_custom_headers_and_query_parameters() -> Result<(), Error> {
    let script = Script::new();
    script.answer(503);
    script.answer(503);
    script.answer(200);
    let mut request = draft(Method::GET);
    request.header("x-tenant", &[Piece::Lit("north")]);
    request.header("x-request-id", &[Piece::Lit("request-123")]);
    request.query("search", &[Piece::Lit("red & blue+green")]);
    request.query("page", &[Piece::Lit("2")]);

    assert_eq!(send(&script, request, 3).await?.status(), StatusCode::OK);
    let requests = script.requests();
    assert_eq!(requests.len(), 3);
    for request in &requests {
        assert_eq!(request.header("x-tenant"), Some("north"));
        assert_eq!(request.header("x-request-id"), Some("request-123"));
        assert_eq!(
            request.url().query(),
            Some("search=red%20%26%20blue%2Bgreen&page=2")
        );
    }
    Ok(())
}
