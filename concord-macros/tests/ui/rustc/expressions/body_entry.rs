concord_api::api! { client Leak(key:String) { base "https://api.example.com"; headers { "client"=key; } POST get() { body concord_api::json { "endpoint"=key.len().to_string(); } } } }
fn main() {}
