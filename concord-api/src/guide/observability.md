Seeing what a client does, and finding out why a call failed.

# Logs

Concord writes to [`tracing`](https://docs.rs/tracing) under the target `concord`, at the level
`DEBUG`. It installs no subscriber, so nothing shows until your application has one:

```toml
[dependencies]
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

```rust,no_run
use tracing_subscriber::EnvFilter;

tracing_subscriber::fmt()
    .with_env_filter(EnvFilter::new("info,concord=debug")) // or `EnvFilter::from_default_env()`
    .init();
```

A call that is retried once then reads:

```text
DEBUG call{endpoint="github.repo.get" method="GET" url.template="/repos/{owner}/{name}"}: concord: retry endpoint="github.repo.get" try=1 status=503 wait_ms=1000
DEBUG call{endpoint="github.repo.get" method="GET" url.template="/repos/{owner}/{name}" status=200 attempts=2}: concord: call ended endpoint="github.repo.get" method="GET" url.template="/repos/{owner}/{name}" status=200 attempts=2 elapsed_ms=1001
```

| Emitted | When | Fields |
|---|---|---|
| span `call` | around the whole call | `endpoint`, `method`, `url.template`, then `status`, `attempts`, `error.kind`, `error.class` |
| span `attempt` | around each attempt, inside `call` | `endpoint`, `attempt`, then `status`, `error.kind` |
| event `retry` | before the wait for another attempt | `endpoint`, `try`, `status` or `class`, `wait_ms` |
| event `call_end` | once, when the call ends | the fields of `call`, and `elapsed_ms` |

`url.template` is the text of the description, such as `/repos/{owner}/{repo}`. It holds no value of
the call, which makes it a good label. No span and no event ever holds a URL, a header, a body or a
value that you passed in, so these logs are safe to keep.

`reqwest` and `hyper` have logs of their own, under their own targets. Those are not Concord's to
keep free of URLs.

# Metrics

[`on_call_end`](crate::Middleware::on_call_end) receives the outcome of each call once, after its
last attempt, including a response that arrived and could not be decoded:

```rust
use concord_api::middleware::CallEnd;
use concord_api::reqwest::{Request, Response};
use concord_api::transport::{TransportError, TryInfo};
use concord_api::{Middleware, Next};

struct Metrics;

impl Middleware for Metrics {
    async fn handle(&self, request: Request, info: TryInfo, next: Next<'_>)
        -> Result<Response, TransportError>
    {
        next.send(request, info).await // each attempt passes here, unchanged
    }

    fn on_call_end(&self, end: &CallEnd<'_>) {
        let outcome = end.kind().map_or("ok".to_owned(), |kind| format!("{kind:?}"));
        record(end.endpoint(), &outcome, end.attempts(), end.elapsed());
    }
}
# fn record(_: &str, _: &str, _: u32, _: std::time::Duration) {}
# fn main() {}
```

To count attempts instead of calls, do it in `handle`, where
[`TryInfo`](crate::transport::TryInfo) has the endpoint, the path template and the number of the
attempt.

# Why did this call fail?

Start with [`kind()`](crate::Error::kind): it says [whose problem it is](crate::guide::responses#errors).
Then ask for as much as you need:

| To see | Use |
|---|---|
| The endpoint, the status, the place in the body that did not decode | `error.to_string()`, safe in any log |
| The API's own explanation, decoded | [`error.problem()`](crate::Error::problem) |
| The headers and the start of the body, as received | [`error.details()`](crate::Error::details) |
| How many attempts were made, and the status before a timeout | [`tries()`](crate::Error::tries), [`previous_status()`](crate::Error::previous_status) |
| What `reqwest` reported | `error.source()` |
| What would be sent | `call.request()?` |
| The response, before any rule applies | `call.send_raw().await?` |

```rust
use concord_api::{fake, reply, Json};
# #[derive(serde::Deserialize)] pub struct Repository { pub stargazers_count: u64 }
# concord_api::api! { pub client Github { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; }
#     GET repo(owner: String, name: String) -> Repository { path "repos/{owner}/{name}"; } } }

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
let github = Github::new().with_transport(fake(|_| {
    Ok(reply(200, r#"{ "stargazers_count": "many" }"#))
}));

let error = github.repo("me", "app").await.err().unwrap();
let shown = error.to_string();
assert!(shown.contains("in github.repo"));        // the endpoint
assert!(shown.contains("stargazers_count"));      // the place
assert!(!shown.contains("many"));                 // never the value
assert!(error.details().to_string().contains("many"));
# }
```

`details()` hides the values of headers that usually carry credentials, and shows the body. A raw
request from `call.request()?` hides nothing. Keep both out of permanent logs.

# Three common surprises

- **`refused: status 403` from an API that needs no account.** The request has no `user-agent`.
  Concord adds none: write one on the [client](crate::guide::getting_started#what-you-wrote-and-what-is-sent).
- **`refused: status 301` or `302`.** Concord follows no redirect until you
  [allow it](crate::guide::resilience#redirects).
- **`mismatch: … unexpected content type`.** The endpoint reads `Json` and the API sent something
  else, often plain text or an HTML page from a proxy. Name another
  [reader](crate::guide::responses#readers), or look at `details()`.
