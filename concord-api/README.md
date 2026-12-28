# Concord

Concord turns one nested description of an HTTP API into a typed Rust client.
You write the API as a tree in `concord::api!`: a base, scopes, endpoints, and where each input goes on the wire.
The macro generates a client type, one method for each endpoint, and one error type; `reqwest` sends the requests. An endpoint method returns the client's `Call<E>`, where `E` is the endpoint's type.

This checkout is the 5.0.0 release candidate for the stable 5.x line; registry publication is disabled until release qualification and owner approval. Clone the [repository](https://github.com/gqsnt/concord_api), check out the intended revision, and use the adjacent source path `concord-api = { path = "../concord_api/concord-api" }` until registry publication. Once 5.0.0 is published, use the version dependency below. Create a project with `cargo new --edition 2021 tasks-demo`, enter it and replace its dependencies with:

```toml
[dependencies]
concord-api = "5.0.0"
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["macros", "rt"] }
```

## Quick start

The package is `concord-api` and the Rust library is `concord`. Replace `src/main.rs`
with this program and run `cargo run`. The fake transport checks the request and
returns a fixture without contacting a server.

```rust
use concord::{fake, json, reply, Json};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct Task { pub id: u64, pub title: String, pub done: bool }

#[derive(Clone, Serialize)]
pub struct NewTask { pub title: String }

concord::api! {
    pub client Tasks {
        base "https://tasks.example.com/api/tasks";
        read Json;

        GET list(done?: bool) -> Vec<Task> {
            query { done; }
        }
        POST create(task: NewTask) -> Task {
            body json(task);
        }
        GET get(id: u64) -> Task {
            path "{id}";
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> tasks::Result<()> {
    // A function takes the place of the network: this example opens no socket.
    let tasks = Tasks::new().with_transport(fake(|request| {
        assert_eq!(request.url().as_str(), "https://tasks.example.com/api/tasks?done=false");
        Ok(reply(200, r#"[{ "id": 7, "title": "Write the docs", "done": false }]"#))
    }));

    // `done` is optional: it is a method. The call is sent by `.await`.
    let open: Vec<Task> = tasks.list().done(false).await?;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].title, "Write the docs");
    Ok(())
}
```

`json` and `Json` are ordinary Rust items. The macro has no built-in format, so your own reader or writer can take their place.
Without `with_transport`, the client sends requests through `concord::Http`, Concord's own `reqwest` client.

## What you get

- **Errors.** Every endpoint of a client returns the same error type, `tasks::Error`, which has four kinds: Build, Transport, Refused, Mismatch.
- **Error responses.** A response that is not a 2xx, and that no arm of `status { }` matches, is a Refused error. It keeps the status, the headers and at most 64 KiB of the body.
- **Problems.** `problem E;` reads the API's own error body into your type `E`; `error.problem()` returns it.
- **Retries.** Retries are off until you turn them on with `with_retry`. `concord::Http`, the default transport, resends nothing on its own; a `reqwest::Client` of your own keeps its own retry policy. `Retry::standard()` makes at most 3 attempts, and it retries a request only when its method (`GET`, `HEAD`, `OPTIONS`, `PUT`, `DELETE`), its `idempotent` mark, or a refusal status listed with `not_applied_on` permits repetition, and only when its body can be sent again: bytes, or a `Body::repeatable`, opened again for each attempt; a `Body::stream` is sent once.
- **Pagination.** `paginate by_offset(start);` on an endpoint adds `.pages()` and `.pages().items()` to its call. If the next page would be the same request as the one just sent, the pages end with an error.
- **Records.** `read JsonLines::new(n);` and `read Sse::new(n);` read a stream as records, each at most `n` bytes.
- **A token that is renewed, and limits.** `auth::Renewed` (feature `auth`) and `limit::Limit` (feature `limit`) are middleware: one renews an expiring token for all the calls that wait for it, the other holds calls after a `429` that has a `Retry-After`, and keeps budgets. Neither sends a request twice.
- **A refresh token that rotates, and signing.** `auth::Rotating` (feature `rotating`) is for a refresh token that the server replaces at each exchange: it saves each new pair before either token is used, and the application polls its `RotationDriver`, since Concord starts no task. `sign::SigV4` (feature `sign`) signs each attempt with AWS Signature Version 4.
- **Body writers.** `body::text`, `body::html`, `body::xml` and `body::octets` need no feature. Other writers include `json`, `form`, `bracket_form` for nested keys, `gzip`, `multipart_mixed`, `multipart_related` and `json_lines`. Each builds its body before the request is sent.
- **Secrets.** An input of type `Secret` is sent on the wire. `Secret` redacts its own `Debug` output, and default error formatting and retry logs omit payload values. Raw wire evidence, explicit error details and testkit captures may contain values.
- **Timeouts.** The default `idle_timeout` allows 30 seconds waiting for a response head or the next body chunk. `with_timeout` bounds the whole call.
- **Redirects.** Concord's own client follows no redirects: a `3xx` is the response.
- **Tests.** `with_transport(fake(...))` replaces the network with a function.

## Panics

Sending requires Tokio 1.x with time and IO enabled; polling a call outside such a runtime panics with Tokio's message.
Building clients and calls needs no runtime. This is the only panic that Concord documents, apart
from the test helpers: `reply` and `reply_with` panic on a status outside 100 to 999, or on an
invalid header.

## Features

| Feature | What it turns on | Default |
|---|---|---|
| `json` | `json(x)`, `json_lines(records, max_bytes)`, `Json`, `read::JsonLines`, `read::SseEvent::json` | on |
| `form` | `form(x)`, `bracket_form(value)` and `bracket_pairs(value)` for forms and nested keys | on |
| `rustls` | TLS for `concord::Http`, through `reqwest/rustls` | on |
| `http2` | HTTP/2 for `concord::Http`, through `reqwest/http2` | on |
| `system-proxy` | The system's proxy settings (macOS, Windows), as `reqwest` reads them | on |
| `gzip` | Response decompression: the gzip decoder of `reqwest`, for `builder.gzip(true)` in `concord::Http::with`. The `gzip(body)` writer needs `gzip-body` instead | off |
| `deflate` | The deflate decoder of `reqwest`, for `builder.deflate(true)` in `concord::Http::with` | off |
| `socks` | SOCKS proxies, configured with `reqwest::Proxy` in `concord::Http::with` | off |
| `tower` | A `tower` service as a transport: `concord::tower::Tower` | off |
| `multipart` | `multipart()`, `multipart_mixed(parts)`, `multipart_related(parts)` to write multipart bodies | off |
| `gzip-body` | `gzip(body)` to compress a buffered request body and keep its content type. Response decompression is the feature `gzip` | off |
| `auth` | `auth::Renewed`, a token that expires and is renewed, and the retry rule `auth::after_401` | off |
| `rotating` | `auth::Rotating`, a refresh token that the server replaces at each exchange, with its `RotationDriver`; turns on `auth` | off |
| `sign` | `sign::SigV4`, AWS Signature Version 4, and `sign::body_bytes` and `sign::check_origin` for a provider's own proof | off |
| `limit` | `limit::Limit`, for rate limits: a wait after a `429` that has a `Retry-After`, a cap on the calls in flight, buckets | off |

`read::Sse`, `read::RecordStream` and `transfer` need no feature. A reader of records takes the
bound of one record as its argument, with no default, and its first error ends the stream. For a
URL that the API returned, describe that host on its own, with none of the API's credentials, and
send its call with `transfer::at(uploads.send(bytes), &ticket.url)?`: it refuses a URL that would
not be sent as it is written, and the engine refuses one at another origin than the base of that
call before anything is sent. The rustdoc of each of these modules has a whole description and a call;
for the readers of records, it is on `JsonLines` and `Sse`.

The TLS stack is the application's choice. Turn `rustls` off with `default-features = false` (then list again
the defaults you still need, such as `json`, `form`, `http2` and `system-proxy`), and give
`with_transport` a `reqwest::Client` that you built with another TLS stack.

With `socks`, environment proxy settings can also select a SOCKS proxy.
`concord::Http` turns every decoder off before your closure runs. Decompression starts
only for a client built with `concord::Http::with(|builder| builder.gzip(true))?`, and a reader's
limit then counts the decoded bytes. `brotli`, `zstd`, cookies and `native-tls` are not forwarded
yet: add `reqwest` to your own `Cargo.toml` with that feature, or bring your own `reqwest::Client`
with `with_transport`.

## Examples

From the repository checkout, run any of these examples without a network connection. The source archives for consumers omit `examples/`.

```text
cargo run -p concord-api --example quickstart   # a client, one call
cargo run -p concord-api --example pages        # a paginated endpoint: by page, and by item
cargo run -p concord-api --example errors       # a typed problem, a timeout, a rejected request
cargo run -p concord-api --example bookshop     # a whole client: pages, a creation, an upload, retries,
                                                 # timeouts, a stream, several tasks; on virtual time
cargo run -p concord-api --example pull_request # two Accept headers at the same URL
```

The reference of the whole language, with an example for each statement, is the rustdoc page
of `concord::api!`. With the `json` feature, the module `concord::sample` shows the code that the macro generates. The
section "The boundaries", further down the front page of the crate documentation, lists the
boundaries of a client (what is retried, the timeouts, a query). The crate documentation will be
on docs.rs once Concord is published; until then, run `cargo doc -p concord-api --open`.

## The crates

| Crate | What it is |
|---|---|
| `concord-api` | This crate, used as `concord`. Depend on it, and on `serde`. |
| `concord-core` | The traits and the engine. |
| `concord-macros` | `api!`. |
| `concord-extras` | The body writers (`json`, `form`, `multipart` and the others), the readers, the pagers, `basic`, `auth`, `sign`, `limit`, `transfer`, `tower`. |
| `concord-testkit` | For your tests: a scripted local server, and a transport with virtual time. |

## Minimum Rust version

Rust 1.96. See the [CI and release checks](https://github.com/gqsnt/concord_api/blob/main/CONTRIBUTING.md#continuous-integration) for platform coverage.

## The guide

Read [Concord in ten minutes](https://github.com/gqsnt/concord_api/blob/main/docs/guide/tour.md) first. Then read [the documentation](https://github.com/gqsnt/concord_api/blob/main/docs/README.md),
organised by task, and [Concord on one page](https://github.com/gqsnt/concord_api/blob/main/docs/reference/overview.md), everything a description can say.
When a description does not compile, or a call fails, see [troubleshooting](https://github.com/gqsnt/concord_api/blob/main/docs/guide/troubleshooting.md).
See [the changelog](https://github.com/gqsnt/concord_api/blob/main/CHANGELOG.md) for the changes in each release, and since Concord 4.
