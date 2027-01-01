#![cfg(feature = "auth")]
//! Basic encoding and recovery from rejected access tokens.

use std::error::Error;
use std::time::Duration;

use concord_api::Retry;
use concord_extras::auth::{after_401, AccessToken, Renewed};
use concord_extras::basic;
use concord_testkit::Script;

const TOKEN_LIFETIME: Duration = Duration::from_secs(60);
const TEST_TIMEOUT: Duration = Duration::from_secs(10);

concord_api::api! {
    client ResourceApi {
        base "https://resource.test";
        read concord_api::Text;
        GET resource() -> String { path "resource"; }
    }
}

concord_api::api! {
    client TokenApi {
        base "https://token.test";
        read concord_api::Text;
        POST issue() -> String { path "token"; }
    }
}

fn client(resources: &Script, tokens: &Script) -> Result<ResourceApi, Box<dyn Error>> {
    let base = "https://resource.test".parse()?;
    let issuer = TokenApi::new().with_transport(tokens.clone());
    let auth = Renewed::new(&base, move || {
        let issuer = issuer.clone();
        async move { AccessToken::expires_in(issuer.issue().await?, TOKEN_LIFETIME) }
    })
    .with_token(AccessToken::expires_in("old-token", TOKEN_LIFETIME)?)?;

    Ok(ResourceApi::new()
        .with_transport(resources.clone())
        .with_middleware(auth)
        .with_retry(Retry::none().tries(3).when(after_401)))
}

fn assert_resource_attempts(script: &Script, expected: &[(u32, &str)]) {
    let requests = script.requests();
    let attempts: Vec<_> = requests
        .iter()
        .map(|request| (request.info().number(), request.header("authorization")))
        .collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|&(attempt, header)| (attempt, Some(header)))
        .collect();
    assert_eq!(attempts, expected);
}

#[test]
fn basic_encodes_empty_colon_and_utf8_credentials() {
    for (user, password, expected) in [
        ("user", "", "Basic dXNlcjo="),
        ("user", "part:tail", "Basic dXNlcjpwYXJ0OnRhaWw="),
        ("é", "雪", "Basic w6k66Zuq"),
    ] {
        assert_eq!(&*basic(user, password).expose(), expected);
    }
}

#[tokio::test(start_paused = true)]
async fn after_401_shares_one_refresh_across_concurrent_requests() -> Result<(), Box<dyn Error>> {
    let tokens = Script::new();
    // Keep renewal pending beyond the first-retry jitter so both calls wait on it.
    tokens
        .answer(200)
        .after(Duration::from_secs(3))
        .body("new-token");
    let resources = Script::new();
    // Let both calls send the seeded token before either rejection arrives.
    resources.answer(401).after(Duration::from_secs(1));
    resources.answer(401).after(Duration::from_secs(1));
    resources.answer(200).body("ok");
    resources.answer(200).body("ok");
    let client = client(&resources, &tokens)?;

    let (first, second) = tokio::time::timeout(TEST_TIMEOUT, async {
        tokio::join!(client.resource().send(), client.resource().send())
    })
    .await?;

    assert_eq!(tokens.requests().len(), 1);
    assert_resource_attempts(
        &resources,
        &[
            (1, "Bearer old-token"),
            (1, "Bearer old-token"),
            (2, "Bearer new-token"),
            (2, "Bearer new-token"),
        ],
    );
    assert_eq!(first?, "ok");
    assert_eq!(second?, "ok");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn after_401_stops_when_the_refreshed_token_is_rejected() -> Result<(), Box<dyn Error>> {
    let tokens = Script::new().lenient();
    tokens.answer(200).body("new-token");
    tokens.answer(200).body("unexpected-token");
    let resources = Script::new().lenient();
    resources.answer(401);
    resources.answer(401);
    resources.answer(200).body("unexpected third attempt");
    let client = client(&resources, &tokens)?;

    let result = tokio::time::timeout(TEST_TIMEOUT, client.resource().send()).await?;

    assert!(matches!(result, Err(error) if error.is_status(401) && error.tries() == 2));
    assert_eq!(tokens.requests().len(), 1);
    assert_eq!(resources.unused(), 1);
    assert_resource_attempts(
        &resources,
        &[(1, "Bearer old-token"), (2, "Bearer new-token")],
    );
    Ok(())
}
