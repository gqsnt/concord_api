//! GA integration tests for the socket-free Script transport.

use std::error::Error;
use std::time::Duration;

use bytes::Bytes;
use concord_core::error::Class;
use concord_core::reqwest::{Request, Url};
use concord_core::transport::{Transport, TransportError, TryInfo};
use concord_testkit::Script;
use http::{HeaderMap, HeaderValue, Method, StatusCode};
use tokio::time::Instant;

#[tokio::test(start_paused = true)]
async fn delayed_responses_advance_virtual_time_exactly() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    let first_delay = Duration::from_millis(1_250);
    let second_delay = Duration::from_millis(375);
    script.answer(200).after(first_delay);
    script.answer(201).after(second_delay);
    let url = Url::parse("https://api.test/items")?;

    let start = Instant::now();
    let first = script
        .send(
            Request::new(Method::GET, url.clone()),
            TryInfo::new("items.list", 1),
        )
        .await?;
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(Instant::now(), start + first_delay);

    let second = script
        .send(
            Request::new(Method::GET, url),
            TryInfo::new("items.list", 2),
        )
        .await?;
    assert_eq!(second.status(), StatusCode::CREATED);
    assert_eq!(Instant::now(), start + first_delay + second_delay);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_transport_failure_precedes_a_custom_answer() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.fail(TransportError::connect());
    script
        .answer(200)
        .header("content-type", "application/octet-stream")
        .header("x-script-step", "second")
        .body(Bytes::from_static(b"\0\xffanswer"));
    let url = Url::parse("https://api.test/items")?;

    let first = script
        .send(
            Request::new(Method::GET, url.clone()),
            TryInfo::new("items.list", 1),
        )
        .await;
    let error = match first {
        Err(error) => error,
        Ok(response) => {
            return Err(format!("expected a transport failure, got {response:?}").into())
        }
    };
    assert_eq!(error.class(), Class::Connect);
    assert_eq!(script.unused(), 1);

    let answer = script
        .send(
            Request::new(Method::GET, url),
            TryInfo::new("items.list", 2),
        )
        .await?;
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(
        answer.headers().get("content-type"),
        Some(&HeaderValue::from_static("application/octet-stream"))
    );
    assert_eq!(
        answer.headers().get("x-script-step"),
        Some(&HeaderValue::from_static("second"))
    );
    assert_eq!(answer.bytes().await?.as_ref(), b"\0\xffanswer");
    assert_eq!(script.unused(), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn request_history_preserves_order_and_exact_contents() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(201);
    script.answer(204);

    let first_uri = "https://api.test/items?tag=a%2Fb&tag=c";
    let first_body = b"\0\xfforiginal";
    let mut first_headers = HeaderMap::new();
    first_headers.append("x-tag", HeaderValue::from_static("one"));
    first_headers.append("x-tag", HeaderValue::from_static("two"));
    let mut first = Request::new(Method::POST, Url::parse(first_uri)?);
    *first.headers_mut() = first_headers.clone();
    *first.body_mut() = Some(Bytes::from_static(first_body).into());

    let second_uri = "https://api.test/items/42?replace=true";
    let second_body = b"replacement\r\n";
    let mut second_headers = HeaderMap::new();
    second_headers.insert("x-tag", HeaderValue::from_static("three"));
    let mut second = Request::new(Method::PUT, Url::parse(second_uri)?);
    *second.headers_mut() = second_headers.clone();
    *second.body_mut() = Some(Bytes::from_static(second_body).into());

    script.send(first, TryInfo::new("items.create", 1)).await?;
    script
        .send(second, TryInfo::new("items.replace", 1))
        .await?;

    let requests = script.requests();
    let [first, second] = requests.as_slice() else {
        return Err(format!("expected two recorded requests, got {requests:?}").into());
    };
    assert_eq!(first.method(), Method::POST);
    assert_eq!(first.url().as_str(), first_uri);
    assert_eq!(first.headers(), &first_headers);
    assert_eq!(first.body(), Some(first_body.as_slice()));
    assert_eq!(second.method(), Method::PUT);
    assert_eq!(second.url().as_str(), second_uri);
    assert_eq!(second.headers(), &second_headers);
    assert_eq!(second.body(), Some(second_body.as_slice()));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn an_exhausted_script_responds_with_a_diagnostic() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(200);
    let url = Url::parse("https://api.test/items")?;
    let answer = script
        .send(
            Request::new(Method::GET, url.clone()),
            TryInfo::new("items.list", 1),
        )
        .await?;
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(script.unused(), 0);

    let start = Instant::now();
    let exhausted = script
        .send(
            Request::new(Method::GET, url),
            TryInfo::new("items.list", 2),
        )
        .await?;
    assert_eq!(Instant::now(), start);
    assert_eq!(exhausted.status(), 599);
    assert_eq!(
        exhausted
            .error_for_status_ref()
            .err()
            .and_then(|error| error.status()),
        Some(exhausted.status())
    );
    assert_eq!(
        exhausted.text().await?,
        "concord-testkit: nothing scripted for attempt 2 of items.list\n"
    );
    assert_eq!(script.unused(), 0);
    assert_eq!(script.requests().len(), 2);
    Ok(())
}
