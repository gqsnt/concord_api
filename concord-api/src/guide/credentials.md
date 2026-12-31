Keys, tokens, signatures, and keeping them where they belong.

A credential is a value, placed like any other. What makes it a credential is its type:

```rust
use concord_api::{basic, Json, Secret};
# #[derive(serde::Deserialize)] pub struct User { pub login: String }
# #[derive(serde::Deserialize)] pub struct Authorization { pub id: u64 }

concord_api::api! {
    pub client Github(token: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "my-app";
            "authorization" = "Bearer {token}";
        }
        read Json;

        GET user() -> User { path "user"; }

        /// Uses the app's own credentials instead of the user's token.
        POST check_token(client_id: String, client_secret: Secret, access_token: Secret)
            -> Authorization
        {
            path "applications/{client_id}/token";
            headers { override "authorization" = basic(client_id, client_secret); }
            body concord_api::json { access_token; }
        }
    }
}

# fn main() -> github::Result<()> {
let token = Secret::new("ghp_example");
let github = Github::new(&token);

assert_eq!(format!("{token:?}"), "Secret(…)");
assert!(github.user().request()?.headers()["authorization"].is_sensitive());
# Ok(())
# }
```

A [`Secret`](crate::Secret) is sent on the wire and printed nowhere: not by `Debug`, not in an
error, not in Concord's logs. The header that carries it is marked sensitive.
[`replace`](crate::Secret::replace) changes the text for every client that holds a clone.

A secret stays with the `base` it was written under. When a branch goes to another host, the
description does not compile until that branch writes the entry again or removes it. There is an
example under [a second host](crate::guide::describing#a-second-host).

What you print yourself is yours to guard. A raw `reqwest` request shows its URL and its headers.
`error.details()` hides the headers that usually carry credentials, such as `set-cookie`, and shows
the body.

[`bearer`](crate::bearer), [`basic`](crate::basic) and [`api_key`](crate::api_key) write the usual
header values. For a user name that comes from outside, [`try_basic`](crate::try_basic) refuses
what HTTP Basic cannot carry, such as a colon.

# A token that expires

With the feature `auth`, [`Renewed`](crate::auth::Renewed) is middleware that keeps a current
token on every request. You supply the function that fetches one; calls that need it at the same
moment share a single renewal. A GitHub App renews its installation token this way:

```rust
use concord_api::auth::{after_401, AccessToken, Renewed};
use concord_api::{Base, Json, Retry, Secret};
use std::time::Duration;

#[derive(serde::Deserialize)]
pub struct Installation { token: String }

#[derive(serde::Deserialize)]
pub struct Repositories { pub total_count: u64 }

concord_api::api! {
    /// Signed in as the app itself.
    pub client App(jwt: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "my-app";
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
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;
        GET repositories() -> Repositories { path "installation/repositories"; }
    }
}

# fn build(app: App) -> Result<Github, Box<dyn std::error::Error>> {
let origin: Base = "https://api.github.com".parse()?;
let renewed = Renewed::new(&origin, move || {
    let app = app.clone();
    async move {
        let granted = app.installation_token(42).await?;
        AccessToken::expires_in(granted.token, Duration::from_secs(3600))
    }
})
.early_by(Duration::from_secs(60));

let github = Github::new()
    .with_middleware(renewed)
    .with_retry(Retry::standard().when(after_401)); // one more try if the token was revoked
# Ok(github) }
# fn main() {}
```

The token goes only to the origin you name. `Renewed` never sends a request again by itself:
[`after_401`](crate::auth::after_401) asks for the next attempt, under the usual
[rules for retries](crate::guide::resilience), once per call and whichever attempt got the `401`.
Those rules keep a `POST` from being repeated. When the API checks the token before it does
anything, [`replay_after_401`](crate::auth::replay_after_401) says so and covers a `POST` too:

```rust
use concord_api::{auth::replay_after_401, Retry};
let retry = replay_after_401(Retry::<()>::standard());
# let _ = retry;
```

Within `early_by`, the token that is still valid goes on being sent, and its renewal runs beside
those requests. Only an expired token makes a call wait. A renewal that a call waits for ends with
the last call that waits, so calls with a timeout shorter than the renewal would never see it
finish. If yours are that short, run [`renewed.driver()`](crate::auth::Renewed::driver) in a
task of your own: it finishes what a call began.

When a server replaces the *refresh* token at each use, a lost response can lock you out. The
feature `rotating` has [`Rotating`](crate::auth::Rotating), which saves each new pair in a store
of yours before either token is used. An identity server that cannot be reached costs nothing: a
request that was never sent leaves the refresh token as it was, when the exchange maps its error
with [`RenewalError::from_call`](crate::auth::RenewalError::from_call). After any other failure
the token may have been used, and the account needs a new authorization, unless your provider
documents that a replaced token stays valid for a while:
[`reuse_within`](crate::auth::Rotating::reuse_within) allows that.

The recipes have a whole client for each case: [client
credentials](crate::guide::recipes#oauth2-with-client-credentials), and [a refresh token that
changes](crate::guide::recipes#oauth2-with-a-refresh-token-that-changes).

# Signatures

A signature is computed from the finished request, so it is middleware as well, declared last in the
description. With the feature `sign`, there is [`SigV4`](crate::sign::SigV4) for AWS. For a
provider's own scheme, implement [`Middleware`](crate::Middleware) and use
[`sign::body_bytes`](crate::sign::body_bytes) and
[`sign::check_origin`](crate::sign::check_origin):

```rust
use concord_api::http::HeaderValue;
use concord_api::reqwest::{Request, Response};
use concord_api::sign::{body_bytes, SignError};
use concord_api::transport::{TransportError, TryInfo};
use concord_api::{Middleware, Next, Secret};

#[derive(Clone)]
pub struct Signed(Secret);

impl Signed {
    fn sign(&self, request: &mut Request) -> Result<(), SignError> {
        let signature = hmac_hex(&self.0.expose(), body_bytes(request)?);
        let mut value = HeaderValue::from_str(&signature)?;
        value.set_sensitive(true);
        request.headers_mut().insert("x-signature-256", value);
        Ok(())
    }
}

impl Middleware for Signed {
    async fn handle(&self, mut request: Request, info: TryInfo, next: Next<'_>)
        -> Result<Response, TransportError>
    {
        self.sign(&mut request).map_err(|cause| TransportError::blocked().with_source(cause))?;
        next.send(request, info).await
    }
}

concord_api::api! {
    pub client Hooks(key: Secret) {
        base "https://hooks.example.com";
        middleware Signed(key.clone());
        POST deliver(event: String) { body concord_api::json { event; } }
    }
}
# fn hmac_hex(_key: &str, body: &[u8]) -> String { body.len().to_string() }
# fn main() {}
```

It runs for every attempt and every page, so a retried request is signed again. A client built
with `Hooks::new(key)` always signs; no caller can forget to.
