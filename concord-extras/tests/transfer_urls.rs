//! Returned transfer URLs.

use concord_api::error::Kind;
use concord_api::http::{HeaderMap, HeaderValue, Method};
use concord_api::Body;
use concord_extras::transfer::{at, TransferError};
use concord_testkit::Script;
use std::error::Error;

concord_api::api! {
    client Uploads {
        base "https://uploads.test";
        PUT upload(payload: Body) -> String { body payload; read concord_api::Text; }
    }
}

const PAYLOAD: &[u8] = b"\x00upload\xff";
const CONTENT_TYPE: &str = "application/octet-stream";

async fn assert_origin_rejected(url: &str) -> Result<(), Box<dyn Error>> {
    let script = Script::new().lenient();
    script.answer(200).body("unexpected upload");
    let uploads = Uploads::new().with_transport(script.clone());

    let result = at(uploads.upload(Body::new(PAYLOAD, CONTENT_TYPE)), url)?.await;

    assert!(script.requests().is_empty(), "sent a request to {url}");
    assert_eq!(script.unused(), 1);
    let error = result.err().ok_or("unexpected transfer success")?;
    assert_eq!(error.kind(), Kind::Build);
    assert_eq!(error.tries(), 0);
    Ok(())
}

#[tokio::test]
async fn rejects_https_to_http_downgrade() -> Result<(), Box<dyn Error>> {
    assert_origin_rejected("http://uploads.test/object?sig=returned").await
}

#[tokio::test]
async fn rejects_cross_origin_host() -> Result<(), Box<dyn Error>> {
    assert_origin_rejected("https://other.test/object?sig=returned").await
}

#[test]
fn rejects_embedded_userinfo() {
    let script = Script::new().lenient();
    script.answer(200).body("unexpected upload");
    let uploads = Uploads::new().with_transport(script.clone());

    let result = at(
        uploads.upload(Body::new(PAYLOAD, CONTENT_TYPE)),
        "https://user:password@uploads.test/object?sig=returned",
    );

    assert!(matches!(result, Err(TransferError::ForbiddenUrlPart)));
    assert!(script.requests().is_empty());
    assert_eq!(script.unused(), 1);
}

#[tokio::test]
async fn same_origin_preserves_upload_body_and_headers() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(200).read_upload().body("uploaded");
    let uploads = Uploads::new().with_transport(script.clone());
    let url = "https://uploads.test/bucket/a%2Fb?sig=%2f+&part=1&part=2";
    let mut returned_headers = HeaderMap::new();
    returned_headers.append("x-upload-token", HeaderValue::from_static("first"));
    returned_headers.append("x-upload-token", HeaderValue::from_static("second"));
    let mut expected_headers = returned_headers.clone();
    expected_headers.insert("content-type", HeaderValue::from_static(CONTENT_TYPE));

    let reply = at(uploads.upload(Body::new(PAYLOAD, CONTENT_TYPE)), url)?
        .edit_request(move |request| request.headers_mut().extend(returned_headers.clone()))
        .await?;

    assert_eq!(reply, "uploaded");
    assert_eq!(script.unused(), 0);
    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    let request = requests.first().ok_or("missing upload request")?;
    assert_eq!(request.method(), Method::PUT);
    assert_eq!(request.url().as_str(), url);
    assert_eq!(request.headers(), &expected_headers);
    assert_eq!(request.upload().bytes(), PAYLOAD);
    Ok(())
}
