#[derive(Clone)] struct NotSer;
concord_api::api! { client C { base "https://span.test"; GET get() {
query { "key" = NotSer; }
} } }
fn main() {}
