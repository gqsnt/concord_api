pub struct Record;
concord_api::api! {
    pub client Api {
        base "https://example.test";
        read concord_api::Json;
        GET list() -> Record;
    }
}
fn main() {}
