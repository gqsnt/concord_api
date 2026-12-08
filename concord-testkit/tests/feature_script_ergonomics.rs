//! Integration tests for scripted responses and request inspection.

use std::error::Error;

use bytes::Bytes;
use concord_core::reqwest::{Request, Url};
use concord_core::transport::{Transport, TryInfo};
use concord_testkit::Script;
use http::header::CONTENT_TYPE;
use http::{HeaderValue, Method, StatusCode};

#[tokio::test(start_paused = true)]
async fn ok_helpers_set_status_content_type_and_body() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.assert_exhausted();

    let text = "café";
    script.ok_text(text).header("x-extra", "text response");
    let json = Bytes::from_static(br#"{"items":[]}"#);
    script.ok_json(json.clone());

    let url = Url::parse("https://api.test/items")?;
    let response = script
        .send(
            Request::new(Method::GET, url.clone()),
            TryInfo::new("items.list", 1),
        )
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(CONTENT_TYPE),
        Some(&HeaderValue::from_static("text/plain; charset=utf-8"))
    );
    assert_eq!(
        response.headers().get("x-extra"),
        Some(&HeaderValue::from_static("text response"))
    );
    assert_eq!(response.bytes().await?.as_ref(), text.as_bytes());
    assert_eq!(script.unused(), 1);

    let response = script
        .send(
            Request::new(Method::GET, url),
            TryInfo::new("items.list", 2),
        )
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(CONTENT_TYPE),
        Some(&HeaderValue::from_static("application/json"))
    );
    assert_eq!(response.bytes().await?, json);
    script.assert_exhausted();
    Ok(())
}

#[test]
#[should_panic(expected = "2 unused scripted attempts")]
fn assert_exhausted_reports_the_remaining_count() {
    let script = Script::new();
    script.ok_text("first");
    script.ok_json("[]");
    script.assert_exhausted();
}

#[tokio::test(start_paused = true)]
async fn recorded_requests_expose_url_parts_and_utf8_bodies() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    let cases = [
        (
            "https://api.test/items/a%2Fb?tag=a%2Fb&tag=c+d#details",
            Some(Bytes::from_static("café".as_bytes())),
        ),
        ("https://api.test/items?", Some(Bytes::from_static(b"\xff"))),
        ("https://api.test/", None),
        ("https://api.test/items", Some(Bytes::new())),
    ];
    for (url, body) in cases {
        script.answer(204);
        let mut request = Request::new(Method::POST, Url::parse(url)?);
        *request.body_mut() = body.map(Into::into);
        script
            .send(request, TryInfo::new("items.submit", 1))
            .await?;
    }

    let requests = script.requests();
    let [text, binary, absent, empty] = requests.as_slice() else {
        return Err(format!("expected four recorded requests, got {requests:?}").into());
    };
    assert_eq!(text.path(), "/items/a%2Fb");
    assert_eq!(text.query(), Some("tag=a%2Fb&tag=c+d"));
    assert_eq!(text.body_text(), Some("café"));
    assert_eq!(binary.query(), Some(""));
    assert_eq!(binary.body(), Some(b"\xff".as_slice()));
    assert_eq!(binary.body_text(), None);
    assert_eq!(absent.path(), "/");
    assert_eq!(absent.query(), None);
    assert_eq!(absent.body_text(), None);
    assert_eq!(empty.body_text(), Some(""));
    Ok(())
}
