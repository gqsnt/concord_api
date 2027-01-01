concord_api::api! { client C { base "https://span.test"; read concord_api::Json; GET get() -> Vec<u32> {
paginate concord_api::by_offset(42u32);
} } }
fn main() {}
