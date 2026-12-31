concord_api::api! { client C { base "https://span.test"; POST get() {
body 42;
}
PUT upload(payload?: concord_api::Body) {
body payload;
} } }
fn main() {}
