concord_api::api! { client C(key:concord_api::Secret) { base "https://one.test";
headers { "x-key" = key; }
GET get() { base "https://two.test"; } } }
fn main() {}
