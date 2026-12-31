Retries, timeouts and rate limits.

# Timeouts

Two clocks run on every call. The **idle timeout** ends it when no data moves for 30 seconds;
progress resets it, so a slow download is fine and a dead connection is not. The **call timeout**
bounds everything, including retries, and is unlimited until you set it.

```rust
# use concord_api::Json; use std::time::Duration;
# concord_api::api! { pub client Github { base "https://api.github.com"; read Json;
#     GET archive(owner: String, repo: String) -> concord_api::ByteStream {
#         path "repos/{owner}/{repo}/zipball"; read concord_api::read::Stream; } } }
let github = Github::new().with_timeout(Duration::from_secs(20));
let archive = github.archive("rust-lang", "rust").with_timeout(Duration::from_secs(600));
# let _ = archive;
```

`with_attempt_timeout` bounds each attempt instead: one that takes longer ends with a timeout, and
the retry policy may start another while the call still has time.

An endpoint that is silent on purpose, such as a long poll, says so in the description with
`idle_timeout`, and its callers need not know.

# Retries

Retries are off until a caller turns them on:

```rust
# concord_api::api! { pub client Github { base "https://api.github.com"; GET ping() { path "zen"; } } }
let github = Github::new().with_retry(concord_api::Retry::standard());
# let _ = github;
```

[`Retry::standard()`](crate::Retry::standard) makes at most three attempts, with a growing random
wait that is never shorter than the server's `Retry-After`. A request is repeated only when all
three of these hold:

1. **It can be sent again.** Its body is in memory or [can be reopened](crate::guide::bodies#files-and-streams).
2. **It may be repeated.** Its method is idempotent, or the description says `idempotent;`, or
   the policy knows that the API did not apply it.
3. **It is worth it.** The network failed, or the status was `408`, `429`, `502`, `503` or `504`.

The random wait suits a public API. For a service of your own with a budget of a few hundred
milliseconds, choose it: `Retry::standard().backoff(base, cap, jitter)` with a
[`Jitter`](crate::Jitter).

So a `POST` is never repeated on a guess. Whether repeating is safe is a fact about the API, and
belongs in the description:

```rust
use concord_api::{json, Json};

concord_api::api! {
    pub client Payments {
        base "https://payments.example.com";
        read Json;

        /// The same key never charges twice.
        POST charge(amount: u64, idempotency_key: String) -> u64 {
            headers { "idempotency-key" = idempotency_key; }
            body json { amount; }
            idempotent;
        }
    }
}
# fn main() {}
```

`idempotent false;` does the reverse, for a `PUT` or `DELETE` that must not run twice.

A provider with its own rules gets a policy next to its description. GitHub answers some
exhausted limits with a `403`; [`when`](crate::Retry::when) adds that case, with the wait to
respect:

```rust
use concord_api::{fake, reply_with, Json};
use std::sync::atomic::{AtomicU32, Ordering};

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        read Json;
        GET zen() -> String { path "zen"; read concord_api::Text; }
    }
}

/// GitHub's secondary rate limit is a `403` with a `retry-after`.
pub fn retry() -> github::Retry {
    github::Retry::standard().when(|tried| {
        if tried.status()? != 403 {
            return None;
        }
        tried.headers()?.retry_after()
    })
}

# #[tokio::main(flavor = "current_thread", start_paused = true)]
# async fn main() -> github::Result<()> {
let sent = AtomicU32::new(0);
let github = Github::new().with_retry(retry()).with_transport(fake(move |_| {
    Ok(match sent.fetch_add(1, Ordering::Relaxed) {
        0 => reply_with(403, &[("retry-after", "30")], ""),
        _ => reply_with(200, &[], "Keep it logically awesome."),
    })
}));
assert_eq!(github.zen().await?, "Keep it logically awesome.");
# Ok(())
# }
```

The wait of a `when` rule is a minimum, to which the random wait applies. Use
[`when_exactly`](crate::Retry::when_exactly) for a rule whose own wait is the right one, even zero.

# Redirects

A `3xx` is a response: no redirect is followed, because one could send your credentials anywhere.
GitHub answers a request for an archive with a redirect to another host, so allow it where it is
expected:

```rust
use concord_api::{fake, reply, reply_with};

concord_api::api! {
    pub client Github(token: concord_api::Secret) {
        base "https://api.github.com";
        headers { "authorization" = "Bearer {token}"; }
        GET zipball(owner: String, repo: String) -> concord_api::bytes::Bytes {
            path "repos/{owner}/{repo}/zipball";
            read concord_api::Binary;
        }
    }
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let github = Github::new("ghp_example").with_transport(fake(|request| {
    if request.url().host_str() == Some("api.github.com") {
        let to = [("location", "https://codeload.github.com/me/app.zip")];
        return Ok(reply_with(302, &to, ""));
    }
    assert!(!request.headers().contains_key("authorization")); // not for another origin
    Ok(reply(200, "PK"))
}));
assert_eq!(github.zipball("me", "app").with_redirects(3).await?, "PK");
# Ok(())
# }
```

Another origin receives a `GET` or a `HEAD` only, without a body, credentials or any header other
than those that choose a representation, such as `Accept`. `https` is never left for `http`. A
redirect that is not followed is returned as the response. `with_redirects` is also a setting of
the client, and [`Http::follow_redirects`](crate::Http::follow_redirects) one of the transport.

These rules are Concord's, for the redirects that reach it:

- A `reqwest` client with `default_headers` of its own or with a cookie store adds them to every
  request. A redirect to another origin is then not followed; give such headers to the
  description instead.
- A `reqwest::Client` that you pass as the transport follows redirects by itself, under its own
  rules, unless you build it with `redirect(reqwest::redirect::Policy::none())`.
- A [`Transport`](crate::Transport) of your own receives the redirected request without those
  headers, and answers for whatever it adds to it.

# Rate limits

Retrying reacts to a refusal. With the feature `limit`, [`Limit`](crate::limit::Limit) avoids it:
middleware that holds a request back until it may go. It learns GitHub's budget from the headers
of each response:

```rust
use concord_api::limit::{remaining, Bucket, Limit};
# concord_api::api! { pub client Github { base "https://api.github.com"; GET ping() { path "zen"; } } }

let limit = Limit::new().max_in_flight(10).bucket(
    Bucket::new(|_| Some("core".into()))
        .learn(remaining("x-ratelimit-limit", "x-ratelimit-remaining", "x-ratelimit-reset")),
);

let github = Github::new().with_middleware(limit.clone()); // clones share one budget
# let _ = github;
```

- After a `429` with `Retry-After`, every call that shares the limit waits.
- A call never waits longer than `max_hold`, 60 seconds by default. Past that it fails with a
  [`LimitError`](crate::limit::LimitError), and nothing is sent.
- A budget known in advance is a [`Window`](crate::limit::Window), such as ten requests per second.
- The state lives in one process. Until a first response teaches it a budget, a learning bucket
  sends one request at a time.

# Layers

Middleware runs on every attempt and every page. A caller's layers run first, then those of the
description, then the transport, so a signature declared by the description covers what a caller
added. A wait inside middleware does not count as silence, but does count towards the call timeout.

# Logs and metrics

Concord writes to [`tracing`](https://docs.rs/tracing) under the target `concord`, at the level
`DEBUG`: a span `call` with a span `attempt` for each attempt, an event for each retry, and an
event `call_end`. Their fields are the endpoint, the method, the path template, the status, the
number of attempts and the kind of error. A template is the text of the description, such as
`/repos/{owner}/{repo}`, so it makes a good label: it holds no value of the call.

For metrics, middleware has the same names. [`TryInfo::path_template`]
is known in `handle`, and [`on_call_end`](crate::Middleware::on_call_end) receives the final outcome
of each call, including a response that arrived and could not be decoded:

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
        next.send(request, info).await
    }

    fn on_call_end(&self, end: &CallEnd<'_>) {
        let outcome = end.kind().map_or("ok".to_owned(), |kind| format!("{kind:?}"));
        record(end.endpoint(), &outcome, end.attempts(), end.elapsed());
    }
}
# fn record(_: &str, _: &str, _: u32, _: std::time::Duration) {}
# fn main() {}
```

[`TryInfo::path_template`]: crate::transport::TryInfo::path_template
