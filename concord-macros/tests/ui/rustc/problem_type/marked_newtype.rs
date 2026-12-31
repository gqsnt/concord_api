use concord_api::read::{Incoming, ReadError, RecordStream};
#[derive(serde::Deserialize)] pub struct Problem;
pub struct Other;
pub struct Feed<P>(pub RecordStream<String, concord_api::Error<P>>);
impl<P> concord_api::error::CarriesProblem for Feed<P> { type Problem = P; }
pub struct Mine;
impl concord_api::Reader<Feed<Other>> for Mine {
    async fn read(&self, _: Incoming) -> Result<Feed<Other>, ReadError> { Err(ReadError::wrong_content_type()) }
}
concord_api::api! { client C { base "https://c.test"; problem Problem read concord_api::Json;
GET e() -> Feed<Other> { read Mine; } } }
fn main() {}
