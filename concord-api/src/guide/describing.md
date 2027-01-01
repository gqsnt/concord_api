Turning an API's documentation into a description.

An HTTP API is a tree. Everything lives under a host, resources nest inside other resources,
and most of what a request needs (a credential, a version header, the way lists are paged) is
true of a whole branch rather than of one endpoint. A description keeps that shape, so each
fact is written once, at the level where it is true.

```rust
use concord_api::{by_link, json, Json, Secret};
# use serde::{Deserialize, Serialize};
# #[derive(Deserialize)] pub struct Repository { pub full_name: String }
# #[derive(Deserialize)] pub struct Issue { pub number: u64, pub title: String }
# #[derive(Clone, Serialize)] pub struct NewIssue { pub title: String }
# #[derive(Clone, Copy, Serialize)] #[serde(rename_all = "lowercase")]
# pub enum IssueState { Open, Closed, All }

concord_api::api! {
    /// A small part of the GitHub REST API.
    pub client Github(user_agent: String, token?: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = user_agent;
            "accept" = "application/vnd.github+json";
            "authorization" = "Bearer {token}";
        }
        read Json;

        scope repo(owner: String, name: String) {
            path "repos/{owner}/{name}";

            GET get() -> Repository;

            scope issues {
                path "issues";

                GET list(state?: IssueState, per_page?: u32) -> Vec<Issue> {
                    query { state; per_page; }
                    paginate by_link();
                }
                POST create(issue: NewIssue) -> Issue { body json(issue); }
            }
        }
    }
}

# fn main() -> github::Result<()> {
let github = Github::new("my-app").token("ghp_example");
let call = github.repo("rust-lang", "rust").issues().list().state(IssueState::Open);

let request = call.request()?; // builds the request, sends nothing
assert_eq!(
    request.url().as_str(),
    "https://api.github.com/repos/rust-lang/rust/issues?state=open",
);
# Ok(())
# }
```

# One client in several files

Keep the common base, authorization, reader and parts with the client. Add a module for
each group of resources. Here the inline modules stand for `repos.rs` and `users.rs`.
In `lib.rs`, replace the two module bodies with `pub mod repos;` and `pub mod users;`.

```rust
// lib.rs
concord_api::api! {
    pub client Github(token?: concord_api::Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "my-app";
            "authorization" = "Bearer {token}";
        }
        read concord_api::Json;
        part paging(page?: u32) { query { page; } }
    }
}

pub mod repos {
    // repos.rs
    #[derive(serde::Deserialize)]
    pub struct Issue { pub number: u64 }

    crate::github::extend! {
        scope repos(owner: String, name: String) {
            path "repos/{owner}/{name}";
            GET issues(..paging) -> Vec<Issue> { path "issues"; }
        }
    }
}

pub mod users {
    // users.rs
    #[derive(serde::Deserialize)]
    pub struct User { pub login: String }

    crate::github::extend! {
        GET users(..paging) -> Vec<User> { path "users"; }
    }
}

fn main() -> github::Result<()> {
    let github = Github::new().token("example");
    let issues = github.repos("me", "app").issues().page(2).request()?;
    let users = github.users().page(3).request()?;
    assert_eq!(issues.url().path(), "/repos/me/app/issues");
    assert_eq!(users.url().query(), Some("page=3"));
    assert_eq!(issues.headers()["authorization"], users.headers()["authorization"]);
    Ok(())
}
```

Both methods use the same middleware, transport and `github::Error`. A resource can define
its own parts before its scopes and endpoints. Move a part into the client to share it.
Qualify Rust names in shared expressions, or import them in every module that uses them.
For a client in `client.rs`, re-export the type and module in `lib.rs` with
`pub use client::{Github, github};`. See [the language reference](crate::api) for the
alternative `in crate::client;` form.

# The signature is for the caller, the block is for the wire

Read only the lines that start with `client`, `scope` or an HTTP method and you have the whole
interface a caller sees. The block under each line says where its inputs go in the request.
Concord checks that each input of a scope, endpoint or part is used. A visible client's own
inputs can also be used by resource modules in other files.

| In a signature | Means |
|---|---|
| `owner: String` | Required. It becomes an argument. |
| `per_page?: u32` | Optional. It becomes a setter, `.per_page(50)`, and is not sent unless set. |
| `labels: Vec<String>` | A list. In a query, its key is repeated for each item. |
| `milestone?: Option<u64>` | Three states: not set, set to nothing, or a number. |
| `token: Secret` | Text that is sent, and never printed. |
| `..page` | The inputs of a [part](#parts-share-across-branches). |

An input belongs to the node that declares it. Further down the tree it is named with its owner,
as `client.token` or `repo.owner`, so it is always clear where a value comes from.

# Levels

- **`client`** holds what is true of every request. It becomes the type you construct.
- **`scope`** groups endpoints under a shared path, a shared input or another host. It becomes a
  method that returns a handle, which callers can keep and reuse.
- **An endpoint** starts with its method and holds only what it adds.

A few habits lead to a tree that callers can guess:

1. Follow the URL. It is the structure that the provider already chose.
2. Give a scope an input, or at least two endpoints. A shared header alone is not worth a level.
3. Use the words of the provider's documentation.

# What a child inherits

| Statement | Going down the tree |
|---|---|
| `path` | Segments are joined, from the client to the endpoint. |
| `base`, `read`, `idle_timeout` | The nearest one applies. |
| `query`, `headers`, `status` | Inherited key by key. Changing a key takes `override`; dropping it takes `remove`. |
| `problem`, `middleware` | Declared on the client, for every endpoint. |
| `body`, `paginate`, `idempotent` | Belong to one endpoint. |

A child cannot change what it inherits by accident: writing an inherited key again without
`override` is a compile error, and so is an `override` of a key that is no longer inherited.
GitHub serves a pull request as JSON or as a diff at the same URL, chosen by `accept`:

```rust
use concord_api::{bytes::Bytes, Binary, Json};
# #[derive(serde::Deserialize)] pub struct Pull { pub title: String }

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers {
            "user-agent" = "my-app";
            "accept" = "application/vnd.github+json";
        }
        read Json;

        scope pull(owner: String, repo: String, number: u64) {
            path "repos/{owner}/{repo}/pulls/{number}";

            GET get() -> Pull;
            GET diff() -> Bytes {
                headers { override "accept" = "application/vnd.github.diff"; }
                read Binary;
            }
        }
    }
}

# fn main() -> github::Result<()> {
let pull = Github::new().pull("rust-lang", "rust", 1);
assert_eq!(pull.get().request()?.url(), pull.diff().request()?.url());
assert_eq!(pull.diff().request()?.headers()["accept"], "application/vnd.github.diff");
# Ok(())
# }
```

# Parts share across branches

Some facts repeat between branches that have no common parent. Every list in GitHub's API is
paged the same way, wherever it lives. A `part` names a group of inputs together with the
statements that place them, and `..page` adds the group to an endpoint as if it were written
there.

```rust
use concord_api::{by_link, Json};
# #[derive(serde::Deserialize)] pub struct Item { pub id: u64 }

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;

        part page(per_page?: u32, page?: u32) {
            query { per_page; page; }
            paginate by_link();
        }

        GET gists(..page) -> Vec<Item> { path "gists/public"; }

        scope org(login: String) {
            path "orgs/{login}";
            GET repos(..page) -> Vec<Item> { path "repos"; }
            GET members(role?: String, ..page) -> Vec<Item> { path "members"; query { role; } }
        }
    }
}

# fn main() -> github::Result<()> {
let members = Github::new().org("rust-lang").members().role("admin").per_page(100);
# assert_eq!(members.request()?.url().query(), Some("per_page=100&role=admin"));
# Ok(())
# }
```

A part adds nothing to the caller's interface: there is no type and no extra method, only the
setters on the endpoints that asked for them.

# A second host

A `base` can be written at any level. GitHub takes release files on another host, so that
endpoint declares its own. Inherited segments of the path still apply; an inherited secret does
not follow until you say so:

```rust
use concord_api::{Body, Json, Secret};
# #[derive(serde::Deserialize)] pub struct Asset { pub id: u64 }

concord_api::api! {
    pub client Github(token: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "my-app";
            "authorization" = "Bearer {token}";
        }
        read Json;

        scope release(owner: String, repo: String, id: u64) {
            path "repos/{owner}/{repo}/releases/{id}";

            GET assets() -> Vec<Asset> { path "assets"; }
            POST upload(name: String, file: Body) -> Asset {
                base "https://uploads.github.com";
                path "assets";
                headers { override "authorization" = "Bearer {client.token}"; }
                query { name; }
                body file;
            }
        }
    }
}
# fn main() {}
```

Leave out the `override` line and the compiler refuses the description: *a secret does not
follow a change of `base`*. Write `remove "authorization";` when the other host must not see it.

# Values are Rust

Placement is the language's job; everything else is an ordinary Rust expression. `Json`, `json`
and `by_link` above are items you import, not keywords, and your own can take their place.
An optional value reaches an expression as an `Option`, which is why `labels` above goes through
`as_ref().map(…)`: when it was not set, the entry is left out.

Values are written with `serde`, so an enum with `#[serde(rename_all = "lowercase")]` reads the
same in a path, a query and a JSON body. A template such as `"Bearer {token}"` is left out
entirely when it reads an optional input that was not set.

```rust
# use concord_api::Json;
# #[derive(serde::Deserialize)] pub struct Issue { pub number: u64 }
concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;

        GET issues(owner: String, repo: String, state?: String, r#type?: String, labels?: Vec<String>)
            -> Vec<Issue>
        {
            path "repos/{owner}/{repo}/issues";
            query {
                state;                                                // key and input agree
                r#type;                                               // a Rust keyword: sent as `type`
                "labels" = labels.as_ref().map(|all| all.join(","));  // any expression
            }
        }
    }
}
# fn main() -> github::Result<()> {
# let call = Github::new().issues("me", "app").r#type("bug").labels(["crash", "ui"]);
# assert_eq!(call.request()?.url().query(), Some("type=bug&labels=crash%2Cui"));
# Ok(())
# }
```

# What is checked for you

A description that compiles has no unused or unknown input, no placeholder that could be empty
in a URL, no key set twice by accident, no secret that quietly reaches another host, no endpoint
without a host, and no response type that its reader cannot produce. Mistakes in the language are
reported together, at your own tokens, with the line to write instead.

Mistakes in your own Rust are found by `rustc`, after those. The two most common ones point at the
type in the signature:

- **An input type implements `Clone`**, because a call can be cloned and sent again.
- **A type after `->` is one that the reader can produce**: `Deserialize` for `Json`.

`cargo fmt` does not format the inside of an `api!` block. At most it shifts the indentation, so the
layout of a description is yours to keep.

It cannot know whether the API agrees with you. [Test a call](crate::guide::testing) against a
recorded response, and look at [`request()`](crate::sample::library::Call::request) when in doubt.

The page of [`api!`](crate::api) covers every statement and its exact rules.
