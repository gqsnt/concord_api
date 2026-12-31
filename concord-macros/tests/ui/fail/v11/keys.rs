concord::api! {
    pub client Api {
        base "https://example.test";
        GET search(k: String) {
            query { "metadata[{k}]" = k; }
            headers { "x-{k}" = k; }
        }
        GET wrong() -> String { status exhaustive { 200 read concord::Text => String::new() } }
    }
}
fn main() {}
