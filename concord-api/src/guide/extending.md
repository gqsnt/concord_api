When a description is not enough.

Every part of a call can be replaced with plain Rust. What Concord ships is written against the
same public traits, so its source in `concord-extras` doubles as a set of worked examples.

| To change | Provide |
|---|---|
| How a body is written | A function that returns a [`Body`](crate::Body). |
| How a response is read | A type that implements [`Reader`](crate::Reader). |
| How a list continues | A closure, or a type that implements [`Pager`](crate::page::Pager). |
| What every request goes through | A type that implements [`Middleware`](crate::Middleware). |
| What sends the request | A type that implements [`Transport`](crate::Transport). |
| One request, by hand | [`edit_request`](#one-request) on the call. |
| The shape of the client | Your own `impl` block on a generated type. |

# A writer

```rust
use concord_api::Body;

fn csv(rows: &[(u32, String)]) -> Body {
    let text: String = rows.iter().map(|(id, name)| format!("{id},{name}\n")).collect();
    Body::new(text, "text/csv")
}

concord_api::api! {
    pub client Reports {
        base "https://reports.example.com";
        POST import(rows: Vec<(u32, String)>) { path "import"; body csv(rows); }
    }
}
# fn main() {}
```

# A reader

`read` receives the response with its body unread. Taking the bytes under a limit already gives
the right errors; a decoder's message goes into the details, because it may quote the body.

```rust
use concord_api::read::{Incoming, ReadError, Reader};

/// `read Lines;` for an endpoint that returns `Vec<String>`.
#[derive(Clone, Copy)]
pub struct Lines;

impl Reader<Vec<String>> for Lines {
    async fn read(&self, body: Incoming) -> Result<Vec<String>, ReadError> {
        let bytes = body.bytes(concord_api::MIB).await?;
        match std::str::from_utf8(&bytes) {
            Ok(text) => Ok(text.lines().map(str::to_owned).collect()),
            Err(error) => Err(ReadError::not_the_type(bytes).with_details(error.to_string())),
        }
    }
}

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Lines;
        GET ignore_file(name: String) -> Vec<String> {
            path "gitignore/templates/{name}";
            headers { "accept" = "application/vnd.github.raw+json"; }
        }
    }
}
# fn main() {}
```

# Middleware

A layer sees every attempt and every page. This one keeps what GitHub says is left of the rate
limit, where the caller can read it:

```rust
use concord_api::reqwest::{Request, Response};
use concord_api::transport::{TransportError, TryInfo};
use concord_api::{fake, reply_with, Middleware, Next};
use std::sync::{atomic::{AtomicU64, Ordering}, Arc};

#[derive(Clone, Default)]
pub struct Remaining(Arc<AtomicU64>);

impl Middleware for Remaining {
    async fn handle(&self, request: Request, info: TryInfo, next: Next<'_>)
        -> Result<Response, TransportError>
    {
        let response = next.send(request, info).await?;
        let left = response.headers().get("x-ratelimit-remaining");
        if let Some(left) = left.and_then(|value| value.to_str().ok()?.parse().ok()) {
            self.0.store(left, Ordering::Relaxed);
        }
        Ok(response)
    }
}

# concord_api::api! { pub client Github { base "https://api.github.com"; headers { "user-agent" = "my-app"; } GET ping() { path "zen"; } } }
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let remaining = Remaining::default();
let github = Github::new().with_middleware(remaining.clone());
# let github = github.with_transport(fake(|_| Ok(reply_with(200, &[("x-ratelimit-remaining", "59")], ""))));
github.ping().await?;
assert_eq!(remaining.0.load(Ordering::Relaxed), 59);
# Ok(())
# }
```

To refuse a request, return [`TransportError::blocked()`](crate::transport::TransportError::blocked)
without calling `next`. With the feature `tower`, a `tower` service can be the transport.

# One request

```rust
# concord_api::api! { pub client Github { base "https://api.github.com"; headers { "user-agent" = "my-app"; } GET ping() { path "zen"; } } }
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use concord_api::http::HeaderValue;

let call = Github::new().ping().edit_request(|request| {
    request.headers_mut().insert("x-request-id", HeaderValue::from_static("debug-1"));
});
# assert_eq!(call.request()?.headers()["x-request-id"], "debug-1");
# Ok(()) }
```

The edit runs when the request is built, before middleware. To send the request some other way and
still get the typed result, take `call.request()?` and hand the response to
`call.read_response(response)`.

# Methods of your own

A generated type belongs to your crate, so it can have more methods:

```rust
# use concord_api::Json;
# #[derive(serde::Deserialize)] pub struct Issue { pub number: u64 }
# concord_api::api! { pub client Github { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; }
#     scope repo(owner: String, name: String) { path "repos/{owner}/{name}";
#         GET issues(labels?: Vec<String>, per_page?: u32) -> Vec<Issue> {
#             path "issues"; query { "labels" = labels.as_ref().map(|v| v.join(",")); per_page; } } } } }
impl github::Repo {
    /// A few issues for someone new to the project.
    pub async fn good_first_issues(&self) -> github::Result<Vec<Issue>> {
        self.issues().labels(["good first issue"]).per_page(5).await
    }
}
# fn main() {}
```

# A URL that the API handed out

An upload URL on a storage host is not part of the API: it needs none of its credentials. Describe
that host as a second client, and let [`transfer::at_call`](crate::transfer::at_call) aim one of
its calls at the URL:

```rust
use concord_api::{transfer, Base, Body};

concord_api::api! {
    pub client Storage(origin: Base) {
        base origin;
        PUT put(file: Body) { body file; }
    }
}

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let storage = Storage::new("https://storage.example.com".parse::<Base>()?);
let returned = "https://storage.example.com/up/7?signature=a%2Fb";

let upload = transfer::at_call(storage.put(Body::from("bytes")), returned)?;
assert_eq!(upload.request()?.url().as_str(), returned);
# Ok(())
# }
```

The URL is sent exactly as written, and only to the origin that you expected.
