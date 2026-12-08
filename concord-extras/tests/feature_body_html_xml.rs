//! Tests for the HTML and XML request body constructors.

use concord_extras::body::{html, xml};

#[test]
fn html_preserves_utf8_in_a_repeatable_body() {
    let payload = "<p>café 雪</p>\n";
    let body = html(payload.to_owned());

    assert_eq!(body.get_content_type(), Some("text/html; charset=utf-8"));
    assert_eq!(body.as_bytes(), Some(payload.as_bytes()));
    assert!(body.is_repeatable());
    // Reading the bytes again yields the same payload.
    assert_eq!(body.as_bytes(), Some(payload.as_bytes()));
}

#[test]
fn xml_preserves_utf8_in_a_repeatable_body() {
    let payload = "<?xml version=\"1.0\"?><note>雪 &amp; café</note>";
    let body = xml(payload);

    assert_eq!(
        body.get_content_type(),
        Some("application/xml; charset=utf-8")
    );
    assert_eq!(body.as_bytes(), Some(payload.as_bytes()));
    assert!(body.is_repeatable());
    assert_eq!(body.as_bytes(), Some(payload.as_bytes()));
}

#[test]
fn empty_html_and_xml_bodies_keep_their_content_types() {
    let empty_html = html("");
    let empty_xml = xml(String::new());

    assert_eq!(
        empty_html.get_content_type(),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(
        empty_xml.get_content_type(),
        Some("application/xml; charset=utf-8")
    );
    assert_eq!(empty_html.as_bytes(), Some(b"".as_slice()));
    assert_eq!(empty_xml.as_bytes(), Some(b"".as_slice()));
    assert!(empty_html.is_repeatable());
    assert!(empty_xml.is_repeatable());
}
