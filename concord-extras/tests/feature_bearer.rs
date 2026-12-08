//! Integration tests for the Bearer authorization header helper.

use concord_core::Secret;
use concord_extras::bearer;

#[test]
fn bearer_formats_the_authorization_value() {
    let value = bearer("example-token");
    assert_eq!(&*value.expose(), "Bearer example-token");
}

#[test]
fn bearer_preserves_empty_and_special_tokens() {
    assert_eq!(&*bearer("").expose(), "Bearer ");

    let value = bearer(Secret::new(" +/._~-== café "));
    assert_eq!(&*value.expose(), "Bearer  +/._~-== café ");
}

#[test]
fn bearer_redacts_the_token_in_debug_output() {
    let token = "example-private-token";
    let value = bearer(token);
    let debug = format!("{value:?}");
    assert!(!debug.contains(token));
    assert_eq!(debug, "Secret(…)");
}
