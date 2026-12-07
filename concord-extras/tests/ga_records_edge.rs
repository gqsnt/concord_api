//! Socket-free GA regressions for the record readers.

#![cfg(feature = "json")]

use concord_extras::read::{JsonLines, RecordStream, Sse, SseEvent};
use concord_testkit::Script;
use futures_util::TryStreamExt;
use std::error::Error;

concord::api! {
    client RecordsApi {
        base "https://records.test";
        GET json_lines() -> RecordStream<u32> {
            path "json-lines";
            read JsonLines::new(64);
        }
        GET events() -> RecordStream<SseEvent> {
            path "events";
            read Sse::new(128);
        }
    }
}

#[tokio::test]
async fn json_lines_reads_lf_and_crlf_records() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(200).body("1\n2\r").body("\n3\n");

    let client = RecordsApi::new().with_transport(script);
    let records: Vec<_> = client.json_lines().await?.try_collect().await?;
    assert_eq!(records, [1, 2, 3]);
    Ok(())
}

#[tokio::test]
async fn sse_ignores_comments_and_joins_data_lines() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script
        .answer(200)
        .body(": keep-alive\n\ndata: first\n")
        .body(": keep-alive\ndata: second\n\n")
        .body("data: next event\n\n: keep-alive\n\n");

    let client = RecordsApi::new().with_transport(script);
    let data: Vec<_> = client
        .events()
        .await?
        .map_ok(|event| event.data)
        .try_collect()
        .await?;
    assert_eq!(data, ["first\nsecond", "next event"]);
    Ok(())
}

#[tokio::test]
async fn empty_bodies_end_both_record_streams_cleanly() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(200);
    script.answer(200);

    let client = RecordsApi::new().with_transport(script);
    assert!(client.json_lines().await?.try_next().await?.is_none());
    assert!(client.events().await?.try_next().await?.is_none());
    Ok(())
}
