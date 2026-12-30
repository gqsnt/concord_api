Keys, tokens, signatures, and keeping them where they belong.

A credential is a value, placed like any other. What makes it a credential is its type:

```rust
use concord::{basic, fake, reply, Json, Secret};

concord::api! {
    pub client Github(token: Secret) {
        base "https://api.github.com";
        headers { "authorization" = "Bearer {token}"; }
        read Json;

        GET user() -> u64 { path "user"; }

        /// Uses the app's own credentials instead of the user's token.
        POST check_token(client_id: String, client_secret: Secret, access_token: Secret) -> u64 {
            path "applications/{client_id}/token";
            headers { override "authorization" = basic(client_id, client_secret); }
            body concord::json { access_token; }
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

What you print yourself is yours to guard: a raw `reqwest` request, `error.details()`, and
the requests that the test kit records all show real values.

# A token that expires

With the feature `auth`, [`Renewed`](crate::auth::Renewed) is middleware that keeps a current
token on every request. You supply the function that fetches one; calls that need it at the same
moment share a single renewal. A GitHub App renews its installation token this way:

```rust
use concord::auth::{after_401, AccessToken, Renewed};
use concord::{Base, Json, Retry, Secret};
use std::time::Duration;

#[derive(serde::Deserialize)]
pub struct Installation { token: String }

concord::api! {
    /// Signed in as the app itself.
    pub client App(jwt: Secret) {
        base "https://api.github.com";
        headers { "authorization" = "Bearer {jwt}"; }
        read Json;
        POST installation_token(id: u64) -> Installation {
            path "app/installations/{id}/access_tokens";
        }
    }
}

concord::api! {
    /// Acting on the repositories where the app is installed.
    pub client Github {
        base "https://api.github.com";
        read Json;
        GET rate_limit() -> u64 { path "rate_limit"; }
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
[rules for retries](crate::guide::resilience).

When a server replaces the *refresh* token at each use, a lost response can lock you out. The
feature `rotating` has [`Rotating`](crate::auth::Rotating), which saves each new pair in a store
of yours before either token is used.

# Signatures

A signature is computed from the finished request, so it is middleware as well, declared last in
the description. For AWS there is [`SigV4`](crate::sign::SigV4), with the feature `sign`. For a
provider's own scheme, implement [`Middleware`](crate::Middleware) and use
[`sign::body_bytes`](crate::sign::body_bytes) and [`sign::check_origin`](crate::sign::check_origin):

```rust
use concord::http::HeaderValue;
use concord::reqwest::{Request, Response};
use concord::sign::{body_bytes, SignError};
use concord::transport::{TransportError, TryInfo};
use concord::{Middleware, Next, Secret};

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

concord::api! {
    pub client Hooks(key: Secret) {
        base "https://hooks.example.com";
        middleware Signed(key.clone());
        POST deliver(event: String) { body concord::json { event; } }
    }
}
# fn hmac_hex(_key: &str, body: &[u8]) -> String { body.len().to_string() }
# fn main() {}
```

It runs for every attempt and every page, so a retried request is signed again. A client built
with `Hooks::new(key)` always signs; no caller can forget to.
