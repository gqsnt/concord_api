Concord in an application: complete answers to common questions.

# Share a client in an `axum` application

A client is `Clone + Send + Sync`, and its clones share one connection pool. Build it once, when the
application starts, and put it in the state. Convert its error in one place, so that handlers use
`?`:

```toml
[dependencies]
axum = "0.8"
```

```rust,no_run
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{routing::get, Router};
use std::{sync::Arc, time::Duration};
# use concord_api::Json;
# #[derive(serde::Deserialize)] pub struct Repository { pub stargazers_count: u64 }
# concord_api::api! { pub client Github { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; }
#     GET repo(owner: String, name: String) -> Repository { path "repos/{owner}/{name}"; } } }

struct AppState {
    github: Github,
    // a database pool, settings, …
}

struct AppError(github::Error);

impl From<github::Error> for AppError {
    fn from(error: github::Error) -> Self { AppError(error) }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        if self.0.is_status(404) {
            return StatusCode::NOT_FOUND.into_response();
        }
        eprintln!("{}", self.0); // or `tracing::warn!`: the text holds no secret
        let status = if self.0.is_timeout() { StatusCode::GATEWAY_TIMEOUT } else { StatusCode::BAD_GATEWAY };
        status.into_response()
    }
}

async fn stars(
    State(app): State<Arc<AppState>>,
    Path((owner, name)): Path<(String, String)>,
) -> Result<String, AppError> {
    let repository = app.github.repo(owner, name).await?;
    Ok(repository.stargazers_count.to_string())
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let github = Github::new().with_timeout(Duration::from_secs(10));
    let app = Router::new()
        .route("/stars/{owner}/{name}", get(stars))
        .with_state(Arc::new(AppState { github }));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app).await
}
```

When a browser goes away, `axum` drops the handler, and the call with it: no further attempt starts.

# Put the error of a client in your own

Every endpoint of a client fails with one type, so an application error needs one variant for each
client. With `thiserror`:

```rust
# concord_api::api! { pub client Github { base "https://api.github.com"; headers { "user-agent" = "my-app"; }
#     GET zen() -> String { path "zen"; read concord_api::Text; } } }
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("GitHub: {0}")]
    Github(#[from] github::Error),
    #[error("cannot write the report")]
    Report(#[from] std::io::Error),
}

pub async fn sync(github: &Github) -> Result<(), SyncError> {
    let motto = github.zen().await?;
    std::fs::write("motto.txt", motto)?;
    Ok(())
}
# fn main() {}
```

With `anyhow`, `?` works as it is, and the type can be found again:

```rust
use anyhow::Context;
# use concord_api::{fake, reply};
# concord_api::api! { pub client Github { base "https://api.github.com"; headers { "user-agent" = "my-app"; }
#     GET zen() -> String { path "zen"; read concord_api::Text; } } }

async fn motto(github: &Github) -> anyhow::Result<String> {
    github.zen().await.context("reading the motto")
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
# let github = Github::new().with_transport(fake(|_| Ok(reply(503, ""))));
let error = motto(&github).await.unwrap_err();
let busy = error.downcast_ref::<github::Error>().is_some_and(|e| e.is_status(503));
assert!(busy);
# }
```

The type parameter of `github::Error` is the `problem` of the client. It must be
`Send + Sync + 'static` for either crate, which any plain struct is.

# OAuth2 with client credentials

Two clients: one for the identity server, and one for the API, with the feature `auth`.
[`Renewed`](crate::auth::Renewed) asks for a token when it needs one, once for all the calls that
wait for it:

```rust
use concord_api::auth::{after_401, AccessToken, Renewed};
use concord_api::{form, Base, Json, Retry, Secret};
use std::time::Duration;
# #[derive(serde::Deserialize)] pub struct Report { pub title: String }

#[derive(serde::Deserialize)]
struct Granted { access_token: String, expires_in: u64 }

concord_api::api! {
    client Identity(client_id: String, client_secret: Secret) {
        base "https://login.example.com";
        read Json;
        POST token(scope: String) -> Granted {
            path "oauth/token";
            body form {
                "grant_type" = "client_credentials";
                "client_id" = client.client_id;
                "client_secret" = client.client_secret;
                scope;
            }
        }
    }
}

concord_api::api! {
    pub client Reports {
        base "https://api.example.com";
        read Json;
        GET latest() -> Report { path "reports/latest"; }
    }
}

fn connect(client_id: &str, client_secret: Secret) -> Result<Reports, Box<dyn std::error::Error>> {
    let identity = Identity::new(client_id, client_secret).with_timeout(Duration::from_secs(10));
    let origin: Base = "https://api.example.com".parse()?;

    let credential = Renewed::new(&origin, move || {
        let identity = identity.clone();
        async move {
            let granted = identity.token("reports.read").await?;
            AccessToken::expires_in(granted.access_token, Duration::from_secs(granted.expires_in))
        }
    })
    .early_by(Duration::from_secs(60)); // renewed beside the calls, before it expires

    Ok(Reports::new()
        .with_middleware(credential)
        .with_retry(Retry::standard().when(after_401)))
}
# fn main() { connect("app", Secret::new("s")).unwrap(); }
```

# OAuth2 with a refresh token that changes

Some servers replace the *refresh* token at each use, and refuse the old one. Losing one answer then
locks the account out, so the new pair has to be saved before it is used.
[`Rotating`](crate::auth::Rotating), with the feature `rotating`, does this in the right order. You
supply three things:

1. **A store**, a type that implements [`CredentialStore`](crate::auth::CredentialStore) over a file or
   a row of a database. It saves a marker before each exchange, and the new pair after it.
2. **An exchange**, a function that sends the refresh token to the identity server and returns a
   [`TokenPair`](crate::auth::TokenPair). Map its error with
   [`RenewalError::from_call`](crate::auth::RenewalError::from_call), so that a server that could not be
   reached costs nothing.
3. **A task** that polls the driver, for as long as the client lives. Concord starts none.

The page of [`Rotating`](crate::auth::Rotating) has a whole program with a store on disk. The first
authorization, in which a person signs in, is not part of Concord: use a crate for that flow, and
save the pair it returns.

# Move from `reqwest` one endpoint at a time

A handwritten call usually looks like this:

```rust,no_run
# use concord_api::reqwest;
# #[derive(serde::Deserialize)] struct Repository { stargazers_count: u64 }
async fn repository(http: &reqwest::Client, token: &str, owner: &str, name: &str)
    -> Result<Repository, reqwest::Error>
{
    let url = format!("https://api.github.com/repos/{owner}/{name}");
    let response = http.get(url)
        .header("user-agent", "my-app")
        .bearer_auth(token)
        .send().await?
        .error_for_status()?;
    Ok(serde_json::from_slice(&response.bytes().await?).expect("documented shape"))
}
```

Nothing has to move at once. Describe one endpoint, and send it through the `reqwest::Client` that
the rest of the program uses, with the same pool, proxy and TLS settings:

```rust
use concord_api::{reqwest, Json, Secret};
# #[derive(serde::Deserialize)] pub struct Repository { pub stargazers_count: u64 }

concord_api::api! {
    pub client Github(token: Secret) {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; "authorization" = "Bearer {token}"; }
        read Json;

        GET repository(owner: String, name: String) -> Repository { path "repos/{owner}/{name}"; }
    }
}

fn connect(http: reqwest::Client, token: Secret) -> Github {
    Github::new(token).with_transport(http)
}
# fn main() {}
```

What changes, and what to check:

| | `reqwest` | Concord |
|---|---|---|
| Status outside `2xx` | A response, until `error_for_status` | An error, until a `status` arm says otherwise |
| Timeout | None | Ends after 30 seconds of silence |
| Redirects | Follows up to ten | None with its own transport. A `reqwest::Client` that you pass keeps its own policy |
| `{owner}` with a `/` in it | Changes the path | Encoded, and stays one segment |
| The token | A `String` | A `Secret`, which nothing prints |

Two methods help on the way. `call.request()?` gives the `reqwest::Request`, for code that sends its
own. `call.send_raw().await?` gives the `reqwest::Response`, for code that reads its own. The types are
those of [`concord_api::reqwest`](crate::reqwest), so both sides need the same `0.13` release.

# Download a file that is behind a redirect

GitHub answers a request for an archive with a `302` to another host. Allow it on that call, and
write the bytes as they arrive:

```toml
[dependencies]
tokio = { version = "1", features = ["fs", "io-util", "macros", "rt-multi-thread"] }
```

```rust,no_run
use concord_api::{read::Stream, ByteStream};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

concord_api::api! {
    client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }

        /// Answers with a redirect: allow one with `with_redirects`.
        GET zipball(owner: String, name: String) -> ByteStream {
            path "repos/{owner}/{name}/zipball";
            read Stream;
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut archive = Github::new()
        .zipball("tokio-rs", "mini-redis")
        .with_redirects(1)
        .with_timeout(Duration::from_secs(300))
        .await?;

    let mut file = tokio::fs::File::create("mini-redis.zip").await?;
    while let Some(chunk) = archive.try_next().await? {
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    Ok(())
}
```

A token of the client would not reach the second host: [redirects](crate::guide::resilience#redirects)
carry no credential to another origin.

# Publishing a client as a crate

A description is an ordinary library. A few choices make it pleasant to depend on:

```toml
[package]
name = "acme-client"

[dependencies]
# The application chooses the TLS stack.
concord-api = { version = "1.1", default-features = false, features = ["json"] }
serde = { version = "1", features = ["derive"] }

[features]
default = ["rustls"]
rustls = ["concord-api/rustls"]
native-tls = ["concord-api/native-tls"]

[dev-dependencies]
concord-testkit = "1.1"
tokio = { version = "1", features = ["macros", "rt", "test-util"] }
```

```rust
//! A client for the Acme API.

use concord_api::{Json, Secret};

/// An invoice, as the API returns it.
#[derive(Debug, serde::Deserialize)]
#[non_exhaustive]
pub struct Invoice {
    /// The amount, in cents.
    pub total: u64,
}

/// The body of an error.
#[derive(Debug, serde::Deserialize)]
#[non_exhaustive]
pub struct Problem {
    /// The explanation, in English.
    pub message: String,
}

concord_api::api! {
    /// The Acme API.
    pub client Acme(user_agent: String, key: Secret) {
        base "https://api.acme.example/v1";
        headers { "user-agent" = user_agent; "x-api-key" = key; }
        read Json;
        problem Problem;

        /// One invoice. `None` when there is no such invoice.
        GET invoice(id: String) -> Option<Invoice> {
            path "invoices/{id}";
            status { 404 => None }
        }
    }
}

/// When the Acme API asks to be tried again. Pass it to `with_retry`.
pub fn retry() -> acme::Retry {
    acme::Retry::standard()
}
# fn main() {}
```

- **Leave the caller's choices to the caller.** Timeouts, retries and the transport are settings, so a
  library ships none of them. When the API documents its own retry rule, ship it as a function.
- **Re-export the version you use**, with `pub use concord_api;`. `Secret`, `Retry` and `Http` are part
  of your interface, and callers then need no dependency of their own to name them.
- **Write `///` on the client, the scopes and the endpoints.** It becomes the documentation of the
  generated methods, next to the request that each one sends.
- **Mark your response types `#[non_exhaustive]`**, so that a new field is not a breaking change.
- **An optional input is compatible to add**, because it is a method. A required input is an argument,
  and adding one is a breaking change.

# Where files go

| File | Holds |
|---|---|
| `src/client.rs` or `src/lib.rs` | The client: base, credentials, reader, problem, shared parts. |
| `src/issues.rs`, `src/pulls.rs`, … | One resource each: its types, and `crate::github::extend! { … }`. |
| `src/retry.rs` | The API's own retry rule, when it has one. |
| `tests/` | [Scripted responses](crate::guide::testing), recorded from the real API. |

`extend!` finds the client at the root of the crate, so re-export it there:
`pub use client::{github, Github};`. The chapter on describing an API has
[a complete example](crate::guide::describing#one-client-in-several-files).
