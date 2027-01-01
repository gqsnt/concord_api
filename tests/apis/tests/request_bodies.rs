//! What the descriptions and the recipes put on the wire: forms, JSON lines, keys and redirects.
#![allow(dead_code, clippy::unwrap_used, clippy::indexing_slicing)]

use concord_testkit::Script;

#[path = "recipes/empty_body.rs"]
mod empty_body;
#[path = "recipes/gzip.rs"]
mod gzip;
#[path = "recipes/write_key.rs"]
mod key;
#[path = "recipes/query.rs"]
mod query;
#[path = "recipes/redirect.rs"]
mod redirect;

#[tokio::test(start_paused = true)]
async fn stripe_uses_the_shipped_form_with_expansion_metadata_and_unit_variants() {
    use apis::stripe::{CollectionMethod, CustomerId, Stripe};
    let script = Script::new();
    script.answer(204);
    script.answer(204);
    let stripe = Stripe::new("PRIVATE_API_KEY").with_transport(script.clone());
    stripe
        .customers()
        .create("order-key")
        .email("ada@example.com")
        .metadata(std::collections::BTreeMap::from([(
            "order".into(),
            "7781".into(),
        )]))
        .expand(["customer"])
        .send_raw()
        .await
        .unwrap();
    stripe
        .invoices()
        .create(CustomerId::from("cus_1"), "invoice-key")
        .collection_method(CollectionMethod::SendInvoice)
        .send_raw()
        .await
        .unwrap();
    let requests = script.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests
            .iter()
            .map(|request| request.info().number())
            .collect::<Vec<_>>(),
        [1, 1]
    );
    assert_eq!(
        requests[0].body().unwrap(),
        b"expand%5B0%5D=customer&email=ada%40example.com&metadata%5Border%5D=7781"
    );
    assert_eq!(
        requests[1].body().unwrap(),
        b"customer=cus_1&collection_method=send_invoice"
    );
    assert_eq!(requests[0].header("idempotency-key"), Some("order-key"));
    assert_eq!(requests[1].header("idempotency-key"), Some("invoice-key"));
}

#[tokio::test(start_paused = true)]
async fn elasticsearch_uses_bounded_json_lines_without_changing_action_records() {
    use apis::elasticsearch::Elasticsearch;
    let script = Script::new();
    script.answer(204);
    let api = Elasticsearch::new(
        "https://search.test".parse::<concord_api::Base>().unwrap(),
        "PRIVATE_API_KEY",
    )
    .with_transport(script.clone());
    api.bulk(vec![
        serde_json::json!({"index":{"_id":"42"}}),
        serde_json::json!({"title":"Dune"}),
    ])
    .send_raw()
    .await
    .unwrap();
    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].info().number(), 1);
    assert_eq!(
        requests[0].body().unwrap(),
        b"{\"index\":{\"_id\":\"42\"}}\n{\"title\":\"Dune\"}\n"
    );
    assert_eq!(
        requests[0].header("content-type"),
        Some("application/x-ndjson")
    );
    let too_large = api
        .bulk(vec![serde_json::json!("x".repeat(10 * concord_api::MIB))])
        .send_raw()
        .await
        .unwrap_err();
    assert_eq!(too_large.kind(), concord_api::error::Kind::Build);
    assert_eq!(too_large.tries(), 0);
    assert!(matches!(
        concord_api::JsonLinesError::find(&too_large),
        Some(concord_api::JsonLinesError::TooLarge)
    ));
    assert_eq!(script.requests().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn uuid_is_stable_across_attempts_and_fresh_for_a_second_call() {
    let script = Script::new();
    script.answer(503);
    script.answer(204);
    script.answer(204);
    let api = key::Payments::new()
        .with_transport(script.clone())
        .with_retry(concord_api::Retry::standard());
    api.create(100).await.unwrap();
    api.create(100).await.unwrap();
    let requests = script.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests
            .iter()
            .map(|request| request.info().number())
            .collect::<Vec<_>>(),
        [1, 2, 1]
    );
    let keys: Vec<_> = requests
        .iter()
        .map(|request| request.header("idempotency-key").unwrap())
        .collect();
    assert_eq!(keys[0], keys[1]);
    assert_ne!(keys[1], keys[2]);
    for key in keys {
        let uuid = uuid::Uuid::parse_str(key).unwrap();
        assert_eq!(uuid.get_version_num(), 4);
        assert_eq!(uuid.to_string(), key);
    }
}

#[tokio::test(start_paused = true)]
async fn redirect_uses_a_second_credential_free_description_after_an_allowlist() {
    let script = Script::new();
    let location = "https://bucket.downloads.example.com/file?sig=%2f+&x=1&x=2";
    script.answer(302).header("location", location);
    script.answer(200).body("file");
    let api = redirect::Archives::new("PRIVATE_API_KEY").with_transport(script.clone());
    let response = api.download(7).send_raw().await.unwrap();
    assert_eq!(script.requests().len(), 1);
    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let url = concord_api::reqwest::Url::parse(&location).unwrap();
    assert_eq!(url.scheme(), "https");
    assert_eq!(url.port_or_known_default(), Some(443));
    assert!(url.host_str().unwrap().ends_with(".downloads.example.com"));
    let origin: concord_api::Base = url.origin().ascii_serialization().parse().unwrap();
    drop(response);
    let downloads = redirect::Downloads::new(origin).with_transport(script.clone());
    let mut body = concord_api::transfer::at(downloads.fetch(), &location)
        .unwrap()
        .await
        .unwrap();
    assert_eq!(body.try_next().await.unwrap().unwrap(), "file");
    assert!(body.try_next().await.unwrap().is_none());
    let requests = script.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests
            .iter()
            .map(|request| request.info().number())
            .collect::<Vec<_>>(),
        [1, 1]
    );
    assert_eq!(
        requests[0].header("authorization"),
        Some("Bearer PRIVATE_API_KEY")
    );
    assert_eq!(requests[1].header("authorization"), None);
    assert_eq!(requests[1].url().as_str(), location);
    let error = concord_api::transfer::at(downloads.fetch(), "https://internal.test/file")
        .unwrap()
        .await
        .unwrap_err();
    assert_eq!(error.kind(), concord_api::error::Kind::Build);
    assert_eq!(error.tries(), 0);
    assert_eq!(script.requests().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn drive_session_urls_keep_their_query_and_call_error_type() {
    use apis::drive::{send_chunk, DriveSessions};
    use concord_api::error::Kind;
    use concord_api::transfer::TransferError;
    use std::error::Error as _;

    let script = Script::new();
    script.answer(308).read_upload();
    script.answer(404).read_upload();
    script.answer(503).read_upload();
    let sessions = DriveSessions::new().with_transport(script.clone());
    let url = "https://www.googleapis.com/upload/drive/v3/files?upload_id=a%2fb&x=1&x=2";
    let body = || concord_api::Body::new("abc", "application/octet-stream");

    let error = send_chunk(&sessions, "/relative", "bytes 0-2/6", body())
        .await
        .unwrap_err();
    assert_eq!(error.kind(), Kind::Build);
    assert!(matches!(
        error.source().unwrap().downcast_ref(),
        Some(TransferError::NotAbsolute)
    ));
    assert!(script.requests().is_empty());

    assert!(!send_chunk(&sessions, url, "bytes 0-2/6", body())
        .await
        .unwrap());
    for status in [404, 503] {
        let error = send_chunk(&sessions, url, "bytes 0-2/6", body())
            .await
            .unwrap_err();
        assert_eq!(error.kind(), Kind::Refused);
        assert!(error.is_status(status));
    }
    let requests = script.requests();
    assert_eq!(requests.len(), 3);
    for request in requests {
        assert_eq!(request.url().as_str(), url);
        assert_eq!(request.header("content-range"), Some("bytes 0-2/6"));
        assert!(request.header("authorization").is_none());
    }
}
