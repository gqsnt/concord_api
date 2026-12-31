concord_api::api! {
    pub client Api {
        base "https://example.test";
        read concord_api::Json;
        GET list<T>() -> T;
        scope repos<T> { GET one(); }
        GET opaque(name: impl ToString) { query { name; } }
        GET borrowed() -> &str;
        GET ok();
    }
}
fn main() { let _ = Api::new().ok(); }
