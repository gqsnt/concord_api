//! Failures that a description decides itself: a record that is not expected, and a success
//! that lacks a field.
#![allow(clippy::unwrap_used)]

use concord_api::error::Kind;
use concord_testkit::Script;

use concord_api::read::{RecordFail, RecordStream, Sse, SseEvent, Step};

/// The start and stop events of a message.
#[derive(Debug, PartialEq)]
pub enum MessageEvent {
    /// The start of a message.
    Start,
    /// The last event of a message.
    Stop,
}

/// Reads a message event and identifies the final one.
pub fn message_event(event: SseEvent) -> Result<Step<MessageEvent>, RecordFail<()>> {
    match event.event.as_str() {
        "message_start" => Ok(Step::Next(MessageEvent::Start)),
        "message_stop" => Ok(Step::Last(MessageEvent::Stop)),
        _ => Err(RecordFail::mismatch("unexpected message event")),
    }
}

concord_api::api! {
    client Messages {
        base "https://messages.example.test";
        GET stream() -> RecordStream<MessageEvent, messages::Error> {
            read Sse::new(8192).try_map(message_event).until_last_record();
        }
    }
}

#[derive(Debug)]
enum FinishError {
    Stream(messages::Error),
    StartAlreadyConsumed,
}

impl From<messages::Error> for FinishError {
    fn from(error: messages::Error) -> Self {
        Self::Stream(error)
    }
}

async fn finish(
    mut events: RecordStream<MessageEvent, messages::Error>,
) -> Result<(), FinishError> {
    let mut started = false;
    while let Some(event) = events.try_next().await? {
        started |= event == MessageEvent::Start;
    }
    if started {
        Ok(())
    } else {
        Err(FinishError::StartAlreadyConsumed)
    }
}

use concord_api::{mismatch, Binary, Fail, Json};
use serde::Deserialize;

#[derive(Deserialize)]
struct Ticket {
    upload_url: Option<String>,
    file_id: Option<String>,
}

/// A complete ticket to send a file.
#[derive(Debug)]
pub struct UploadTicket {
    /// Where the bytes go.
    pub url: String,
    /// The ID to pass when completing the upload.
    pub id: String,
}

/// Decodes a ticket and checks the two fields that the next step needs.
pub fn check_ticket(body: concord_api::bytes::Bytes) -> Result<UploadTicket, Fail<()>> {
    let ticket: Ticket = Json::decode(&body).map_err(Fail::from_read)?;
    match (ticket.upload_url, ticket.file_id) {
        (Some(url), Some(id)) => Ok(UploadTicket { url, id }),
        _ => Err(mismatch("the upload ticket is missing its URL or file id")),
    }
}

concord_api::api! {
    client Files {
        base "https://files.example.test";
        GET upload_ticket() -> UploadTicket {
            read Binary;
            status { 2xx { body } => check_ticket(body)? }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_failure_names_its_endpoint_and_keeps_the_response() {
    let script = Script::new();
    script
        .answer(200)
        .header("content-type", "text/event-stream")
        .body("event: message_start\ndata: start\n\nevent: message_stop\ndata: stop\n\n");
    script
        .answer(200)
        .header("content-type", "text/event-stream")
        .body("event: unknown\ndata: private\n\n");
    let messages = Messages::new().with_transport(script.clone());
    let mut events = messages.stream().await.unwrap();
    assert_eq!(events.try_next().await.unwrap(), Some(MessageEvent::Start));
    assert!(matches!(
        finish(events).await,
        Err(FinishError::StartAlreadyConsumed)
    ));
    match finish(messages.stream().await.unwrap()).await {
        Err(FinishError::Stream(error)) => {
            assert_eq!(error.endpoint(), "messages.stream");
            assert_eq!(error.reason(), Some("unexpected message event"));
            assert!(error.is_status(200));
        }
        other => assert!(matches!(other, Err(FinishError::Stream(_)))),
    }
    assert_eq!(script.requests().len(), 2);

    let script = Script::new();
    script.answer(503);
    script
        .answer(200)
        .header("x-trace", "kept")
        .body(r#"{"file_id":"private"}"#);
    let files = Files::new()
        .with_transport(script.clone())
        .with_retry(concord_api::Retry::standard());
    let error = files.upload_ticket().await.unwrap_err();
    assert_eq!(error.kind(), Kind::Mismatch);
    assert_eq!(
        error.reason(),
        Some("the upload ticket is missing its URL or file id")
    );
    assert_eq!(error.endpoint(), "files.upload_ticket");
    assert_eq!(error.tries(), 2);
    assert!(error.is_status(200));
    assert_eq!(error.headers().unwrap().get("x-trace"), Some("kept"));
    assert!(!format!("{error} {error:?}").contains("private"));
    assert_eq!(script.requests().len(), 2);
}
