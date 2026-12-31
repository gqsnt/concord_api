//! The status convenience helpers on `Script`.

use std::error::Error;

use bytes::Bytes;
use concord_core::reqwest::{Request, Url};
use concord_core::transport::{Transport, TryInfo};
use concord_testkit::Script;
use http::header::CONTENT_TYPE;
use http::{HeaderValue, Method, StatusCode};

#[tokio::test(start_paused = true)]
async fn no_content_answers_204_with_empty_body() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.no_content();
    assert_eq!(script.unused(), 1);

    let url = Url::parse("https://api.test/items/1")?;
    let response = script
        .send(
            Request::new(Method::DELETE, url),
            TryInfo::new("items.delete", 1),
        )
        .await?;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(response.headers().get(CONTENT_TYPE).is_none());
    assert!(response.bytes().await?.is_empty());
    script.assert_exhausted();
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn created_json_answers_201_with_json_body() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    let body = Bytes::from_static(br#"{"id":7}"#);
    script.created_json(body.clone()).header("x-extra", "yes");

    let url = Url::parse("https://api.test/items")?;
    let response = script
        .send(
            Request::new(Method::POST, url),
            TryInfo::new("items.create", 1),
        )
        .await?;
    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(
        response.headers().get(CONTENT_TYPE),
        Some(&HeaderValue::from_static("application/json"))
    );
    assert_eq!(
        response.headers().get("x-extra"),
        Some(&HeaderValue::from_static("yes"))
    );
    assert_eq!(response.bytes().await?, body);
    script.assert_exhausted();
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn request_count_tracks_recorded_requests() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    assert_eq!(script.request_count(), 0);

    script.no_content();
    script.created_json("{}");
    script.no_content();
    let url = Url::parse("https://api.test/items")?;
    for attempt in 1..=3 {
        let _ = script
            .send(
                Request::new(Method::GET, url.clone()),
                TryInfo::new("items.list", attempt),
            )
            .await;
        assert_eq!(script.request_count(), attempt as usize);
        assert_eq!(script.request_count(), script.requests().len());
    }

    let clone = script.clone();
    assert_eq!(clone.request_count(), 3);
    Ok(())
}
