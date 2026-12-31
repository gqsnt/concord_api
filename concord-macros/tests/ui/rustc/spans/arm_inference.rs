concord_api::api! { client C { base "https://span.test"; read concord_api::Json;
GET get() -> u32 {
status { 404 { body } => { let _ = &body; 17 } }
} } }
fn main() {}
