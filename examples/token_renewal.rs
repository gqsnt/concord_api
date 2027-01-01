//! A GitHub App: one client signs in, the other acts with a token that expires after an hour.
//!
//! `cargo run -p examples --example token_renewal` (no network, on a virtual clock)

use concord_api::auth::{after_401, AccessToken, Renewed};
use concord_api::{Base, Json, Retry, Secret};
use concord_testkit::Script;
use serde::Deserialize;
use std::time::Duration;

#[derive(Deserialize)]
struct Installation {
    token: String,
}

#[derive(Debug, Deserialize)]
struct Repositories {
    total_count: u64,
}

concord_api::api! {
    /// Signed in as the app itself.
    client App(jwt: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "concord-example";
            "authorization" = "Bearer {jwt}";
        }
        read Json;

        POST installation_token(id: u64) -> Installation {
            path "app/installations/{id}/access_tokens";
        }
    }
}

concord_api::api! {
    /// Acting on the repositories where the app is installed.
    client Github {
        base "https://api.github.com";
        headers { "user-agent" = "concord-example"; }
        read Json;

        GET repositories() -> Repositories { path "installation/repositories"; }
    }
}

#[tokio::main(flavor = "current_thread", start_paused = true)]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let sign_in = Script::new();
    sign_in.created_json(r#"{"token":"ghs_first"}"#);
    sign_in.created_json(r#"{"token":"ghs_second"}"#);
    let app = App::new("signed.jwt.example").with_transport(sign_in.clone());

    let origin: Base = "https://api.github.com".parse()?;
    let renewed = Renewed::new(&origin, move || {
        let app = app.clone();
        async move {
            let granted = app.installation_token(42).await?;
            AccessToken::expires_in(granted.token, Duration::from_secs(3600))
        }
    })
    .early_by(Duration::from_secs(60));

    let api = Script::new();
    for _ in 0..3 {
        api.ok_json(r#"{"total_count":2}"#);
    }
    let github = Github::new()
        .with_middleware(renewed)
        .with_retry(Retry::standard().when(after_401)) // one more try if the token was revoked
        .with_transport(api.clone());

    // Two calls at once share one sign-in.
    let (first, second) = tokio::join!(github.repositories().send(), github.repositories().send());
    println!(
        "{} repositories",
        first?.total_count.max(second?.total_count)
    );

    // An hour later the token has expired, and the next call renews it first.
    tokio::time::advance(Duration::from_secs(3600)).await;
    github.repositories().await?;

    println!(
        "{} calls, {} sign-ins",
        api.request_count(),
        sign_in.request_count()
    );
    Ok(())
}
