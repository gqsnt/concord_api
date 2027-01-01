#[derive(Clone)] struct NotSer;
concord_api::api! { client C { base "https://span.test"; POST get(value:NotSer) {
body concord_api::json { value; }
} } }
fn main() {}
