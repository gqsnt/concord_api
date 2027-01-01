use concord_api::read::{Incoming, ReadError, RecordStream};
#[derive(serde::Deserialize)] pub struct Problem;
pub struct Other;
type Maybe = Box<Option<RecordStream<String, concord_api::Error<Other>>>>;
pub struct Mine;
impl concord_api::Reader<Maybe> for Mine {
    async fn read(&self, _: Incoming) -> Result<Maybe, ReadError> { Ok(Box::new(None)) }
}
concord_api::api! { client C { base "https://c.test"; problem Problem read concord_api::Json;
GET e() -> Maybe { read Mine; } } }
fn main() {}
