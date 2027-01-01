Using a generated client.

One level of the tree is one method call. Required inputs are its arguments, optional inputs are
setters with the same name, and `.await` sends the request.

```rust,no_run
# use concord_api::{by_link, Json, Secret};
# #[derive(serde::Deserialize)] pub struct Repository { pub stargazers_count: u64 }
# #[derive(serde::Deserialize)] pub struct Issue { pub number: u64, pub title: String }
# concord_api::api! { pub client Github(user_agent: String, token?: Secret) {
#     base "https://api.github.com"; read Json;
#     headers { "user-agent" = user_agent; "authorization" = "Bearer {token}"; }
#     scope repo(owner: String, name: String) { path "repos/{owner}/{name}";
#         GET get() -> Repository;
#         GET issues(state?: String, per_page?: u32) -> Vec<Issue> {
#             path "issues"; query { state; per_page; } paginate by_link(); } } } }
# async fn example(token: String) -> github::Result<()> {
let github = Github::new("my-app").token(token);

let rust = github.repo("rust-lang", "rust");  // a handle: nothing is sent
let stars = rust.get().await?.stargazers_count;

let recent = rust.issues().state("open").per_page(10).send().await?;   // one page

let mut all = rust.issues().per_page(100).pages().items();             // every page
while let Some(issue) = all.try_next().await? {
    println!("#{} {}", issue.number, issue.title);
}
# let _ = (stars, recent); Ok(()) }
```

- An argument is the declared type or a reference to it. Text works for a `String` or a
  [`Secret`](crate::Secret), and an array or slice for a `Vec`.
- A setter also takes `None`, which unsets the option.
- Clients, handles and calls own their data. They are `Clone + Send + Sync` and cheap to clone:
  create one client, share it, and move calls into tasks.
- A paginated call has no `.await`. You write `.send()` for one page or `.pages()` for all of
  them, so the first page is never mistaken for the whole list. See
  [pagination](crate::guide::pagination).
- Dropping a call cancels it, and no further attempt starts.

# API options and Concord settings

An option of the API keeps its own name. A setting of Concord starts with `with_`:

| Setting | On | Does |
|---|---|---|
| `with_timeout(duration)` | client, call | Bounds the whole call: attempts, waits and reading the body. No limit by default. |
| `with_idle_timeout(duration)` | client, call | Ends a call when no data moves for this long. 30 seconds by default. |
| `with_attempt_timeout(duration)` | client, call | Bounds each attempt, so that a [retry](crate::guide::resilience) can follow a slow one. No limit by default. |
| `with_redirects(max)` | client, call | Follows up to this many [redirects](crate::guide::resilience#redirects). None by default: a `3xx` is an error. |
| `with_retry(policy)` | client, call | Turns [retries](crate::guide::resilience) on. Off by default. |
| `with_middleware(layer)` | client | Adds a layer that every request passes through. |
| `with_transport(transport)` | client | Replaces what sends the request. |
| `with_base(url)` | client | Sends everything, credentials included, to another server. |

A setting on a call replaces the client's for that call.

**A redirect is not followed until you allow it.** If you come from `reqwest`, which follows ten,
expect `refused: status 301` when a repository was renamed, and `302` from a download that lives on
another host. Allow it where the API documents one:

```rust
use concord_api::{fake, reply, reply_with, Json};
# #[derive(serde::Deserialize)] pub struct Repository { pub full_name: String }
# concord_api::api! { pub client Github { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; }
#     GET repo(owner: String, name: String) -> Repository { path "repos/{owner}/{name}"; } } }
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let github = Github::new().with_transport(fake(|request| {
    Ok(match request.url().path() {
        "/repos/me/old-name" => reply_with(301, &[("location", "/repositories/1")], ""),
        _ => reply(200, r#"{ "full_name": "me/new-name" }"#),
    })
}));

let error = github.repo("me", "old-name").await.err().unwrap();
assert!(error.is_status(301));

let moved = github.repo("me", "old-name").with_redirects(1).await?;
assert_eq!(moved.full_name, "me/new-name");
# Ok(())
# }
```

# More than the value

`.await` returns the endpoint's type. Other methods return more, or less:

```rust,no_run
# use concord_api::Json;
# #[derive(serde::Deserialize)] pub struct Repository { pub stargazers_count: u64 }
# concord_api::api! { pub client Github { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; }
#     scope repo(owner: String, name: String) { path "repos/{owner}/{name}";
#         GET get() -> Repository; } } }
# async fn example(rust: github::Repo) -> github::Result<()> {
// The value, with the status and the headers.
let answer = rust.get().send_full().await?;
let etag = answer.headers().get("etag").unwrap_or_default().to_owned();
let repository = answer.into_value();

// Only if it changed. `None` is a `304 Not Modified`.
let changed = rust.get().send_if_none_match(&etag).await?.into_value();

// The `reqwest` response, with no status rule applied and nothing read.
let raw = rust.get().send_raw().await?;

// The `reqwest` request, not sent. It holds the real credentials.
let request = rust.get().request()?;
# let _ = (repository, changed, raw, request); Ok(()) }
```

# The HTTP client underneath

Unless told otherwise, a client sends through [`Http`](crate::Http), a `reqwest` client that
follows no redirect, resends nothing on its own, and leaves bodies compressed. Adjust it with the
`reqwest` builder, or pass a `reqwest::Client` of your own:

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
# concord_api::api! { client Github { base "https://api.github.com"; headers { "user-agent" = "my-app"; } GET ping() { path "zen"; } } }
let http = concord_api::Http::with(|builder| builder.https_only(true))?;

let github = Github::new().with_transport(http.clone()); // clients can share one connection pool
# let _ = github; Ok(()) }
```

The [feature flags](crate#feature-flags) decide what the builder can do: `gzip`, `deflate`,
`brotli` and `zstd` make decompression available, `cookies` a cookie store, `socks` a SOCKS proxy.
`rustls` is the default TLS stack, and `native-tls` the one of the system.
