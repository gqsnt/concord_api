//! Checks the configured byte limits exposed by the whole-body readers.

#[cfg(feature = "json")]
use concord_extras::read::Json;
use concord_extras::read::{Binary, Text};

#[cfg(feature = "json")]
#[test]
fn json_reports_its_configured_byte_limit() {
    const DEFAULT_LIMIT: Option<usize> = Json.max_bytes();

    assert_eq!(DEFAULT_LIMIT, None);
    assert_eq!(Json::default().max_bytes(), None);
    assert_eq!(Json.limit(1024).max_bytes(), Some(1024));
}

#[test]
fn text_reports_its_configured_byte_limit() {
    const DEFAULT_LIMIT: Option<usize> = Text.max_bytes();

    assert_eq!(DEFAULT_LIMIT, None);
    assert_eq!(Text::default().max_bytes(), None);
    assert_eq!(Text.limit(2048).max_bytes(), Some(2048));
}

#[test]
fn binary_reports_its_configured_byte_limit() {
    const DEFAULT_LIMIT: Option<usize> = Binary.max_bytes();

    assert_eq!(DEFAULT_LIMIT, None);
    assert_eq!(Binary::default().max_bytes(), None);
    assert_eq!(Binary.limit(0).max_bytes(), Some(0));
}
