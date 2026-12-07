//! GA integration tests for headers and bodies on the socket-free Script transport.

use std::error::Error;

use bytes::Bytes;
use concord_core::reqwest::{Request, Url};
use concord_core::transport::{Transport, TryInfo};
use concord_testkit::Script;
use http::header::SET_COOKIE;
use http::{HeaderMap, HeaderValue, Method, StatusCode};

#[tokio::test(start_paused = true)]
async fn repeated_response_headers_preserve_separate_values() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    let first = "theme=dark; Path=/";
    let second = "session=abc; Expires=Wed, 21 Oct 2037 07:28:00 GMT; HttpOnly";
    script
        .answer(200)
        .header("set-cookie", first)
        .header("Set-Cookie", second);

    let request = Request::new(Method::GET, Url::parse("https://api.test/profile")?);
    let response = script.send(request, TryInfo::new("profile.get", 1)).await?;

    assert_eq!(response.status(), StatusCode::OK);
    let cookies: Vec<_> = response.headers().get_all(SET_COOKIE).iter().collect();
    assert_eq!(
        cookies,
        [
            &HeaderValue::from_static(first),
            &HeaderValue::from_static(second),
        ]
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn request_history_preserves_query_and_custom_headers() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(204);
    let url = "https://api.test/items?tag=a%2Fb&tag=c+d&empty=";
    let mut headers = HeaderMap::new();
    headers.append("x-filter", HeaderValue::from_static("active"));
    headers.append("x-filter", HeaderValue::from_static("archived"));
    headers.insert("x-request-id", HeaderValue::from_static("items-42"));
    let mut request = Request::new(Method::GET, Url::parse(url)?);
    *request.headers_mut() = headers.clone();

    script.send(request, TryInfo::new("items.list", 1)).await?;

    let history = script.requests();
    let [recorded] = history.as_slice() else {
        return Err(format!("expected one recorded request, got {history:?}").into());
    };
    assert_eq!(recorded.url().as_str(), url);
    assert_eq!(recorded.headers(), &headers);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn empty_and_binary_bodies_round_trip_byte_for_byte() -> Result<(), Box<dyn Error>> {
    let url = Url::parse("https://api.test/data")?;
    let binary = Bytes::from((u8::MIN..=u8::MAX).collect::<Vec<_>>());
    for body in [Bytes::new(), binary] {
        let script = Script::new();
        script.answer(200).body(body.clone());
        let mut request = Request::new(Method::POST, url.clone());
        *request.body_mut() = Some(body.clone().into());

        let response = script.send(request, TryInfo::new("data.send", 1)).await?;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.bytes().await?, body);
        let history = script.requests();
        let [recorded] = history.as_slice() else {
            return Err(format!("expected one recorded request, got {history:?}").into());
        };
        assert_eq!(recorded.body(), Some(body.as_ref()));
    }
    Ok(())
}
