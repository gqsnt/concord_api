//! Multipart form-data regression tests for the public builder.
#![cfg(feature = "multipart")]

use concord_extras::{multipart, MultipartError};
use std::error::Error as _;

const FIRST_BOUNDARY: &str = "concord-00000000000000000000000000000000";
const SECOND_BOUNDARY: &str = "concord-00000000000000000000000000000001";

#[test]
fn quotes_are_escaped_in_text_and_file_dispositions() -> Result<(), MultipartError> {
    let body = multipart()
        .text("téxt \"; +&%22", "value")
        .file(
            "fïle \"; +&",
            "résumé \"; +&.bin",
            "application/octet-stream",
            vec![0, 255],
        )
        .finish()?;
    let mut expected = format!(
        "--{FIRST_BOUNDARY}\r\n\
         Content-Disposition: form-data; name=\"téxt %22; +&%22\"\r\n\r\n\
         value\r\n\
         --{FIRST_BOUNDARY}\r\n\
         Content-Disposition: form-data; name=\"fïle %22; +&\"; filename=\"résumé %22; +&.bin\"\r\n\
         Content-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    expected.extend_from_slice(&[0, 255]);
    expected.extend_from_slice(format!("\r\n--{FIRST_BOUNDARY}--\r\n").as_bytes());

    assert_eq!(body.as_bytes(), Some(expected.as_slice()));
    Ok(())
}

#[test]
fn zero_byte_file_keeps_its_headers_and_delimiters() -> Result<(), MultipartError> {
    let body = multipart()
        .file("upload", "empty.txt", "text/plain", Vec::<u8>::new())
        .finish()?;
    let expected = format!(
        "--{FIRST_BOUNDARY}\r\n\
         Content-Disposition: form-data; name=\"upload\"; filename=\"empty.txt\"\r\n\
         Content-Type: text/plain\r\n\r\n\
         \r\n--{FIRST_BOUNDARY}--\r\n"
    );

    assert_eq!(body.as_bytes(), Some(expected.as_bytes()));
    Ok(())
}

#[test]
fn buffered_builds_skip_collisions_and_match_the_content_type() -> Result<(), MultipartError> {
    let build = || {
        multipart()
            .file(FIRST_BOUNDARY, "data.txt", "text/plain", SECOND_BOUNDARY)
            .finish()
    };
    let first = build()?;
    let second = build()?;
    let boundary = "concord-00000000000000000000000000000002";
    let content_type = format!("multipart/form-data; boundary={boundary}");
    let expected = format!(
        "--{boundary}\r\n\
         Content-Disposition: form-data; name=\"{FIRST_BOUNDARY}\"; filename=\"data.txt\"\r\n\
         Content-Type: text/plain\r\n\r\n\
         {SECOND_BOUNDARY}\r\n--{boundary}--\r\n"
    );

    assert_eq!(first.__content_type(), Some(content_type.as_str()));
    assert_eq!(first.as_bytes(), Some(expected.as_bytes()));
    assert_eq!(second.__content_type(), first.__content_type());
    assert_eq!(second.as_bytes(), first.as_bytes());
    Ok(())
}

#[test]
fn control_characters_in_disposition_names_are_rejected() {
    let builders = [
        multipart().text("bad\r\nfield", "value"),
        multipart().file("bad\tfield", "data.txt", "text/plain", "data"),
        multipart().file("upload", "bad\0filename", "text/plain", "data"),
    ];

    for builder in builders {
        assert!(matches!(builder.finish(), Err(MultipartError::Name)));
    }
}

#[test]
fn invalid_content_type_returns_a_typed_error_with_its_source() -> Result<(), &'static str> {
    let error = multipart()
        .file(
            "upload",
            "data.txt",
            "text/plain\r\nX-Injected: yes",
            "data",
        )
        .finish()
        .err()
        .ok_or("multipart accepted a content type containing CRLF")?;

    assert!(matches!(error, MultipartError::ContentType(_)));
    assert_eq!(error.to_string(), "invalid multipart content type");
    assert!(error.source().is_some());
    Ok(())
}
