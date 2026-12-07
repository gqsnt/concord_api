#![cfg(feature = "tower")]
//! GA regression tests for the Tower transport.

use concord_core::error::Class;
use concord_core::http::{self, header, HeaderMap, HeaderValue, StatusCode};
use concord_core::reqwest::{Body, Method, Request, Response};
use concord_core::transport::{Transport, TransportError, TryInfo};
use concord_extras::tower::Tower;
use std::error::Error;
use std::future::{ready, Ready};
use std::io;
use std::task::{Context, Poll};
use tower_service::Service;

type TestResult = Result<(), Box<dyn Error>>;

struct InMemoryService<F>(F);

impl<F, E> Service<Request> for InMemoryService<F>
where
    F: FnMut(Request) -> Result<Response, E>,
{
    type Response = Response;
    type Error = E;
    type Future = Ready<Result<Response, E>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), E>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request) -> Self::Future {
        ready((self.0)(request))
    }
}

#[tokio::test]
async fn tower_passes_the_complete_request_to_the_service() -> TestResult {
    const URI: &str = "https://example.test/items/a%2Fb?tag=one&tag=two";
    const PAYLOAD: &[u8] = b"\x00request\xff";

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.append("x-tag", HeaderValue::from_static("one"));
    headers.append("x-tag", HeaderValue::from_static("two"));

    let mut request = Request::new(Method::PATCH, URI.parse()?);
    *request.headers_mut() = headers.clone();
    *request.body_mut() = Some(PAYLOAD.into());

    let transport = Tower::new(InMemoryService(move |received: Request| {
        assert_eq!(received.method(), Method::PATCH);
        assert_eq!(received.url().as_str(), URI);
        assert_eq!(received.headers(), &headers);
        assert_eq!(received.body().and_then(Body::as_bytes), Some(PAYLOAD));
        Ok::<_, TransportError>(concord_core::reply(204, ""))
    }));

    let response = transport
        .send(request, TryInfo::new("items.update", 1))
        .await?;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    Ok(())
}

#[tokio::test]
async fn tower_maps_the_service_error_and_preserves_its_source() -> TestResult {
    let transport = Tower::new(InMemoryService(|_: Request| {
        Err(io::Error::other("service failed"))
    }));
    let request = Request::new(Method::GET, "https://example.test/items".parse()?);

    let Err(error) = transport.send(request, TryInfo::new("items.get", 1)).await else {
        return Err("Tower returned a response for a failed service call".into());
    };
    assert_eq!(error.class(), Class::Other);
    let source = error
        .source()
        .and_then(|source| source.downcast_ref::<io::Error>())
        .ok_or("Tower lost the original service error")?;
    assert_eq!(source.to_string(), "service failed");
    Ok(())
}

#[tokio::test]
async fn tower_preserves_the_complete_service_response() -> TestResult {
    const PAYLOAD: &[u8] = b"\xffresponse\x00";

    let response = http::Response::builder()
        .status(StatusCode::UNPROCESSABLE_ENTITY)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header("x-detail", "first")
        .header("x-detail", "second")
        .body(PAYLOAD)?;
    let headers = response.headers().clone();
    let transport = Tower::new(InMemoryService(move |_: Request| {
        Ok::<_, TransportError>(response.clone().into())
    }));
    let request = Request::new(Method::GET, "https://example.test/items".parse()?);

    let response = transport
        .send(request, TryInfo::new("items.get", 1))
        .await?;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(response.headers(), &headers);
    assert_eq!(response.bytes().await?.as_ref(), PAYLOAD);
    Ok(())
}
