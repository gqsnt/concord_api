concord_api::api! { client C { base "https://settings.test"; GET get() { retry concord_api::Retry::standard(); } } }
fn main() {}
