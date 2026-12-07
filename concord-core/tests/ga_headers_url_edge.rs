//! Socket-free GA regressions for request URLs, headers, and secret redaction.

use concord_core::__private::{Core, Draft, Idempotent, Options, Piece, Prepared, Run};
use concord_core::{Answer, Error, Secret};
use concord_testkit::Script;
use http::{Method, StatusCode};

fn prepare(script: &Script, draft: Draft) -> Result<Prepared<(), ()>, Error> {
    let core = Core::default().with_transport(script.clone());
    let options = Options::default();
    let run = Run::start(&core, &options, "ga.headers_url");
    draft.prepare(
        run,
        core,
        options,
        Idempotent::ByMethod,
        |response, _| async move {
            Ok(Answer::new(
                response.status(),
                response.headers().clone().into(),
                (),
            ))
        },
    )
}

#[tokio::test]
async fn secret_values_are_redacted_from_debug() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200);
    let value = "ga-secret-token-4719";
    let secret = Secret::new(value);
    assert!(!format!("{secret:?}").contains(value));
    assert!(!format!("{:?}", secret.expose()).contains(value));

    let mut draft = Draft::from_literal(Method::GET, "https://example.test/items");
    draft.query_value("token", "token", &secret);
    draft.header_value("x-token", "token", &secret);
    assert!(!format!("{draft:?}").contains(value));
    let prepared = prepare(&script, draft)?;
    assert!(!format!("{prepared:?}").contains(value));
    assert!(!format!("{:?}", prepared.request).contains(value));

    assert_eq!(prepared.send().await?.status(), StatusCode::OK);
    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    assert!(matches!(requests.as_slice(), [request]
        if request.header("x-token") == Some(value)
            && request.url().query_pairs().any(|(key, text)| key == "token" && text == value)));
    Ok(())
}

#[tokio::test]
async fn query_keys_and_values_are_percent_encoded() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200);
    let mut draft = Draft::from_literal(Method::GET, "https://example.test/items");
    draft.query_value("q 雪&", "search", "café +/?&=#%");
    draft.query_value("page", "page", 2);

    assert_eq!(
        prepare(&script, draft)?.send().await?.status(),
        StatusCode::OK
    );
    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests.first().map(|request| request.url().as_str()),
        Some(
            "https://example.test/items?q%20%E9%9B%AA%26=caf%C3%A9%20%2B%2F%3F%26%3D%23%25&page=2"
        )
    );
    Ok(())
}

#[tokio::test]
async fn custom_headers_reach_the_transport_with_their_values() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200);
    let mut draft = Draft::from_literal(Method::GET, "https://example.test/items");
    draft.header("X-Request-Id", &[Piece::Lit("request-123")]);
    draft.header_value(
        "x-label",
        "labels",
        ["North West", "south=2; priority=high"],
    );

    assert_eq!(
        prepare(&script, draft)?.send().await?.status(),
        StatusCode::OK
    );
    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests
            .first()
            .and_then(|request| request.header("x-request-id")),
        Some("request-123")
    );
    let labels: Vec<_> = requests
        .iter()
        .flat_map(|request| request.headers().get_all("x-label"))
        .map(|value| value.as_bytes())
        .collect();
    assert_eq!(
        labels,
        ["North West".as_bytes(), "south=2; priority=high".as_bytes()]
    );
    Ok(())
}

#[tokio::test]
async fn base_trailing_slash_is_normalized_when_joining_a_path() -> Result<(), Error> {
    let script = Script::new();
    for base in [
        "https://example.test/api/v1",
        "https://example.test/api/v1/",
    ] {
        script.answer(200);
        let mut draft = Draft::from_literal(Method::GET, base);
        draft.literal_path(&["items", "42"]);
        assert_eq!(
            prepare(&script, draft)?.send().await?.status(),
            StatusCode::OK
        );
    }

    let requests = script.requests();
    let paths: Vec<_> = requests
        .iter()
        .map(|request| request.url().path())
        .collect();
    assert_eq!(paths, ["/api/v1/items/42", "/api/v1/items/42"]);
    Ok(())
}
