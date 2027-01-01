Sending JSON, forms, files and streams.

`body` takes an ordinary expression that returns a [`Body`](crate::Body). The writers that Concord
ships are plain functions, so your own fits in the same place.

| Written | Sends |
|---|---|
| `body json(issue);` | JSON. |
| `body json { title; body; }` | A JSON object, one key per input. |
| `body form { grant_type; code; }` | `application/x-www-form-urlencoded`. |
| `body bracket_form(x);` | A form with nested keys, `a[b]` and `a[0]`. |
| `body multipart()….finish();` | A `multipart/form-data` form with files (feature `multipart`). |
| `body json_lines(records, max);` | One JSON value per line, under a bound. |
| `body gzip(json(x)?);` | Another body, compressed (feature `gzip-body`). |
| `body file;` | An input that is already a `Body`. |

# Entries

When a body is made of the endpoint's own inputs, list them as in `query`. An option that was not
set is left out, and three states stay three states:

```rust
use concord_api::{json, Json};
# #[derive(serde::Deserialize)] pub struct Issue { pub number: u64 }

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;

        PATCH update_issue(
            owner: String, repo: String, number: u64,
            title?: String, milestone?: Option<u64>,
        ) -> Issue {
            path "repos/{owner}/{repo}/issues/{number}";
            body json { title; milestone; }
        }
    }
}

# fn main() -> github::Result<()> {
let update = Github::new().update_issue("me", "app", 7);
let sent = |call: github::Call<github::UpdateIssue>| -> github::Result<String> {
    let request = call.request()?;
    let bytes = request.body().and_then(|body| body.as_bytes()).unwrap_or_default();
    Ok(String::from_utf8_lossy(bytes).into_owned())
};

assert_eq!(sent(update.clone().title("Typo"))?, r#"{"title":"Typo"}"#);
assert_eq!(sent(update.clone().milestone(3))?, r#"{"milestone":3}"#);
assert_eq!(sent(update.milestone(None::<u64>))?, r#"{"milestone":null}"#); // clears it
# Ok(())
# }
```

A [`Secret`](crate::Secret) may be an entry, which is how a token endpoint takes its
`client_secret`. A struct that contains one does not serialize, so it cannot slip into a body
unnoticed.

# Files and streams

A body in memory can be sent again when a request is retried. For anything large there are two
kinds of stream, and the difference is whether they can be reopened:

- [`Body::repeatable`](crate::Body::repeatable) takes a function that opens the source. Each
  attempt opens it again, so retries keep working. Use it for files.
- [`Body::stream`](crate::Body::stream) wraps a stream that exists once. The call gets a single
  attempt, whatever the retry policy says.

Opening a file as a stream takes two optional features of the Tokio crates:

```toml
[dependencies]
tokio = { version = "1", features = ["fs", "macros", "rt-multi-thread"] }
tokio-util = { version = "0.7", features = ["io"] }
```

```rust,no_run
use concord_api::{Body, Retry};
use std::{io, path::PathBuf};
use tokio_util::io::ReaderStream;
# concord_api::api! { client Uploads { base "https://uploads.example.com";
#     PUT put(name: String, size: u64, file: Body) {
#         path "{name}"; headers { "content-length" = size; } body file; } } }

# async fn upload(archive: PathBuf) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
let size = tokio::fs::metadata(&archive).await?.len();
let file = Body::repeatable(move || {
    let archive = archive.clone();
    async move { Ok::<_, io::Error>(ReaderStream::new(tokio::fs::File::open(archive).await?)) }
})
.content_type("application/zip");

Uploads::new().put("app.zip", size, file).with_retry(Retry::standard()).await?;
# Ok(()) }
```

# Forms with files

With the feature `multipart`:

```rust
use concord_api::{multipart, Body, Json};

concord_api::api! {
    pub client Photos {
        base "https://photos.example.com";
        read Json;

        POST upload(caption: String, photo: Body) -> u64 {
            body multipart()
                .text("caption", caption)
                .file("photo", "photo.jpg", "image/jpeg", photo)
                .finish();
        }
    }
}
# fn main() {}
```

For parts with headers of their own there are `multipart_mixed` and `multipart_related`.

# When something is wrong

An expression may return a `Result`. An error there, whether a value that does not serialize or
a check of your own, is a `Build` error: nothing is sent, and your error is its `source()`.
