concord_api::api! { client C { base "https://c.example"; read concord_api::Json; problem (); GET g(); } }
fn main() { let _ = C::new().g().request().unwrap(); }
