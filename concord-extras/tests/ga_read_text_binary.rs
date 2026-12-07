//! GA regressions for the whole-body text and binary readers.

use concord::{bytes::Bytes, error::Kind};
use concord_extras::read::{Binary, Text};
use concord_testkit::Script;
use std::error::Error;

const LIMIT: usize = 4;

concord::api! {
    client Readers {
        base "https://readers.test";
        GET text() -> String { read Text; }
        GET binary() -> Bytes { read Binary; }
        GET limited_text() -> String { read Text.limit(LIMIT); }
        GET limited_binary() -> Bytes { read Binary.limit(LIMIT); }
    }
}

#[tokio::test]
async fn text_decodes_utf8_across_body_chunks() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script
        .answer(200)
        .body(Bytes::from_static(b"caf\xc3"))
        .body(Bytes::from_static(b"\xa9"));
    let client = Readers::new().with_transport(script);

    assert_eq!(client.text().await?, "café");
    Ok(())
}

#[tokio::test]
async fn text_rejects_invalid_utf8() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(200).body(Bytes::from_static(b"caf\xff"));
    let client = Readers::new().with_transport(script);

    let error = client.text().await.err().ok_or("accepted invalid UTF-8")?;
    assert_eq!(error.kind(), Kind::Mismatch);
    assert!(error.is_status(200), "{error}");
    assert!(
        error.to_string().contains("could not be decoded"),
        "{error}"
    );
    Ok(())
}

#[tokio::test]
async fn binary_preserves_raw_bytes() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script
        .answer(200)
        .body(Bytes::from_static(b"\0a"))
        .body(Bytes::from_static(b"\xff\0"));
    let client = Readers::new().with_transport(script);

    assert_eq!(client.binary().await?.as_ref(), b"\0a\xff\0");
    Ok(())
}

#[tokio::test]
async fn both_readers_enforce_the_exact_byte_limit() -> Result<(), Box<dyn Error>> {
    const AT_LIMIT: &str = "aé!";
    let script = Script::new();
    for _ in 0..2 {
        script.answer(200).body(AT_LIMIT);
    }
    for _ in 0..2 {
        script.answer(200).body(AT_LIMIT).body("?");
    }
    let client = Readers::new().with_transport(script);

    assert_eq!(client.limited_text().await?, AT_LIMIT);
    assert_eq!(client.limited_binary().await?.as_ref(), AT_LIMIT.as_bytes());

    let text_error = client
        .limited_text()
        .await
        .err()
        .ok_or("Text exceeded its limit")?;
    let binary_error = client
        .limited_binary()
        .await
        .err()
        .ok_or("Binary exceeded its limit")?;
    for error in [text_error, binary_error] {
        assert_eq!(error.kind(), Kind::Mismatch);
        assert!(error.is_status(200), "{error}");
        assert!(error.to_string().contains("size limit"), "{error}");
    }
    Ok(())
}

#[tokio::test]
async fn empty_200_body_decodes_for_both_readers() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(200);
    script.answer(200);
    let client = Readers::new().with_transport(script);

    assert_eq!(client.text().await?, "");
    assert!(client.binary().await?.is_empty());
    Ok(())
}
