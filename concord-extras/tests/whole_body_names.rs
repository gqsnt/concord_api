//! An author's trait can use the name of the generated body helper.
#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
trait AuthorBody {
    fn whole_body<B>(&self, _: B) {}
}
impl<T> AuthorBody for T {}

concord_api::api! {
    client Requests {
        base "https://requests.test";
        POST expression(payload: concord_api::Body) { body payload; }
        POST entries(number: u8) { body concord_api::json { number; } }
    }
}

#[test]
fn an_authored_whole_body_method_cannot_replace_a_body_expression() {
    let request = Requests::new()
        .expression(concord_api::Body::from("payload"))
        .request()
        .unwrap();
    assert_eq!(
        request
            .body()
            .and_then(concord_api::reqwest::Body::as_bytes),
        Some(&b"payload"[..])
    );
}

#[test]
fn an_authored_whole_body_method_cannot_replace_a_body_of_entries() {
    let request = Requests::new().entries(7u8).request().unwrap();
    assert_eq!(
        request
            .body()
            .and_then(concord_api::reqwest::Body::as_bytes),
        Some(&br#"{"number":7}"#[..])
    );
}
