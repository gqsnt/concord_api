//! Tests for the text and binary request body constructors.

use concord_core::bytes::Bytes;
use concord_extras::body::{octets, text};

#[test]
fn text_preserves_utf8_in_a_repeatable_body() {
    let payload = "café 雪\n";
    let body = text(payload.to_owned());

    assert_eq!(body.get_content_type(), Some("text/plain; charset=utf-8"));
    assert_eq!(body.as_bytes(), Some(payload.as_bytes()));
    assert!(body.is_repeatable());
}

#[test]
fn octets_preserves_binary_data_in_a_repeatable_body() {
    let payload = b"\x00\xff\x80\r\n";
    let body = octets(payload.to_vec());

    assert_eq!(body.get_content_type(), Some("application/octet-stream"));
    assert_eq!(body.as_bytes(), Some(payload.as_slice()));
    assert!(body.is_repeatable());
}

#[test]
fn empty_bodies_keep_their_content_types() {
    let empty_text = text("");
    let empty_octets = octets(Bytes::new());

    assert_eq!(
        empty_text.get_content_type(),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(
        empty_octets.get_content_type(),
        Some("application/octet-stream")
    );
    assert_eq!(empty_text.as_bytes(), Some(b"".as_slice()));
    assert_eq!(empty_octets.as_bytes(), Some(b"".as_slice()));
    assert!(empty_text.is_repeatable());
    assert!(empty_octets.is_repeatable());
}
