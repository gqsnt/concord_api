# Concord

[![crates.io](https://img.shields.io/crates/v/concord-api.svg)](https://crates.io/crates/concord-api)
[![Website](https://img.shields.io/badge/docs-website-0b7a75.svg)](https://gqsnt.github.io/concord_api/)
[![docs.rs](https://docs.rs/concord-api/badge.svg)](https://docs.rs/concord-api)
[![CI](https://github.com/gqsnt/concord_api/actions/workflows/ci.yml/badge.svg)](https://github.com/gqsnt/concord_api/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.88-blue.svg)](https://github.com/gqsnt/concord_api/blob/main/Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/gqsnt/concord_api/blob/main/LICENSE-MIT)

Describe an HTTP API once, as a tree, and call it as typed Rust.

```sh
cargo add concord-api
```

**[Website](https://gqsnt.github.io/concord_api/)** ·
**[Get started](https://gqsnt.github.io/concord_api/guide/getting-started.html)** ·
**[Guide](https://docs.rs/concord-api/latest/concord_api/guide/index.html)** ·
**[Language reference](https://docs.rs/concord-api/latest/concord_api/macro.api.html)** ·
**[Examples](https://github.com/gqsnt/concord_api/tree/main/examples)**

The package is `concord-api`, and Rust code imports it as `concord_api`. The package named `concord`
on crates.io is an unrelated program.

## A complete program

It reads a repository and its newest issues from GitHub, without an account. It also needs
`serde` with the feature `derive`, and `tokio` with `macros` and `rt-multi-thread`.

```rust,no_run
use concord_api::{by_link, Json};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Repository { full_name: String, stargazers_count: u64 }

#[derive(Debug, Deserialize)]
struct Issue { number: u64, title: String }

concord_api::api! {
    client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;

        scope repo(owner: String, name: String) {
            path "repos/{owner}/{name}";

            GET get() -> Repository;
            GET issues(state?: String, per_page?: u32) -> Vec<Issue> {
                path "issues";
                query { state; per_page; }
                paginate by_link();
            }
        }
    }
}

#[tokio::main]
async fn main() -> github::Result<()> {
    let github = Github::new();
    let repo = github.repo("tokio-rs", "tokio");

    let about = repo.get().await?;
    println!("{} has {} stars", about.full_name, about.stargazers_count);

    for issue in repo.issues().state("open").per_page(10).send().await? {
        println!("#{} {}", issue.number, issue.title);
    }
    Ok(())
}
```

`Github`, `github.repo(..)`, `.issues()`, `.state(..)` and `github::Result` are all written by the
macro. Required inputs are arguments, optional ones are methods, and `github.repo(..)` is a value that
you can keep, clone and pass around.

## Why a tree

Most of what a client knows about an API is not about one endpoint. The address, the credentials,
the version header, the format, the repository in the path: these belong to a *branch*, and a
client written one function at a time repeats them on every leaf, or hides them in helpers.

In Concord each fact is written where it applies and inherited below. A shared `part`, like `page`
here, attaches recurring inputs and pagination to any endpoint without another level of nesting. An
endpoint says only what is its own, so adding one is usually a line or two, and reading one means
reading a short path from the root.

```rust
use concord_api::{by_link, json, Json, Secret};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Issue { pub number: u64, pub title: String }

concord_api::api! {
    pub client Github(token?: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "my-app";
            "authorization" = "Bearer {token}";     // left out when there is no token
        }
        read Json;

        part page(per_page?: u32) {
            query { per_page; }
            paginate by_link();
        }

        scope issues(owner: String, repo: String) {
            path "repos/{owner}/{repo}/issues";

            GET list(labels?: Vec<String>, ..page) -> Vec<Issue> {
                query { "labels" = labels.as_ref().map(|all| all.join(",")); }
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
```

Whatever is not about shape is plain Rust. `json`, `Json` and `by_link` are library functions and
types, not keywords, and yours go in the same places.

## Mistakes are compile errors

A description is checked as a whole. A misspelled input, an input that is never sent, two
endpoints that would generate the same method, a header that silently replaces an inherited one:
the macro reports each at the tokens that caused it, with what to write instead. (The output below is
abridged.)

```text
error: input `label` is never used
       help: use this input in the intended `path`, `base`, `query`, `headers`, `body`, or
             expression, or remove its declaration
   |
   |     GET list(label?: String) -> Vec<Issue> { paginate by_link(); }
   |              ^^^^^
```

The checks also cover what is easy to miss in review. Suppose that a branch goes to another host,
with `base "https://uploads.github.com";` in a scope. The token was written for the first one:

```text
error[E0277]: a secret does not follow a change of base
   |
   |         headers { "authorization" = "Bearer {token}"; }
   |                                     ^^^^^^^^^^^^^^^^ this inherited entry holds a `Secret`
   = note: declare this entry again with `override`, or remove it, under the new `base`
```

This one depends on a type, so it comes from `rustc`, which prints a few more lines about the trait
behind it.

## What a call does, and does not do

- **It is sent once.** Retries are off until you ask, and a request that may have been applied is
  repeated only when its method or its description says that this is safe.
- **It follows no redirect.** A `301` or a `302` is an error until you allow it with
  `with_redirects(max)`. Another origin never receives your credentials.
- **It adds no `User-Agent`.** GitHub and others refuse a request without one, so declare it.
- **It does not hang.** 30 seconds of silence end a call. A limit on the whole call is yours to set.
- **It does not print secrets.** Neither `Debug`, nor an error, nor a log shows a `Secret`.

## What is included

| | | Cargo feature |
|---|---|---|
| **Responses** | A type after the arrow, `None` for a `404`, your own enum for a status, JSON lines | `json` (default) |
| | Text, bytes, a stream of bytes, server-sent events | always |
| **Errors** | One type per client, which holds the API's own error body, decoded into your type | always |
| **Pagination** | Link headers, cursors, offsets and page numbers, as a stream of pages or items | always |
| **Retries** | Off until you ask, with `Retry-After`, backoff and jitter | always |
| **Bodies** | JSON and JSON lines | `json` (default) |
| | Flat and nested forms | `form` (default) |
| | Multipart, with files that reopen when a request is retried | `multipart` |
| | Compressed requests | `gzip-body` |
| **Compressed responses** | Decompression, once turned on for a client | `gzip`, `deflate`, `brotli`, `zstd` |
| **Credentials** | `Secret` values, `bearer`, `basic` and `api_key` | always |
| | Tokens that renew themselves | `auth` |
| | Refresh tokens that can be used only once | `rotating` |
| | AWS Signature Version 4, and helpers for other signatures | `sign` |
| **Rate limits** | Budgets fixed in advance or learned from response headers, shared by clones | `limit` |
| **Transport** | HTTPS through `rustls`, HTTP/2, the proxy of the system | `rustls`, `http2`, `system-proxy` (default) |
| | The TLS of the system, cookies, SOCKS proxies, a `tower` service | `native-tls`, `cookies`, `socks`, `tower` |
| **Testing** | A function in place of the network | always |
| | Scripted responses on a virtual clock, and a scripted local server | the crate `concord-testkit` |

```toml
[dependencies]
concord-api = { version = "1.1", features = ["auth", "limit", "multipart"] }

[dev-dependencies]
concord-testkit = "1.1"
```

Requests go through [`reqwest`](https://docs.rs/reqwest), and its types are the ones you meet when
you go below the description: `send_raw`, `edit_request` and middleware all work with them.

## Learn it

| | |
|---|---|
| [Getting started](https://gqsnt.github.io/concord_api/guide/getting-started.html) | The first client, and where to put it. |
| [The guide](https://docs.rs/concord-api/latest/concord_api/guide/index.html) | From [describing an API](https://docs.rs/concord-api/latest/concord_api/guide/describing/index.html) and [calling it](https://docs.rs/concord-api/latest/concord_api/guide/calling/index.html) to writing your own middleware. |
| [Recipes](https://docs.rs/concord-api/latest/concord_api/guide/recipes/index.html) | `axum`, error types, OAuth2, moving from `reqwest`, publishing a client. |
| [The reference of `api!`](https://docs.rs/concord-api/latest/concord_api/macro.api.html) | Every statement and its exact rules. |
| [Examples](https://github.com/gqsnt/concord_api/tree/main/examples) | Short complete programs. |
| [Larger descriptions](https://github.com/gqsnt/concord_api/tree/main/tests/apis/src) | Stripe, Slack, Kubernetes, Amazon S3 and others, as the tests compile them. |

The guide is the same text on the [website](https://gqsnt.github.io/concord_api/), which can search
it, and on docs.rs. To try an example from a clone of this repository:

```sh
cargo run -p examples --example pull_request  # offline: scopes, parts, Accept override
cargo run -p examples --example github        # live GitHub API
```

## Is it for you?

Concord pays off when an API has structure: several endpoints that share a prefix, an account, a
way to page or a way to fail. For two unrelated requests, use `reqwest` directly.

It is written by hand. There is no generator from OpenAPI, and there is no blocking client, no
WebAssembly support, and no OAuth authorization flow, though it renews and rotates tokens that
such a flow gave you.

## Crates

| Crate | |
|---|---|
| [`concord-api`](https://docs.rs/concord-api) | The library to depend on. |
| [`concord-testkit`](https://docs.rs/concord-testkit) | Scripted servers and transports, for your tests. |
| [`concord-core`](https://docs.rs/concord-core), [`concord-macros`](https://docs.rs/concord-macros), [`concord-extras`](https://docs.rs/concord-extras) | Its parts: the traits and the engine, `api!`, and the shipped formats, pagers and middleware. |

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
