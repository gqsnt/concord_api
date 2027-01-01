struct Bad;
concord_api::api! { client C { base "https://span.test";
read Bad;
GET get() -> u32; } }
fn main() {}
