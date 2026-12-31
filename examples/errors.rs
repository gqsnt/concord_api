//! What can go wrong with a call, and how to tell the cases apart.
//!
//! `cargo run -p examples --example errors` (no network)

use concord_api::error::Kind;
use concord_api::transport::TransportError;
use concord_api::{fake, reply, Json};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Repository {
    full_name: String,
}

/// The body of GitHub's errors.
#[derive(Debug, Deserialize)]
struct Problem {
    message: String,
}

concord_api::api! {
    client Github {
        base "https://api.github.com";
        headers { "user-agent" = "concord-example"; }
        read Json;
        problem Problem;

        GET repo(owner: String, name: String) -> Repository {
            path "repos/{owner}/{name}";
        }
    }
}

/// Every endpoint of the client fails with this one type.
fn explain(error: &github::Error) -> String {
    match error.kind() {
        Kind::Refused => match error.problem() {
            Some(problem) => format!("GitHub said no: {}", problem.message),
            None => "refused, without the body that GitHub documents".into(),
        },
        Kind::Transport if error.is_timeout() => "no answer in time".into(),
        Kind::Transport => "the network failed".into(),
        Kind::Mismatch => "a success that does not have the documented shape".into(),
        Kind::Build => "the request could not be built, so nothing was sent".into(),
        _ => "something else".into(),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let github = Github::new().with_transport(fake(|request| match request.url().path() {
        "/repos/me/app" => Ok(reply(200, r#"{"full_name":"me/app"}"#)),
        "/repos/me/broken" => Ok(reply(200, r#"{"full_name":7}"#)),
        "/repos/me/offline" => Err(TransportError::connect()),
        _ => Ok(reply(404, r#"{"message":"Not Found"}"#)),
    }));

    for name in ["app", "gone", "broken", "offline", ".."] {
        match github.repo("me", name).await {
            Ok(repo) => println!("{name}: found {}", repo.full_name),
            // The message names the endpoint and never prints a value of the request.
            Err(error) => println!("{name}: {}\n    {error}", explain(&error)),
        }
    }
}
