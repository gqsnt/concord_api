//! GA regression tests for buffered request body writers.

#[cfg(feature = "json")]
#[test]
fn json_preserves_utf8_and_repeats_escaped_bytes() -> Result<(), concord_core::body::WriteError> {
    let input = std::collections::BTreeMap::from([("note", "café 雪 +&=\"\\\n\t")]);
    let expected = r#"{"note":"café 雪 +&=\"\\\n\t"}"#;

    let first = concord_extras::body::json(&input)?;
    let second = concord_extras::body::json(&input)?;

    assert_eq!(first.get_content_type(), Some("application/json"));
    assert_eq!(first.as_bytes(), Some(expected.as_bytes()));
    assert_eq!(second.get_content_type(), first.get_content_type());
    assert_eq!(second.as_bytes(), first.as_bytes());
    Ok(())
}

#[cfg(feature = "form")]
#[test]
fn form_repeats_percent_encoded_bytes() -> Result<(), concord_core::body::WriteError> {
    let input = [("café +", "雪 &=%+/\n"), ("empty", "")];
    let expected = b"caf%C3%A9+%2B=%E9%9B%AA+%26%3D%25%2B%2F%0A&empty=";

    let first = concord_extras::body::form(input)?;
    let second = concord_extras::body::form(input)?;

    assert_eq!(
        first.get_content_type(),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(first.as_bytes(), Some(expected.as_slice()));
    assert_eq!(second.get_content_type(), first.get_content_type());
    assert_eq!(second.as_bytes(), first.as_bytes());
    Ok(())
}

#[cfg(feature = "gzip-body")]
#[tokio::test]
async fn gzip_request_keeps_media_type_and_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Read as _;

    concord::api! {
        client Compressed {
            base "https://body.test";
            POST send(payload: concord_core::Body) {
                headers { "content-encoding" = "gzip"; }
                body concord_extras::body::gzip(payload);
            }
        }
    }

    let payload = "café 雪\n".repeat(128);
    let script = concord_testkit::Script::new();
    script.answer(204);
    Compressed::new()
        .with_transport(script.clone())
        .send(concord_core::Body::new(payload.clone(), "text/plain"))
        .await?;

    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    let request = requests.first().ok_or("missing gzip request")?;
    assert_eq!(request.header("content-encoding"), Some("gzip"));
    assert_eq!(request.header("content-type"), Some("text/plain"));
    let encoded = request.body().ok_or("missing compressed body")?;
    assert!(encoded.len() < payload.len());

    let mut decoder = flate2::bufread::GzDecoder::new(encoded);
    let mut decoded = Vec::new();
    decoder.read_to_end(&mut decoded)?;
    assert_eq!(decoded, payload.as_bytes());
    assert!(decoder.into_inner().is_empty());
    Ok(())
}
