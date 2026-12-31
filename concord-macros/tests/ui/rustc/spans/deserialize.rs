pub struct Record;
concord::api! {
    pub client Api {
        base "https://example.test";
        read concord::Json;
        GET list() -> Record;
    }
}
fn main() {}
