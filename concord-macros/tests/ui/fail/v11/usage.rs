concord_api::api! {
    pub client Api(id: u32) {
        base "https://example.test";
        GET owner(id: u32) { query { "k" = client.id; } }
        GET text(id: u32, kind: String) { query { "k" = format!("id:{kind}"); } }
        GET field(name: String, data: String) { query { "k" = data.name; } }
        GET closure(id: u32) { query { "k" = (|id| id)(2); } }
        GET local(id: u32) { query { "k" = { let id = 2; id }; } }
        scope group(id: u32) {
            GET scoped(id: u32) { query { "k" = group.id; } }
        }
    }
}
fn main() {}
