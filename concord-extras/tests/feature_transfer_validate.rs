//! Integration tests for pre-flight validation of returned transfer URLs.

use concord_extras::transfer::is_valid_url;

#[test]
fn accepts_http_and_https_urls_with_queries_and_ports() {
    for url in [
        "http://uploads.test:8080/object?part=1&part=2",
        "https://uploads.test:8443/object?sig=%2f+&name=a%23b",
    ] {
        assert!(is_valid_url(url), "expected to accept {url:?}");
    }
}

#[test]
fn rejects_invalid_returned_urls() {
    for url in [
        "",
        "/object?part=1",
        "//uploads.test/object",
        "https://uploads.test/object#x",
        "https://user:pass@uploads.test/object",
        "ftp://uploads.test/object",
        "file:///tmp/object",
        "https://UPLOADS.test/object",
        "https://uploads.test:443/object",
        "https://uploads.test/a/../object",
    ] {
        assert!(!is_valid_url(url), "expected to reject {url:?}");
    }
}
