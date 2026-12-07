//! Socket-free GA regressions for the whole-body JSON reader.

#![cfg(feature = "json")]

use concord::error::{Kept, Kind};
use concord::Error;
use concord_extras::read::Json;
use concord_testkit::Script;
use serde::Deserialize;
use std::error::Error as _;
use std::time::Duration;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Catalog {
    items: Vec<Item>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Item {
    id: u64,
    name: String,
}

concord::api! {
    client Api {
        base "https://catalog.test";
        read Json;

        GET catalog() -> Catalog { path "catalog"; }
        GET limited_catalog() -> Catalog {
            path "catalog";
            read Json.limit(16);
        }
    }
}

async fn read_catalog(body: &'static str) -> Result<Catalog, Error> {
    let script = Script::new();
    script
        .answer(200)
        .header("content-type", "application/json")
        .body(body);
    Api::new().with_transport(script).catalog().await
}

fn mismatch(result: Result<Catalog, Error>) -> std::io::Result<Error> {
    match result {
        Err(error) => {
            assert_eq!(error.kind(), Kind::Mismatch, "{error}");
            assert!(error.is_status(200), "{error}");
            Ok(error)
        }
        Ok(value) => Err(std::io::Error::other(format!(
            "expected a response mismatch, decoded {value:?}"
        ))),
    }
}

#[tokio::test]
async fn valid_nested_json_decodes_cleanly() -> Result<(), Error> {
    let value = read_catalog(r#"{"items":[{"id":42,"name":"tea"}]}"#).await?;
    assert_eq!(
        value,
        Catalog {
            items: vec![Item {
                id: 42,
                name: "tea".into(),
            }],
        }
    );
    Ok(())
}

#[tokio::test]
async fn field_type_mismatch_identifies_the_nested_field() -> std::io::Result<()> {
    let body = r#"{"items":[{"id":42,"name":"tea"},{"id":"wrong","name":"coffee"}]}"#;
    let error = mismatch(read_catalog(body).await)?;

    assert_eq!(
        error.source().map(ToString::to_string).as_deref(),
        Some("items[1].id could not be decoded")
    );
    assert_eq!(error.body(), Some(body.as_bytes()));
    assert_eq!(error.kept(), Some(Kept::Complete));
    let details = error.details().to_string();
    assert!(
        details.contains("expected u64 at line 1 column"),
        "{details}"
    );
    Ok(())
}

#[tokio::test]
async fn truncated_malformed_and_empty_json_report_decode_errors() -> std::io::Result<()> {
    for (body, diagnostic) in [
        (r#"{"items":["#, "EOF while parsing"),
        (r#"{"items":[!]}"#, "expected value"),
        ("", "EOF while parsing"),
    ] {
        let error = mismatch(read_catalog(body).await)?;
        assert_eq!(error.body(), Some(body.as_bytes()));
        assert_eq!(error.kept(), Some(Kept::Complete));
        let details = error.details().to_string();
        assert!(details.contains(diagnostic), "{body:?}: {details}");
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn oversized_announced_body_is_rejected_before_reading(
) -> Result<(), Box<dyn std::error::Error>> {
    let script = Script::new();
    script
        .answer(200)
        .header("content-type", "application/json")
        .declare_length(u64::MAX)
        .stall();
    let api = Api::new().with_transport(script);
    let error =
        mismatch(tokio::time::timeout(Duration::from_secs(1), api.limited_catalog()).await?)?;

    assert!(
        error
            .to_string()
            .contains("the body exceeds the reader's size limit"),
        "{error}"
    );
    assert_eq!(error.body(), None);
    assert_eq!(error.kept(), None);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn unannounced_body_hits_the_limit_midstream() -> Result<(), Box<dyn std::error::Error>> {
    let prefix = r#"{"items":["#;
    let script = Script::new();
    // Both chunks fit individually, but their combined length exceeds the limit.
    script
        .answer(200)
        .header("content-type", "application/json")
        .body(prefix)
        .body(r#"{"id":42,"#)
        .stall();
    let api = Api::new().with_transport(script);
    let error =
        mismatch(tokio::time::timeout(Duration::from_secs(1), api.limited_catalog()).await?)?;

    assert!(
        error
            .to_string()
            .contains("the body exceeds the reader's size limit"),
        "{error}"
    );
    assert_eq!(error.body(), Some(prefix.as_bytes()));
    assert_eq!(error.kept(), Some(Kept::Cut));
    Ok(())
}
