//! Two resource modules, one client and one transport.
mod client;
mod issues;
mod repos;

pub use client::{github, Github};
use concord_testkit::Script;

#[tokio::test]
async fn shared_client() -> github::Result<()> {
    let script = Script::new();
    script
        .on("GET", "/repos/me/app/issues")
        .answer(200)
        .body("[42]");
    script
        .on("GET", "/issues/7")
        .answer(403)
        .body(r#"{"reason":"closed"}"#);
    let sdk = Github::new().token("abc").with_transport(script.clone());
    let call: github::Call<repos::github::repos::List> = sdk.repos("me", "app").list().page(2);
    assert_eq!(call.send().await?, [42]);
    let error: github::Error = sdk.issue(7).await.unwrap_err();
    assert_eq!(error.problem().unwrap().reason, "closed");
    let public = sdk.public_asset().request()?;
    assert_eq!(public.url().host_str(), Some("assets.test"));
    assert!(!public.headers().contains_key("authorization"));
    let requests = script.requests();
    assert_eq!(requests[0].header("x-sequence"), Some("0"));
    assert_eq!(requests[1].header("x-sequence"), Some("1"));
    assert_eq!(requests[1].header("x-preview"), Some("yes"));
    assert_eq!(requests[0].query(), Some("format=wide&page=2"));
    assert_eq!(
        requests[0].header("accept"),
        Some("application/vnd.test+json")
    );
    assert_eq!(requests[1].header("accept"), Some("application/json"));
    assert_eq!(requests[0].info().endpoint(), "github.repos.list");
    for request in &requests {
        assert_eq!(request.url().host_str(), Some("api.test"));
        assert_eq!(request.header("authorization"), Some("Bearer abc"));
        assert!(request.headers()["authorization"].is_sensitive());
    }
    Ok(())
}
