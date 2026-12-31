// The wrappers that a return type can have carry the problem of what they wrap, also nested.
use concord_api::read::{Incoming, ReadError, RecordStream};
#[derive(serde::Deserialize)] pub struct Problem;
pub struct Other;
type Boxed = Box<Result<Box<RecordStream<String, concord_api::Error<Other>>>, String>>;
pub struct Mine;
impl concord_api::Reader<Boxed> for Mine {
    async fn read(&self, _: Incoming) -> Result<Boxed, ReadError> { Ok(Box::new(Err(String::new()))) }
}
concord_api::api! { client C { base "https://c.test"; problem Problem read concord_api::Json;
GET e() -> Boxed { read Mine; } } }
fn main() {}
