# Concord

Concord turns one nested description of an HTTP API into a typed Rust client built on `reqwest`.

```rust
use concord::{json, Json};

concord::api! {
    pub client Tasks {
        base "https://tasks.example.com/api/tasks";
        read Json;

        GET list(done?: bool) -> Vec<Task> { query { done; } }
        POST create(task: NewTask) -> Task { body json(task); }
        DELETE delete(id: u64) { path "{id}"; }
    }
}

let open = Tasks::new().list().done(false).await?;
```

An endpoint's signature becomes the method that the caller sees; the block that follows it describes the HTTP request that the call sends. For example, `Tasks::list` returns `tasks::Call<tasks::List>`. `Json` reads a response and `json` writes a body. Both are ordinary Rust items, not keywords: the macro has no built-in data format, so your own function or type can take their place.

For a few independent operations, a method per request can be the simplest client to maintain. [Why Concord](docs/design/why.md) looks at what changes when one new operation has to fit an existing family. Open [How I got to Concord](docs/design.html) in a browser to trace a call through the declaration and review a change that affects several branches.

## What you get

- **Typed inputs and responses.** Each endpoint becomes a method, with an argument for each required input and a setter named after each optional one. [Describe an API](docs/guide/describing-an-api.md)
- **The API's errors as your own type.** Declare `problem MyProblem;` once, and on every endpoint `error.problem()` returns the API's error, decoded as `MyProblem`, when the response carried one. [The API's own error](docs/guide/responses-and-errors.md#the-apis-own-error)
- **Retries you control.** Concord retries a `POST` only when your description or policy allows it, and its HTTP client follows no redirect and [resends nothing on its own](docs/guide/retries.md#what-can-send-a-request-twice). Retries are off until you turn them on, and even then only a request that may be repeated is retried. A `GET` with no retry policy can fail with a `Connect` error after an HTTP/2 refusal. A large upload can be retried too, with a body that is opened again for each attempt (`Body::repeatable`). [Retries](docs/guide/retries.md), [a body that is opened again](docs/guide/bodies.md#a-body-that-is-opened-again-for-each-attempt)
- **Pagination as a stream.** Declare it with one line in the description, then iterate with `.pages()` or `.pages().items()`. A shipped pager is a `Paging` value that says what each page states: `by_cursor(after, f).has_more(…)`. [Pages](docs/guide/pages.md), [the shipped pagers](docs/guide/pages.md#the-shipped-pagers)
- **Records from a stream.** `read JsonLines::new(n);` and `read Sse::new(n);` read JSON Lines and server-sent events, one record at a time, each held to the bound `n` that you choose; `try_map` makes them a typed stream whose errors are the client's own. [A stream of records](docs/guide/responses-and-errors.md#a-stream-of-records), [a typed stream](docs/guide/responses-and-errors.md#a-typed-stream)
- **A token that is renewed, and shared limits.** With the feature `auth`, `Renewed` renews an expiring token once for all the calls that wait for it, and sends it only to the origin of its base. With the feature `limit`, `Limit` waits after a `429` that has a `Retry-After`, caps the calls in flight, in all and for each key, and keeps budgets that it learns from response headers. A retry policy sets its own ceiling on the wait that a server asks for (`max_retry_after`). Both are middleware, and neither sends a request twice. [A token that is renewed](docs/guide/credentials.md#a-token-that-is-renewed), [rate limits](docs/guide/limits.md), [a longer `Retry-After`](docs/guide/retries.md#the-standard-policy)
- **A refresh token that rotates, and signing.** With the feature `rotating`, `Rotating` keeps a refresh token that the server replaces at each exchange: it saves each new pair before either token is used, and hands back to the application a pair that it could not save. With the feature `sign`, `SigV4` signs each attempt with AWS Signature Version 4. [A refresh token that rotates](docs/guide/credentials.md#a-refresh-token-that-rotates), [a signature](docs/guide/credentials.md#a-signature)
- **Bodies beyond JSON and forms.** `bracket_form` writes nested keys (`a[b]`, `a[0]`; feature `form`, on by default), `gzip` compresses a body held in memory (feature `gzip-body`), `multipart_mixed` and `multipart_related` write parts with their own headers (feature `multipart`), and `json_lines` writes one JSON value per line, under a bound on the whole body (feature `json`, on by default). [The shipped writers](docs/guide/bodies.md#the-shipped-writers)
- **A URL that the API returned.** `concord::transfer::at(call, url)` checks a URL that the API returned, such as an upload URL, and returns the call of a second description, which carries none of the API's credentials, to send to it; it refuses a URL that would not be sent as it is written. [A URL that the API returned](docs/guide/extending.md#a-url-that-the-api-returned)
- **Concord never prints a secret in an error or a log.** An input of type `Secret` is sent on the wire; Concord's errors, logs and `Debug` output never show it. [What Concord promises](docs/guide/promises.md)
- **Tests without a network.** `with_transport(fake(…))` replaces the network with a function; the test kit adds a local server and virtual time. [Testing a client](docs/guide/testing.md)

## Install

Concord is a release candidate, and it is **not on crates.io yet**. Add it as a Git dependency:

```toml
[dependencies]
concord-api = { git = "https://github.com/gqsnt/concord_api" }
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["macros", "rt"] }
```

Once Concord is published on crates.io, the first line becomes `concord-api = "5.0.0-rc.1"`.

The package is named `concord-api`, but in your code the library is `concord` (`concord::api!`): another project already uses the name `concord` on crates.io.

## Quick start

This example describes a client and makes one call. `tasks.example.com` stands for your API. A function replaces the network, so the program runs as it is, without a server:

```rust
use concord::{fake, json, reply, Json};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
struct Task {
    id: u64,
    title: String,
    done: bool,
}

// An input is `Clone`: a call can be cloned and sent again.
#[derive(Clone, Serialize)]
struct NewTask {
    title: String,
}

concord::api! {
    client Tasks {
        base "https://tasks.example.com/api/tasks";
        read Json;

        POST create(task: NewTask) -> Task {
            body json(task);
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> tasks::Result<()> {
    // A function replaces the network: it receives the request and returns the response.
    // Against your real API, write `Tasks::new()` alone.
    let tasks = Tasks::new().with_transport(fake(|request| {
        assert_eq!(request.url().as_str(), "https://tasks.example.com/api/tasks");
        Ok(reply(201, r#"{ "id": 7, "title": "Write the docs", "done": false }"#))
    }));

    let task = tasks.create(NewTask { title: "Write the docs".into() }).await?;
    println!("task {} ({}) is {}", task.id, task.title, if task.done { "done" } else { "open" });
    Ok(())
}
```

It prints `task 7 (Write the docs) is open`. Without `with_transport`, `Tasks::new()` sends requests through `concord::Http`, Concord's own `reqwest` client. `.await` sends the call, and every endpoint of the client returns the same error type, `tasks::Error`. A longer version ships as an example in the repository: `cargo run -p concord-api --example quickstart`. Put the same fake inside `#[tokio::test]` and you have a test: see [testing a client](docs/guide/testing.md).

## Where to go next

- [Concord in ten minutes](docs/guide/tour.md): the whole library, code first.
- [The documentation](docs/README.md): every page, by what you want to do.
- The language reference, with an example for each statement, is the [`concord::api!`](https://docs.rs/concord-api/latest/concord/macro.api.html) page on docs.rs. Until Concord is published, read [its source](concord-macros/src/reference.md).
- [Real APIs](docs/examples/README.md) described in the language: GitHub, Stripe, Riot, Slack and more.
- [Troubleshooting](docs/guide/troubleshooting.md): when a description does not compile, or a call fails.
- [Compatibility](docs/guide/compatibility.md) explains what can change between Concord releases.
- Examples to run, with no network: `cargo run -p concord-api --example bookshop` (also `quickstart`, `pages`, `errors`).

Five crates share one version. You depend on `concord-api`, and on `concord-testkit` in your tests; the others come in as dependencies. See [the crates](docs/reference/crates.md) for what each one contains.

## Requirements

Concord requires Rust 1.96 or later and Tokio 1.x. Sending a call needs a Tokio runtime with time and IO enabled; building clients and calls needs no runtime.

## Known limits

- A release candidate, not on crates.io yet.
- No test calls a real API: every test runs against a fake, a script or a local server.
- The repository checks an editor's completion of a generated call's methods and its hover on their signatures; completion and go to definition inside `api! { }` itself are not checked.

See [scope and limits](docs/design/scope.md) for what Concord leaves out (a blocking client, the browser through `wasm`, the flows that obtain an OAuth token, limits shared between processes) and for what may change without breaking your code.

## Licence

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.

See [CHANGELOG.md](CHANGELOG.md) for the changes, including what changed from Concord 4. To work on Concord, start with [CONTRIBUTING.md](CONTRIBUTING.md).
