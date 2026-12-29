//! Integration tests for the API key header helper.

use concord_core::Secret;
use concord_extras::api_key;

#[test]
fn api_key_prefixes_the_key() {
    assert_eq!(&*api_key("ApiKey", "abc123").expose(), "ApiKey abc123");
    assert_eq!(&*api_key("Token", Secret::new("xyz")).expose(), "Token xyz");
}

#[test]
fn api_key_with_empty_prefix_passes_the_key_through() {
    assert_eq!(&*api_key("", "abc123").expose(), "abc123");

    let key = Secret::new("first");
    let value = api_key("", &key);
    key.replace("second");
    assert_eq!(&*value.expose(), "second");
}

#[test]
fn api_key_redacts_the_key_in_debug_output() {
    let key = "example-private-key";
    for prefix in ["ApiKey", "Token", ""] {
        let debug = format!("{:?}", api_key(prefix, key));
        assert!(!debug.contains(key));
        assert_eq!(debug, "Secret(…)");
    }
}
