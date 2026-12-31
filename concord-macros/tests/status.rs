//! Exercise dispatch with real response bodies, without a network transport.
use concord_api::{error::Kind, http, read::Stream, Json, Text};

enum Export {
    File(Box<concord_api::ByteStream>),
    Pending(u32),
    Missing,
}

concord_api::api! {
    client Service {
        base "https://example.test";
        read Json;
        GET export() -> Export {
            status exhaustive {
                200 read Stream { body } => Export::File(Box::new(body)),
                202 read Json { body: job } => Export::Pending(job),
                404 => Export::Missing,
            }
        }
        GET unmatched() -> Export { status exhaustive {} }
        GET fallback() -> String {
            status { 201 read Text { body } => body }
        }
    }
}

concord_api::api! {
    client Plain {
        base "https://example.test";
        scope group {
            status exhaustive { 200 read Text { body } => body }
            GET text() -> String;
        }
    }
}

#[allow(clippy::unwrap_used)]
fn response(status: u16, body: &'static str) -> concord_api::reqwest::Response {
    http::Response::builder()
        .status(status)
        .body(body)
        .unwrap()
        .into()
}

#[tokio::test]
async fn exhaustive_dispatch_does_not_require_a_reader_for_the_enum() {
    let unmatched = Service::new()
        .unmatched()
        .read_response(response(200, ""))
        .await;
    assert!(matches!(unmatched, Err(e) if e.kind() == Kind::Mismatch));
    let call = Service::new().export();
    match call.read_response(response(200, "hello")).await.unwrap() {
        Export::File(mut stream) => assert_eq!(stream.try_next().await.unwrap().unwrap(), "hello"),
        _ => panic!("expected a stream"),
    }
    assert!(matches!(
        call.read_response(response(202, "42")).await,
        Ok(Export::Pending(42))
    ));
    assert!(matches!(
        call.read_response(response(404, "")).await,
        Ok(Export::Missing)
    ));
    for (status, kind) in [(204, Kind::Mismatch), (503, Kind::Refused)] {
        let Err(error) = call.read_response(response(status, "")).await else {
            panic!("unexpected success")
        };
        assert_eq!(error.kind(), kind);
        assert!(error.is_status(status));
    }
}

#[tokio::test]
async fn arm_readers_are_local_and_exhaustiveness_is_inherited() {
    let call = Service::new().fallback();
    assert_eq!(
        call.read_response(response(200, r#""json""#))
            .await
            .unwrap(),
        "json"
    );
    assert_eq!(
        call.read_response(response(201, "plain")).await.unwrap(),
        "plain"
    );
    let text = Plain::new().group().text();
    assert_eq!(text.read_response(response(200, "ok")).await.unwrap(), "ok");
    assert_eq!(
        text.read_response(response(201, ""))
            .await
            .unwrap_err()
            .kind(),
        Kind::Mismatch
    );
}
