concord_api::api! { client C { base "https://span.test"; read concord_api::Json; GET get() -> Vec<u32> {
paginate 42;
} } }
fn main() {}
