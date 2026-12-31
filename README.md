# Concord

[![crates.io](https://img.shields.io/crates/v/concord-api.svg)](https://crates.io/crates/concord-api)
[![docs.rs](https://docs.rs/concord-api/badge.svg)](https://docs.rs/concord-api)
[![CI](https://github.com/gqsnt/concord_api/actions/workflows/ci.yml/badge.svg)](https://github.com/gqsnt/concord_api/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.88-blue.svg)](https://github.com/gqsnt/concord_api/blob/main/Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/gqsnt/concord_api/blob/main/LICENSE-MIT)

Describe an HTTP API once, as a tree, and call it as typed Rust.

```rust
use concord_api::{by_link, json, Json, Secret};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Repository { pub full_name: String, pub stargazers_count: u64 }

#[derive(Debug, Deserialize)]
pub struct Issue { pub number: u64, pub title: String }

concord_api::api! {
    pub client Github(token?: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "my-app";
            "authorization" = "Bearer {token}";
        }
        read Json;

        part page(per_page?: u32) {
            query { per_page; }
            paginate by_link();
        }

        scope repo(owner: String, name: String) {
            path "repos/{owner}/{name}";

            GET get() -> Repository;

            scope issues {
                path "issues";

                GET list(labels?: Vec<String>, ..page) -> Vec<Issue> {
                    query { "labels" = labels.as_ref().map(|v| v.join(",")); }
                }
                GET get(number: u64) -> Option<Issue> {
                    path "{number}";
                    status { 404 => None }
                }
                POST create(title: String, body?: String) -> Issue {
                    body json { title; body; }
                }
            }
        }
    }
}
```

The macro turns it into an ordinary client:

```rust,ignore
let github = Github::new();
let tokio = github.repo("tokio-rs", "tokio");

let repository = tokio.get().await?;
println!("{} has {} stars", repository.full_name, repository.stargazers_count);

let mut issues = tokio.issues().list().labels(["E-help-wanted"]).pages().items();
while let Some(issue) = issues.try_next().await? {
    println!("#{} {}", issue.number, issue.title);
}
```

## Why a tree

Most of what a client knows about an API is not about one endpoint. The address, the credentials,
the version header, the format, the repository in the path: these belong to a *branch*, and a
client written one function at a time repeats them on every leaf, or hides them in helpers.

In Concord each fact is written where it applies and inherited below, and a shared `part` like
`page` attaches recurring inputs and pagination to any endpoint without adding extra nesting. An
endpoint says only what is its own, so adding one is usually a line or two, and reading one means
reading a short path from the root. The caller walks the same tree: `github.repo(..)` is a value
you can keep, clone and pass around, and required inputs are arguments while optional ones are
methods.

Whatever is not about shape is plain Rust. `json`, `Json` and `by_link` above are library
functions and types, not keywords, and yours go in the same places.

## Mistakes are compile errors

A description is checked as a whole. A misspelled input, an input that is never sent, two
endpoints that would generate the same method, a header that silently replaces an inherited one:
each is reported at the line that caused it, with what to write instead.

```text
error: input `label` is never used
       help: use this input in the intended `path`, `base`, `query`, `headers`, `body`, or
             expression, or remove its declaration
   |
   |     GET list(label?: String) -> Vec<Issue> { paginate by_link(); }
   |              ^^^^^
```

The checks also cover what is easy to miss in review. Suppose that a branch goes to another host:

```rust,ignore
scope uploads {
    base "https://uploads.github.com";
    ...
}
```

```text
error[E0277]: a secret does not follow a change of base
   |
   |         headers { "authorization" = "Bearer {token}"; }
   |                                     ^^^^^^^^^^^^^^^^ this inherited entry holds a `Secret`
   = note: declare this entry again with `override`, or remove it, under the new `base`
```

## What is included

- **Responses.** A type after the arrow, `None` for a `404`, your own enum for a status, or a
  stream of bytes, JSON lines or server-sent events.
- **Errors.** One error type per client. It separates a refusal by the API from a network failure
  and from a malformed answer, and holds the API's own error body, decoded into your type.
- **Pagination.** Link headers, cursors, offsets and page numbers, as a stream of pages or items.
- **Retries.** Off until you ask. A request that may have been applied is repeated only when its
  method or its description says that this is safe.
- **Credentials.** `Secret` values that never print, tokens that renew themselves, AWS signatures.
- **Rate limits.** Budgets fixed in advance or learned from response headers, shared by clones.
- **Bodies.** JSON, forms, multipart, gzip, and files that reopen when a request is retried.
- **Testing.** Any client takes a function in place of the network. `concord-testkit` adds a
  scripted transport on a virtual clock and a scripted local server.

Requests go through [`reqwest`](https://docs.rs/reqwest), and its types are the ones you meet when
you go below the description: `send_raw`, `edit_request` and middleware all work with them.

## Getting started

```toml
[dependencies]
concord-api = "1"
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Run `cargo add concord-api` and import it as `concord_api`. For a large API, put the
client and common parts in `lib.rs`, then use the generated `github::extend!` in each
resource module. The [guide to multi-file clients](https://docs.rs/concord-api/1.1.0/concord_api/guide/describing/index.html#one-client-in-several-files)
shows how the modules share one client.

To try an example from a clone of this repository (offline, or against the real GitHub API):

```sh
cargo run -p examples --example pull_request  # offline: scopes, parts, Accept override
cargo run -p examples --example github        # live GitHub API
```

Then read, in this order:

- the [examples](https://github.com/gqsnt/concord_api/tree/main/examples), which are short
  complete programs;
- the guide, from describing an API to writing your own middleware, and the reference of the
  language, both in the crate documentation: `cargo doc -p concord-api --all-features --open`.

## Is it for you?

Concord pays off when an API has structure: several endpoints that share a prefix, an account, a
way to page or a way to fail. For two unrelated requests, use `reqwest` directly.

It is written by hand. There is no generator from OpenAPI, and there is no blocking client, no
WebAssembly support, and no OAuth authorization flow, though it renews and rotates tokens that
such a flow gave you.

## Crates

| Crate | |
|---|---|
| [`concord-api`](https://github.com/gqsnt/concord_api/tree/main/concord-api) | The library to depend on. |
| [`concord-testkit`](https://github.com/gqsnt/concord_api/tree/main/concord-testkit) | Scripted servers and transports, for your tests. |
| [`concord-core`](https://github.com/gqsnt/concord_api/tree/main/concord-core), [`concord-macros`](https://github.com/gqsnt/concord_api/tree/main/concord-macros), [`concord-extras`](https://github.com/gqsnt/concord_api/tree/main/concord-extras) | Its parts: the traits and the engine, `api!`, and the shipped formats, pagers and middleware. |

The minimum supported Rust version is 1.88. Raising it is a minor release.

## Contributing

Issues and pull requests are welcome. [CONTRIBUTING.md](https://github.com/gqsnt/concord_api/blob/main/CONTRIBUTING.md)
says how to run the checks, and [ARCHITECTURE.md](https://github.com/gqsnt/concord_api/blob/main/ARCHITECTURE.md)
how the code is laid out. Report vulnerabilities
[privately](https://github.com/gqsnt/concord_api/security/policy).

## License

Licensed under either of the
[Apache License, Version 2.0](https://github.com/gqsnt/concord_api/blob/main/LICENSE-APACHE) or the
[MIT license](https://github.com/gqsnt/concord_api/blob/main/LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.
