Retries, timeouts and rate limits.

# Timeouts

Two clocks run on every call. The **idle timeout** ends it when no data moves for 30 seconds;
progress resets it, so a slow download is fine and a dead connection is not. The **call timeout**
bounds everything, including retries, and is unlimited until you set it.

```rust
# use concord::Json; use std::time::Duration;
# concord::api! { pub client Github { base "https://api.github.com"; read Json;
#     GET archive(owner: String, repo: String) -> concord::ByteStream {
#         path "repos/{owner}/{repo}/zipball"; read concord::read::Stream; } } }
let github = Github::new().with_timeout(Duration::from_secs(20));
let archive = github.archive("rust-lang", "rust").with_timeout(Duration::from_secs(600));
# let _ = archive;
```

An endpoint that is silent on purpose, such as a long poll, says so in the description with
`idle_timeout`, and its callers need not know.

# Retries

Retries are off until a caller turns them on:

```rust
# concord::api! { pub client Github { base "https://api.github.com"; GET ping() { path "zen"; } } }
let github = Github::new().with_retry(concord::Retry::standard());
# let _ = github;
```

[`Retry::standard()`](crate::Retry::standard) makes at most three attempts, with a growing random
wait that is never shorter than the server's `Retry-After`. A request is repeated only when all
three of these hold:

1. **It can be sent again.** Its body is in memory or [can be reopened](crate::guide::bodies#files-and-streams).
2. **It may be repeated.** Its method is idempotent, or the description says `idempotent;`, or
   the policy knows that the API did not apply it.
3. **It is worth it.** The network failed, or the status was `408`, `429`, `502`, `503` or `504`.

So a `POST` is never repeated on a guess. Whether repeating is safe is a fact about the API, and
belongs in the description:

```rust
use concord::{json, Json};

concord::api! {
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
use concord::{fake, reply_with, Json};
use std::sync::atomic::{AtomicU32, Ordering};

concord::api! {
    pub client Github {
        base "https://api.github.com";
        read Json;
        GET zen() -> String { path "zen"; read concord::Text; }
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

# Rate limits

Retrying reacts to a refusal. With the feature `limit`, [`Limit`](crate::limit::Limit) avoids it:
middleware that holds a request back until it may go. It learns GitHub's budget from the headers
of each response:

```rust
use concord::limit::{remaining, Bucket, Limit};
# concord::api! { pub client Github { base "https://api.github.com"; GET ping() { path "zen"; } } }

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
