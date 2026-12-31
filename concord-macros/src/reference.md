Turns one description of an HTTP API into a typed client.

This page describes the whole language. To learn it step by step, start with the
[guide](https://docs.rs/concord-api/latest/concord_api/guide/index.html). Every example on it compiles, and those with a
`main` run against `concord_api::fake`, which replaces the network with a function.

# A first description

```rust
use concord_api::{fake, json, reply, Json, Secret};

#[derive(Debug, serde::Deserialize)]
pub struct Issue { pub number: u64, pub title: String }

concord_api::api! {
    /// The issues of GitHub's repositories.
    pub client Github(token: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "my-app";
            "authorization" = "Bearer {token}";
        }
        read Json;

        scope issues(owner: String, repo: String) {
            path "repos/{owner}/{repo}/issues";

            /// One issue; `None` when there is none.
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

#[tokio::main(flavor = "current_thread")]
async fn main() -> github::Result<()> {
    let github = Github::new("the-token").with_transport(fake(|request| {
        assert_eq!(request.url().as_str(), "https://api.github.com/repos/me/app/issues/7");
        assert_eq!(request.headers()["authorization"], "Bearer the-token");
        Ok(reply(200, r#"{ "number": 7, "title": "Crash on start" }"#))
    }));
    let issue = github.issues("me", "app").get(7).await?;
    assert_eq!(issue.unwrap().title, "Crash on start");
#   fn shared<T: Send + Sync + Clone + std::fmt::Debug>(_: &T) {}
#   shared(&github);
#   shared(&github.issues("me", "app"));
#   shared(&github.issues("me", "app").get(1));
    Ok(())
}
```

The signature of each node is what the caller sees; the block says how each input is sent
on the wire. `json`, `Json` and `Secret` are ordinary items of `concord_api`: the macro does not
define any data format, authentication scheme or pager. What follows `body`, `read`, `paginate`, `middleware`,
`idempotent` and `idle_timeout` is Rust, so you can supply your own reader, writer or pager
there. A type used in a description must be at least as visible as the client: a
`pub client` needs `pub` types.

# The structure of a description

A description holds one client. The client holds statements, then parts, then scopes and
endpoints. A scope holds statements, then scopes and endpoints. An endpoint holds
statements only.

| Node | Syntax | Generates |
|---|---|---|
| Client | `pub client Github(token: Secret) { … }` | The type `Github`, with `Github::new(token)`, and the module `github`. |
| Scope | `scope gists { … }`, `scope org(name: String) { … }` | A method `github.gists()` that returns a handle. Nothing is sent. |
| Endpoint | `GET get(id: String) -> Gist { … }`, or `…;` with no block | A method that returns a call. `.await` sends it. |
| Part | `part paged(page?: u32) { … }`, in the client's block | Nothing on its own. A node that names it (`..paged`) gets its inputs and statements. |

The methods are `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE` and `OPTIONS`;
`METHOD "PURGE"` names any other. Names are lower snake case, and a client name is upper
camel case. Scopes and endpoints inherit the client's visibility unless you specify a
Rust visibility such as `pub(crate) scope admin` or `pub(super) GET audit();`. The same
visibility applies to the factory method and its generated type. Enclosing modules still
limit access.

If you renamed the `concord-api` dependency to `http_api`, invoke `http_api::api!` and
write `crate http_api;` once inside the client, before parts and children. An external
crate path starts at the extern prelude. Use `crate crate::http_api;` for a re-export
at your crate root. This setting affects generated paths only.

```rust
# extern crate concord_api as http_api;
// In Cargo.toml: http_api = { package = "concord-api", version = "1.1" }
http_api::api! {
    pub client Github {
        crate http_api;
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read http_api::Text;

        GET zen() -> String { path "zen"; }
        /// Used by this crate only.
        pub(crate) GET octocat() -> String { path "octocat"; }
    }
}
# fn main() { let _ = Github::new().octocat(); }
```

`///` lines become generated documentation. The client, scopes and endpoints accept
`#[cfg(predicate)]` and `#[cfg_attr(predicate, cfg(...))]`. Only `cfg` attributes can
appear inside `cfg_attr`. Scopes and endpoints also accept `#[deprecated]` and
`#[doc(hidden)]`. Parts, inputs and statements cannot be gated individually.
Rust applies these conditions to the generated items **after** Concord checks the
description. Inactive declarations still need valid syntax, distinct names and used
inputs. For mutually exclusive descriptions with the same names, put `#[cfg(...)]`
on separate `api!` invocations.

**A node sets a value, and its children inherit it.** `base`, `read` and `idle_timeout` hold
one value, and the nearest one is used. An entry of `query` or `headers`, and an arm of
`status`, has a key: a key set above can be set again only with `override`, and removed only
with `remove`.
`path` appends segments to the paths above.

# One client in several files

Each client module supplies an `extend!` macro for use within the same crate. Put one
invocation per client in each resource module. Declare local parts first, then scopes and
endpoints. Methods appear directly on the original client.

```rust
// lib.rs
concord_api::api! {
    pub client Github(token: concord_api::Secret) {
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
            GET list(..paging) -> Vec<Issue> { path "issues"; }
        }
    }
}

fn main() -> github::Result<()> {
    let sdk = Github::new("example");
    let call: github::Call<repos::github::repos::List> = sdk.repos("me", "app").list().page(2);
    assert_eq!(call.request()?.url().query(), Some("page=2"));
    Ok(())
}
```

- The client type and its generated module must be available at the crate root by default.
  If they live in `client.rs`, re-export both with `pub use client::{Github, github};` or
  write `crate::client::github::extend! { in crate::client; GET ping(); }`.
  The usual name conversion applies, so `GitHub` generates `git_hub` and `Github` generates `github`.
- The resource module gets a local `github` module for its handles and endpoint markers.
  It uses the original `github::Call`, `github::Endpoint` and `github::Result`. The client
  keeps its transport, credentials, middleware and problem type. Endpoint names in logs
  are unchanged by the file layout. Rust rejects duplicate inherent methods across files.
- Client statements and parts apply with the same inheritance, `override`, `remove` and
  cross-base secret checks as inline declarations. Put shared parts in `api!`. Parts in
  an extension are local to it. A client with explicit visibility can supply inputs and
  parts used only in other files, so Concord cannot report those declarations as unused.
- Rust expressions in inherited request and response rules and types in shared parts
  resolve in the resource module. Use qualified paths such as `concord_api::Json` and
  `crate::model::Filter`, or import the names there. Middleware is constructed once in
  the client module. Gate a resource module with the same `cfg` as its client.

# Inputs

| Syntax | Meaning |
|---|---|
| `title: String` | Required: an argument of the method, in the order written. |
| `page?: u32` | Optional: a setter `.page(2)` on the call (or on the client or the handle, for one of their inputs). Not sent when it is not set. `.page(None)` unsets it. |
| `milestone: Option<u64>` | Required, and may be `None`. |
| `labels: Vec<String>` | A list. In a query, the key is sent once for each item. |
| `labels?: Vec<String>` | An optional list: `.labels(["bug", "docs"])`. Not sent when not set, nor when empty. |
| `token: Secret` | Text that is never printed. Its header is marked sensitive. |
| `..paged` | The inputs of the part `paged`: on the method, they come after the node's own. On the wire, its entries come before the node's own ("The order on the wire", below). |

An argument accepts the type itself, a reference to it (which is cloned), text for a
`String` or a `Secret`, and an array or a slice for a `Vec` (`["bug", "docs"]`). An input
owns its data: its type implements `Clone` and borrows nothing. A description declares no
defaults: a default belongs to the provider. `milestone?: Option<u64>` has three states: not
set, set to nothing (`.milestone(None::<u64>)`), and set to a number.

**Where an input can be used.** In its own node and in every node below it. A bare name is an input of the
node where the statement appears; an input of a node above is named with its owner:
`client.token`, `repo.owner`. An optional input cannot fill a placeholder in `base` or
`path`. Concord reports unused inputs except those declared directly on a client with
explicit visibility, which can be used in a separate resource module.
A field in `client.id` uses the client's input. It cannot satisfy a separate `id` declared
on the endpoint. A format capture such as `format!("{id}")` uses the input unless a
local binding shadows it. Concord can inspect Rust expressions in macro arguments but
cannot expand another macro to determine what it uses.

A scope's input fills a placeholder in the scope's own `path`, and the endpoints below qualify
it with its owner (`repo.owner`) when they use it again:

```rust
# use concord_api::{fake, reply, Json};
# #[derive(serde::Deserialize)] pub struct Tag { pub name: String }
# #[derive(serde::Deserialize)] pub struct Commit { pub sha: String }
# concord_api::api! { client Github { base "https://api.github.com"; read Json; headers { "user-agent" = "my-app"; }
scope repo(owner: String, name: String) {
    path "repos/{owner}/{name}";
    GET tags() -> Vec<Tag> { path "tags"; }
    GET commits_by_owner() -> Vec<Commit> { path "commits"; query { "author" = repo.owner; } }
}
# } }
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
# let github = Github::new().with_transport(fake(|request| {
#     assert_eq!(request.url().as_str(), "https://api.github.com/repos/dtolnay/syn/commits?author=dtolnay");
#     Ok(reply(200, "[]"))
# }));
let syn = github.repo("dtolnay", "syn");
syn.commits_by_owner().await?;   // GET https://api.github.com/repos/dtolnay/syn/commits?author=dtolnay
# Ok(())
# }
```

A **secret** is placed like any value: `headers { "authorization" = "Bearer {token}"; }`,
`query { "key" = key; }`, `body form { client_secret; }`. It is bound to the `base`
that applies where it is written. Under another `base` further down, the entry must be
written again (`override`) or removed, or the description does not compile. A caller's
`with_base(…)` is not such a `base`: it replaces the whole `base` (scheme, host, port and
path prefix), keeps every `path`, and sends every entry, secrets included, to the new server
just as to the old one. It is the caller's own decision.

```rust
# use concord_api::{fake, reply, Json, Secret};
# #[derive(serde::Deserialize)] pub struct Gist { pub id: String }
# concord_api::api! { client Github(token: Secret) { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; "authorization" = "Bearer {token}"; } GET gists() -> Vec<Gist> { path "gists"; } } }
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let github = Github::new("t").with_base("https://github.example.com/api/v3");
# let github = github.with_transport(fake(|request| {
#     assert_eq!(request.url().as_str(), "https://github.example.com/api/v3/gists");
#     assert_eq!(request.headers()["authorization"], "Bearer t");
#     Ok(reply(200, "[]"))
# }));
github.gists().await?;   // GET https://github.example.com/api/v3/gists, with the token
# Ok(())
# }
```

# Statements

| Statement | Declares | Client | Part | Scope | Endpoint |
|---|---|---|---|---|---|
| `base` | Where the URL starts. | yes | yes | yes | yes |
| `path` | The path segments that this node adds. | yes | no | yes | yes |
| `query { }` | Query pairs, for this node and below. | yes | yes | yes | yes |
| `headers { }` | Headers, for this node and below. | yes | yes | yes | yes |
| `body` | The request body. | no | yes | no | yes |
| `read` | How the response body is read. | yes | yes | yes | yes |
| `status { }` | What a status means here. | yes | yes | yes | yes |
| `problem` | The type of the API's own error body. | yes | no | no | no |
| `paginate` | This endpoint is paginated. | no | yes | no | yes |
| `idempotent` | Whether the request may be sent twice. | no | yes | no | yes |
| `middleware` | A value that every request goes through. | yes | no | no | no |
| `idle_timeout` | How long the server may stay silent during the calls below. | yes | yes | yes | yes |

Each statement appears at most once in a node, except `middleware`. The examples below hide
the lines around each endpoint; each one compiles inside a client with
`base "https://api.github.com"; read Json;`.

**`base`** is a template: the scheme, the host, an optional port and an optional path prefix.
A placeholder in the host fills one label, or part of one (`"https://api-{region}.example"`).
`base url;` takes one input of type `concord_api::Base` (a server whose address the caller
provides).

```rust
# use concord_api::Json;
# concord_api::api! { client Service(region: String) { read Json;
base "https://{region}.api.example.com/v2";
# GET ping() -> String; } }
```

**`path`** adds path segments, joined with a single `/`. `{x}` fills one segment, or part of
one, encoded; `{*x}` fills whole segments and may contain `/`. The URL ends with `/` when the
last `path` does, or the `base` when no `path` follows.

```rust
# use concord_api::Json;
# #[derive(serde::Deserialize)] pub struct Contents { pub sha: String }
# concord_api::api! { client Github { base "https://api.github.com"; read Json; headers { "user-agent" = "my-app"; }
GET file(owner: String, repo: String, file: String) -> Contents {
    path "repos/{owner}/{repo}/contents/{*file}";
}
# } }
```

**`query { }`** and **`headers { }`** hold entries (the next section).

```rust
# use concord_api::Json;
# #[derive(serde::Deserialize)] pub struct Found { pub total_count: u64 }
# concord_api::api! { client Github { base "https://api.github.com"; read Json; headers { "user-agent" = "my-app"; }
GET search(q: String, page?: u32) -> Found {
    path "search/repositories";
    query { q; page; "sort" = "stars"; }
    headers { "accept" = "application/vnd.github+json"; }
}
# } }
```

**`body`** accepts an expression that returns a `concord_api::Body`, a `&Body`, or a
`Result` of one of these. For an optional body, return `Option<B>` or
`Result<Option<B>, E>`, where `B` is a writer result for a present body. A whole-body
`None` omits the body and its inferred `Content-Type`. For `payload?: Body` or
`payload: Option<Body>`, the expression sees `payload` as an `&Option<Body>`.
Write `body payload.as_ref();` to pass an `Option<&Body>`.

The other form builds a body from entries, as in `body json { title; body; }`.
In a body of entries, a `None` leaves out the entry.

```rust
# use concord_api::{json, Body, Json};
# #[derive(serde::Deserialize)] pub struct Task { pub id: u64 }
# concord_api::api! { client Tracker { base "https://tracker.example.com"; read Json;
POST create(title: String, labels: Vec<String>, milestone?: u64) -> Task {
    body json { title; labels; milestone; }     // "milestone" only when it is set
}
POST asset(release: u64, zip: concord_api::bytes::Bytes) {
    path "releases/{release}/assets";
    body Body::new(zip.clone(), "application/zip");   // `zip` is a `&Bytes`: clone it
}
PUT upload(payload?: Body) {
    body payload.as_ref();
}
# } }
```

**Multipart.** With the `multipart` feature of `concord_api`, `multipart()` starts a
`multipart/form-data` body. `.text(name, value)` and `.file(name, file_name,
content_type, bytes)` add parts in the order written. `.finish()` returns
`Result<Body, MultipartError>`, which `body` accepts as it is; an `Err` is a Build error, and
nothing is sent. On the wire, each part is a line `--boundary`, its header lines spelled
exactly as below, an empty line, then its bytes. A line `--boundary--` ends the body, and
every line ends with `\r\n`. A quote in a name is encoded as `%22`. A body held in memory uses the boundary
`concord-00000000000000000000000000000000`, or the next number when the parts contain that
text; a body with a stream part uses a random boundary.

```rust
# use concord_api::{fake, multipart, reply, Json};
# concord_api::api! { client Album { base "https://photos.example.com"; read Json;
POST photo(caption: String, file_name: String, jpeg: concord_api::bytes::Bytes) -> String {
    path "photos";
    body multipart()
        .text("caption", caption)
        .file("photo", file_name, "image/jpeg", jpeg.clone())
        .finish();
}
# } }
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> album::Result<()> {
let album = Album::new().with_transport(fake(|request| {
    let boundary = "concord-00000000000000000000000000000000";
    let content_type = format!("multipart/form-data; boundary={boundary}");
    assert_eq!(request.headers()["content-type"], content_type);
    let body = request.body().and_then(|body| body.as_bytes()).unwrap();
    let wire = concat!(
        "--concord-00000000000000000000000000000000\r\n",
        "Content-Disposition: form-data; name=\"caption\"\r\n",
        "\r\n",
        "The mast\r\n",
        "--concord-00000000000000000000000000000000\r\n",
        "Content-Disposition: form-data; name=\"photo\"; filename=\"mast.jpg\"\r\n",
        "Content-Type: image/jpeg\r\n",
        "\r\n",
        "<the bytes of the file>\r\n",
        "--concord-00000000000000000000000000000000--\r\n",
    );
    assert_eq!(body, wire.as_bytes());
    Ok(reply(201, r#""ph-7""#))
}));
let jpeg = concord_api::bytes::Bytes::from_static(b"<the bytes of the file>");
album.photo("The mast", "mast.jpg", jpeg).await?;
# Ok(())
# }
```

**`read`** names a reader: `Json`, `Text`, `Binary` or `concord_api::read::Stream`; for records,
`concord_api::read::JsonLines::new(n)` or `concord_api::read::Sse::new(n)`; or your own. There is no default format: a client declares `read Json;` once, and an endpoint
that differs declares its own.

```rust
# use concord_api::{Json, Text, ByteStream};
# concord_api::api! { client Github { base "https://api.github.com"; read Json; headers { "user-agent" = "my-app"; }
GET zen() -> String { path "zen"; read Text; }
/// GitHub answers with a redirect: call it with `.with_redirects(1)`.
GET zipball(owner: String, repo: String) -> ByteStream {
    path "repos/{owner}/{repo}/zipball";
    read concord_api::read::Stream;
}
# } }
```

**`status { }`** holds arms, and `status exhaustive { }` leaves nothing to the reader (see "Status arms"
below).

```rust
# use concord_api::Json;
# concord_api::api! { client Github { base "https://api.github.com"; read Json; headers { "user-agent" = "my-app"; }
GET is_starred(owner: String, repo: String) -> bool {
    path "user/starred/{owner}/{repo}";
    status { 204 => true, 404 => false }
}
# } }
```

**`problem`**, on the client, names the type of the API's own error body: a type that the
reader can read (`Deserialize`, for `Json`). `e.problem()` returns it for every call that
ends in a Refused error. The client's reader reads it, unless the line names another
reader: `problem S3Problem read Xml;`.

```rust
# use concord_api::Json;
# #[derive(Debug, serde::Deserialize)] struct Problem { message: String }
# concord_api::api! { client Github { base "https://api.github.com"; read Json; headers { "user-agent" = "my-app"; }
problem Problem;
# GET ping() -> String; } }
```

**`paginate`** adds `.pages()` to the call. Inside it, an input refers to its *slot* on
the call, not to its value. `concord_api` ships eight pagers, and your own closure works too:

| Pager | The next page comes from |
|---|---|
| `by_link()` | The `Link` header. |
| `by_next_url(f)` | A URL in the body. |
| `by_cursor(after, f)` | A cursor in the body, set on the input `after`. |
| `by_page(page, first)` | The next page number, until a page is empty. |
| `by_page_bounds(page, f)` | The current and last page numbers in the body. |
| `by_offset(offset)` | An offset, moved by the number of items received. |
| `by_offset_limit(offset, limit)` | The same, ending on a short page. |
| `concord_api::page::by_offset_total(offset, f)` | The same, ending at a total in the body. |

```rust
# use concord_api::{by_cursor, Json};
# #[derive(serde::Deserialize)] struct Page { items: Vec<String>, next: Option<String> }
# concord_api::api! { client Shop { base "https://shop.example.com"; read Json;
GET list(cursor?: String) -> Page {
    query { cursor; }
    paginate by_cursor(cursor, |page: &Page| page.next.clone());
}
# } }
```

With `paginate by_offset_limit(offset, limit);` the first request carries what the caller
set and nothing more: without `.offset(…)` it has no `offset` pair (the offset counts as 0),
and without `.limit(…)` no `limit` pair. Each following request carries `offset` increased by
the number of items received. The pages end with an empty page, or with a page shorter than the
`limit` that the caller set; when no `limit` is set, only an empty page ends them.
If the service guarantees full pages until the last one and has a default page size of 20,
write `paginate by_offset(offset).stop_on_short_page(limit, 20);` to end on a short page
even with the limit omitted. The default is used for stopping and an omitted `limit` stays
off the query. If the service lowers its default, this walk can end early.

**`idempotent`** marks an endpoint whose request may be sent twice. `GET`, `HEAD`,
`OPTIONS`, `PUT` and `DELETE` already are; `idempotent false;` removes the mark. Its value
is any `bool` expression.

```rust
# use concord_api::{json, Json};
# concord_api::api! { client Payments { base "https://payments.example.com"; read Json;
POST charge(key: String) -> String { headers { "idempotency-key" = key; } idempotent; }
# } }
```

**`middleware`** declares a value that implements `concord_api::Middleware`, such as a signer
of your own, or `concord_api::auth::Renewed` for a token that is renewed. It appears on the
client, as often as needed, and each value is built once, in `new`, from the client's
required inputs.

```rust
# use concord_api::{Json, Middleware, Next, Secret};
# use concord_api::transport::{TransportError, TryInfo};
# struct Signed(Secret);
# impl Middleware for Signed {
#     async fn handle(&self, request: concord_api::reqwest::Request, info: TryInfo, next: Next<'_>)
#         -> Result<concord_api::reqwest::Response, TransportError> { next.send(request, info).await }
# }
# concord_api::api! { client Hooks(key: Secret) { base "https://hooks.example.com"; read Json;
middleware Signed(key.clone());
# GET ping() -> String; } }
```

**`idle_timeout`** sets the idle timeout of the calls below, for example for a long poll.
Its value is a `std::time::Duration` expression.

```rust
# use concord_api::Json;
# use std::time::Duration;
# concord_api::api! { client Queue { base "https://queue.example.com"; read Json;
GET updates(wait?: u64) -> Vec<String> {
    query { wait; }
    idle_timeout Duration::from_secs(wait.unwrap_or(0) + 10);
}
# } }
```

**`part`** is a named group of inputs with the statements that use them. Declare shared
parts after the client's statements and local parts at the start of an extension. A part
cannot hold `path`, `problem`, `middleware` or a child.

```rust
# use concord_api::{by_page, Json};
# #[derive(serde::Deserialize)] pub struct Repository { pub full_name: String }
# #[derive(serde::Deserialize)] pub struct Issue { pub number: u64 }
# concord_api::api! { client Github { base "https://api.github.com"; read Json; headers { "user-agent" = "my-app"; }
part paged(page?: u32, per_page?: u32) {
    query { page; per_page; }
    paginate by_page(page, 1);
}
GET repos(..paged) -> Vec<Repository> { path "user/repos"; }
GET issues(state: String, ..paged) -> Vec<Issue> { path "issues"; query { state; } }
# } }
```

# Entries, `override` and `remove`

Query and header keys are literal. A placeholder such as `"metadata[{key}]"` in a key
is an error. For a dynamic key, use `edit_request` and the request URL's
`query_pairs_mut()` or the request's `headers_mut()`.

An entry of `query`, `headers` or a body of entries is one of these:

| Syntax | Meaning |
|---|---|
| `page;` | The key `page`, with the value of this node's input `page`. |
| `"perPage" = per_page;` | The key as written; the value is an input. |
| `"v" = "2";`, `"x-version" = "v{version}";` | Fixed text, or a template with placeholders. |
| `"labels" = labels.join(",");` | Any Rust expression. |
| `override "k" = …;` | Replace an entry set above (not in a body). |
| `remove "k";` | Stop sending an entry set above (not in a body). |

The value is serialized by `serde`: a list repeats its key, and `None` writes nothing. An
entry is not sent when a placeholder of its template reads a `None`. In `headers`, `user_agent;` is rejected:
write `"user-agent" = user_agent;`. `host` cannot be a key, because the host comes from the
`base`.

```rust
# use concord_api::{fake, reply, Json, Secret};
# use std::collections::HashMap;
concord_api::api! {
    client Github(token: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "my-app";
            "authorization" = "Bearer {token}";
            "accept" = "application/vnd.github+json";
        }
        read Json;

        GET emojis() -> HashMap<String, String> {
            path "emojis";
            headers { remove "authorization"; override "accept" = "application/json"; }
        }
    }
}
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let github = Github::new("t").with_transport(fake(|request| {
    assert!(request.headers().get("authorization").is_none());
    assert_eq!(request.headers()["accept"], "application/json");
    Ok(reply(200, "{}"))
}));
github.emojis().await?;
# Ok(())
# }
```

**The order on the wire.** Query pairs and headers are sent in the order of the tree:
the client's, then each scope's from the top down, then the endpoint's. At each node, the
entries of the parts it names (in the order it names them) come before its own, and within
one block, entries keep the order in which they are written. An `override` keeps the
position of the entry it replaces.

```rust
# use concord_api::{fake, reply, Json};
concord_api::api! {
    client Tracker {
        base "https://tracker.example.com";
        query { "a" = "client"; }
        headers { "x-a" = "client"; }
        read Json;

        part view(lang?: String) {
            query { lang; }
            headers { "x-c" = "part"; }
        }

        scope issues {
            path "issues";
            query { "b" = "scope"; }
            headers { "x-b" = "scope"; }

            GET list(state: String, ..view) -> Vec<String> {
                query { state; }
                headers { "x-d" = "endpoint"; }
            }
        }
    }
}
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> tracker::Result<()> {
let tracker = Tracker::new().with_transport(fake(|request| {
    assert_eq!(request.url().query(), Some("a=client&b=scope&lang=fr&state=open"));
    let names: Vec<&str> = request.headers().keys().map(|name| name.as_str()).collect();
    assert_eq!(names, ["x-a", "x-b", "x-c", "x-d"]);
    Ok(reply(200, "[]"))
}));
tracker.issues().list("open").lang("fr").await?;
# Ok(())
# }
```

# Status arms

A 2xx is a success: the nearest reader reads its body into the type after `->`.
Any other status is a Refused error, a `3xx` included: no redirect is followed unless the caller
sets `with_redirects`. An arm handles a status itself, and a status that an
arm matches is not read by this rule (a `HEAD` reads nothing: see below):

| Syntax | Meaning |
|---|---|
| `404 => None` | An exact status, 100 to 599. Nothing is read. |
| `4xx { status } => …` | A class, `1xx` to `5xx`. An exact status takes precedence over a class. |
| `200 { body } => Some(body)` | `body` is read by the nearest reader. Rust infers its type. |
| `201 { body, headers } => …` | `headers` is a `&concord_api::Headers`; `status` an `http::StatusCode`. |
| `202 read Text { body } => …` | `body` is read by a reader of this arm. |
| `200 { body: issue } => …` | The same field under another name. A field that is not named is not available. |
| `override 404 => …`, `remove 404` | Replace or remove an arm set above. |

**`status exhaustive`** disables the automatic success reader for this node and its
descendants. An unmatched 2xx returns a Mismatch. Other unmatched statuses still use
the client's refusal and problem rules. The result can be an enum with no
`Deserialize` implementation. A reader written on an arm applies only to its `body`
binding and runs only when that arm matches.

```rust
use concord_api::{Json, read::Stream, ByteStream};
enum Export { File(Box<ByteStream>), Pending(u32) }
concord_api::api! {
    client Reports {
        base "https://reports.example";
        GET export() -> Export {
            status exhaustive {
                200 read Stream { body } => Export::File(Box::new(body)),
                202 read Json { body } => Export::Pending(body),
            }
        }
    }
}
```

**With the automatic success reader, `Option<T>` and `Result<T, E>` are read as `T`.** A 2xx that no arm
matches is read as a `T` and returned as `Some` or `Ok`. The arms produce the rest:
`404 => None`, `409 { body } => Err(body)`. So a 200 needs no arm of its own.

Write the outer standard wrapper literally, either by its bare name or by its canonical
`std::option::Option`, `core::option::Option`, `std::result::Result` or `core::result::Result`
path. A different name for the outer wrapper is a compile error, even if arms supply every value.
Qualify a custom type with the same name, for example `model::Option<T>`, to read it as an
ordinary type. A nested wrapper, such as the `Option` in `Vec<Option<T>>`, is part of the
reader's input type.

```rust
# use concord_api::Json;
# #[derive(serde::Deserialize)] struct Issue { title: String }
# #[derive(serde::Deserialize)] struct Merged { sha: String }
# #[derive(serde::Deserialize)] struct Conflict { message: String }
# concord_api::api! { client Github { base "https://api.github.com"; read Json; headers { "user-agent" = "my-app"; }
scope repo(owner: String, name: String) {
    path "repos/{owner}/{name}";
    GET issue(number: u64) -> Option<Issue> { path "issues/{number}"; status { 404 => None } }
    PUT merge(number: u64) -> Result<Merged, Conflict> {
        path "pulls/{number}/merge";
        status { 409 { body } => Err(body) }
    }
}
# } }
```

**An endpoint with no arrow returns `()`.** The body of a 2xx is not read:
`DELETE delete(id: String);` accepts a 204, or any 2xx. With an arrow, an arm produces a
value for an empty response without reading it: `204 => None`. There is no reader for "nothing".

**A `HEAD` with an arrow reads nothing,** so it needs no reader, and its arms produce every
value. It must have an arm for a 2xx (an exact status, or the class `2xx`), or it does not
compile. A status that no arm matches is not read either: a 2xx is a Mismatch (`no arm matches
this status`), any other status a Refused error. So `status { 200 => true, 404 => false }`
makes a `204` a Mismatch; `2xx => true` matches every 2xx.

```rust
# use concord_api::{fake, reply, Json};
# use concord_api::error::Kind;
# concord_api::api! { client Github { base "https://api.github.com"; read Json; headers { "user-agent" = "my-app"; }
HEAD exists(name: String) -> bool { path "users/{name}"; status { 200 => true, 404 => false } }
# } }
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let answers = std::sync::Mutex::new(vec![500, 204, 404, 200]);
let github = Github::new().with_transport(fake(move |_| {
    Ok(reply(answers.lock().unwrap().pop().unwrap(), ""))
}));
assert!(github.exists("1").await?);                                // 200
assert!(!github.exists("2").await?);                               // 404
assert_eq!(github.exists("3").await.unwrap_err().kind(), Kind::Mismatch);   // 204
assert_eq!(github.exists("4").await.unwrap_err().kind(), Kind::Refused);    // 500
# Ok(())
# }
```

**A body and a header together.** Bind both in one arm. `headers.require("location")?`
ends the call with a Mismatch when the header is missing; `?` on the API's problem ends it
with a Refused error. Match the whole class `2xx`: with an arm for `201` alone, any other 2xx
would be read into `Created` itself.

```rust
# use concord_api::{fake, json, reply_with, Json};
# use serde::Deserialize;
#[derive(Debug, Deserialize)]
struct Issue { title: String }

#[derive(Debug)]
struct Created { issue: Issue, location: String }

concord_api::api! {
    client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;

        POST create(owner: String, repo: String, title: String) -> Created {
            path "repos/{owner}/{repo}/issues";
            body json { title; }
            status {
                2xx { body, headers } => Created {
                    issue: body,
                    location: headers.require("location")?.to_owned(),
                },
            }
        }
    }
}
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let github = Github::new().with_transport(fake(|_| {
    Ok(reply_with(201, &[("location", "/issues/7")], r#"{ "title": "Crash" }"#))
}));
let created = github.create("me", "app", "Crash").await?;
assert_eq!((created.issue.title.as_str(), created.location.as_str()), ("Crash", "/issues/7"));
# Ok(())
# }
```

Your own function may build the value: it returns `Result<T, concord_api::Fail<P>>`, where
`P` is the problem type, and the arm calls `created(body, headers)?`. An arm cannot be
`async`.

# Names in an expression

Wherever you write Rust (an entry, `body`, an arm, `idempotent`, `idle_timeout`), an input
is a variable that **borrows** the input: `&T` for `title: T`, and `&Option<T>` for
`page?: T`. This is why the examples write `body Body::new(zip.clone(), …)`, and call
`wait.unwrap_or(0)` on a `&Option<u64>`. `client.token` is a reference too. There are two
exceptions: in `paginate` an input refers to its slot on the call, and in `middleware` only
the client's required inputs are available. A bare name
that is not an input resolves to whatever Rust finds in your module, and an input shadows an
item with the same name: refer to that item by its path (`body concord_api::form(form);`).

`?` in an entry or a `body` ends the call with a Build error. In an arm, it ends the call
with the API's problem, or with a Mismatch on a `concord_api::Fail`. It does not compile in
`paginate`, `idempotent`, `idle_timeout` and `middleware`.

# Settings that are not in a description

A description holds facts about the API. The caller's choices are settings, not statements:
there is no `timeout`, `retry` or `override read` statement.

| What | Where |
|---|---|
| A timeout for the whole call | `with_timeout(Duration)` on the client or on a call. No limit unless set. |
| A timeout for each attempt | `with_attempt_timeout(Duration)` on the client or on a call. No limit unless set. |
| Redirects | `with_redirects(max)` on the client or on a call. None is followed unless set, and another origin receives no credential. |
| Retries | `with_retry(Retry::standard())` on the client or on a call. Off until set. A call's policy replaces the client's. An author who knows the API's own retry rule ships it as a function next to the description (`pub fn retry() -> github::Retry`), and the caller passes it: `with_retry(retry())`. See the documentation of `concord_api::Retry` for a worked example. |
| The idle timeout | `with_idle_timeout(…)`; 30 seconds by default. The description's `idle_timeout` takes precedence over the client's, and the call's over both. |
| Another server | `with_base(…)` on the client. |
| What actually sends the request | `with_transport(…)`: `concord_api::Http`, a `reqwest::Client`, `concord_api::fake(…)`. |
| The caller's own middleware | `with_middleware(…)`; it runs before the description's. |
| The request as built | `request()`, `edit_request(…)` on a call. |
| The status and headers alongside the value | `send_full()` returns a `concord_api::Answer`. |
| Another reader for one endpoint | `read` on that endpoint: the nearest one is used. `override` is for keys only. |

Defaults for every call are set once, on the client:

```rust
# use concord_api::{fake, reply, Json, Retry};
# use std::time::Duration;
# concord_api::api! { client Files { base "https://files.example.com"; read Json;
#     GET list() -> Vec<String>;
#     PUT upload(data: String) { body concord_api::Body::new(data.clone(), "text/plain"); } } }
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> files::Result<()> {
let files = Files::new()
    .with_timeout(Duration::from_secs(5))
    .with_retry(Retry::standard());
# let files = files.with_transport(fake(|_| Ok(reply(200, "[]"))));
# files.list().await?;
files.upload("big").with_timeout(Duration::from_secs(60)).await?;   // this call only
# Ok(())
# }
```

# What the macro generates

For `pub client Github`, with a scope `issues` and an endpoint `get` in it:

| Item | What it is |
|---|---|
| `Github` | The client: `Send + Sync + Clone + Debug`. Clones share the transport and the middleware. |
| `Github::new(…)` | Takes the required inputs of the client, in order. |
| `with_retry`, `with_timeout`, `with_idle_timeout`, `with_attempt_timeout`, `with_redirects`, `with_base`, `with_transport`, `with_middleware` | The client's settings. Each returns the changed client. |
| `github.issues()` | A method for each child. A setter for each optional input of the client. |
| `github::Issues` | The handle of the scope. |
| `github::issues::Get` | The endpoint type. Its page shows the request, inputs, options and what a send returns. |
| `github::Call<github::issues::Get>` | The value returned by `Issues::get`. `.await` (or `send()`) sends it; `send_full()`, `send_raw()`, `request()`, `into_request()`, `edit_request(…)`, `read_response(…)`, `with_retry`, `with_timeout`, `with_idle_timeout`, `with_attempt_timeout`, `with_redirects`; `send_if_none_match(etag)` on a `GET` or `HEAD`; with `paginate`, `pages()` and no `.await`. Calls are `Send + Sync + Clone`. |
| `github::Endpoint` | The client's sealed trait. Each endpoint type implements it, with the value of a successful send as `Value`. |
| `github::Error` | `concord_api::Error<P>`, where `P` is the `problem` type (`()` without one). Every endpoint returns this error type. |
| `github::Result<T>` | `Result<T, github::Error>`. |
| `github::Retry` | `concord_api::Retry<P>`, the policy type that `with_retry` accepts. It is only the type: it holds none of the author's retry rules. |

See the module `concord_api::sample` for a generated client shown in full.

**A conditional `GET`.** `send_if_none_match(etag)` sends `If-None-Match` with the text exactly
as given: pass the ETag as it arrived, quotes included (`"\"v1\""`, `W/"v1"`). It returns a
`concord_api::Answer<Option<T>>`: `None` for a `304` that no arm matches, `Some(value)` for any
other response, and the headers in both cases, so you also get the next ETag.

```rust
# use concord_api::{fake, reply_with, Json};
# #[derive(serde::Deserialize)] pub struct Repository { pub full_name: String }
# concord_api::api! { client Github { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; }
#     GET repo(owner: String, name: String) -> Repository { path "repos/{owner}/{name}"; } } }
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let github = Github::new().with_transport(fake(|request| {
    assert_eq!(request.headers()["if-none-match"], "\"v1\"");
    Ok(reply_with(304, &[("etag", "\"v1\"")], ""))
}));
let answer = github.repo("me", "app").send_if_none_match("\"v1\"").await?;
assert_eq!(answer.status(), 304);
assert!(answer.value().is_none());                         // unchanged
assert_eq!(answer.headers().get("etag"), Some("\"v1\""));
# Ok(())
# }
```

Concord reserves no prefix for Rust items or trait methods in the surrounding module.
The spelling rules below apply to names in the description.

**Names that you may not use.** Every name of an input, a scope, an endpoint or a part
is lower snake case: a letter `a`–`z` first, then `a`–`z`, `0`–`9` and `_`, with no `__`
and no trailing `_`. Rust keywords must be escaped with `r#`, and only input names
accept this spelling. For example, declare `r#type: String` and write
`query { r#type; }` or `body json { r#type; }` to send the wire key `type`. The setter of an
optional one is written the same way: `.r#type("bug")`.
An input cannot be named
`client`, nor take the name of a scope that encloses it (the scope that declares it included),
nor the name of another input of its node. Those are the only rules for a required input,
because it is an argument. An optional input becomes a setter on its receiver, and a child becomes a method on it, so
neither may take the name of a method that the receiver already has:

| Receiver | Its children and its optional inputs may not be named |
|---|---|
| Any | `clone`, and any name that starts with `with_` |
| The client | `new`, `call` (reserved for later; a scope with that name would also generate `github::Call`); and a child of the client also not `endpoint`, `error`, `result` or `retry` (`github::Endpoint`, `github::Error`, `github::Result`, `github::Retry`) |
| A scope | `call` |
| An endpoint (optional inputs) | `send`, `send_full`, `send_raw`, `send_if_none_match`, `request`, `into_request`, `edit_request`, `read_response`, `pages`, `at_url`, `into_future` |

An optional input and a child of one node may not share a name. An input of a part is
checked at each node that names the part. Every other name is allowed, including the keywords of the
language itself:

```rust
# use concord_api::Json;
# concord_api::api! { client Mail { base "https://mail.example.com"; read Json;
GET search(from?: String, to?: String, query?: String, path?: String, body?: String,
           status?: u16, read?: bool, call: String) -> Vec<String> {
    query { from; to; query; path; body; status; read; call; }
}
# } }
```

# When a description does not compile

The macro reports all its own messages in one build, and each one says what to write. A
mistake inside your own Rust (a type that is not `Deserialize`, a reader that does not fit) is
reported by `rustc` once those are fixed, sometimes more than once for a single mistake.

`cargo fmt` does not format the inside of an `api!` block. At most it shifts the indentation.
