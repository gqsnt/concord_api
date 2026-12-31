concord_api::api! { client C(key:concord_api::Secret) { base "https://one.test";
path "{key}";
GET get() { base "https://two.test"; } } }
fn main() {}
