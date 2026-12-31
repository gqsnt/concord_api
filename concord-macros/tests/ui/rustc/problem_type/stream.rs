use concord_api::read::{RecordFail, RecordStream, Sse, SseEvent, Step};
#[derive(serde::Deserialize)] pub struct Problem;
#[derive(serde::Deserialize)] pub struct Other;
fn event(event: SseEvent) -> Result<Step<String>, RecordFail<Other>> { Ok(Step::Next(event.data)) }
concord_api::api! { client C { base "https://c.test"; problem Problem read concord_api::Json;
GET e() -> RecordStream<String, concord_api::Error<Other>> { read Sse::new(64).try_map(event).until_end_of_body(); } } }
fn main() {}
