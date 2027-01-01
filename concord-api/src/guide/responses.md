From a response to a value, or to an error worth reading.

Three rules cover most endpoints:

1. A `2xx` is a success. The nearest reader turns its body into the type after `->`.
2. Any other status is an error, which keeps the status, the headers and the start of the body. That
   includes a `3xx`: [no redirect is followed](crate::guide::resilience#redirects) until you allow it.
3. An endpoint with no `->` returns `()` and reads nothing.

# Readers

`read` names a reader for a node and everything below it. There is no default format.

| Reader | Produces |
|---|---|
| `Json` | Any type that `serde` can deserialize. |
| [`Text`](struct@crate::Text) | A `String`. |
| [`Binary`](struct@crate::Binary) | [`Bytes`](crate::bytes::Bytes). |
| [`read::Stream`](crate::read::Stream) | A [`ByteStream`](crate::ByteStream), handed over as it arrives. |
| [`read::JsonLines`](crate::read::JsonLines) | A stream with one JSON value per line. |
| [`read::Sse`](crate::read::Sse) | A stream of server-sent events. |

The first three hold a body in memory, at most 10 MiB of it. Change that where it is needed, with
`read Json.limit(50 * concord_api::MIB);`.

# When a status means something

A `404` may mean "no such thing" rather than "failure". Say so with an arm, written like the arm
of a `match`:

```rust
use concord_api::{fake, reply, Json};
# #[derive(serde::Deserialize, Debug, PartialEq)] pub struct Release { pub tag_name: String }
# #[derive(serde::Deserialize)] pub struct Stats { pub total: u64 }

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;

        scope repo(owner: String, name: String) {
            path "repos/{owner}/{name}";

            /// `None` when nothing was released yet.
            GET latest_release() -> Option<Release> {
                path "releases/latest";
                status { 404 => None }
            }
            /// `None` while GitHub is still counting.
            GET contributor_stats() -> Option<Vec<Stats>> {
                path "stats/contributors";
                status { 202 => None, 204 => Some(Vec::new()) }
            }
            /// Whether a pull request was merged. There is no body to read.
            GET is_merged(number: u64) -> bool {
                path "pulls/{number}/merge";
                status { 204 => true, 404 => false }
            }
        }
    }
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let github = Github::new().with_transport(fake(|_| Ok(reply(404, r#"{ "message": "Not Found" }"#))));
assert_eq!(github.repo("me", "new-project").latest_release().await?, None);
# Ok(())
# }
```

A `2xx` with no arm is still read as the inner type and returned as `Some`. An arm that needs the
response binds what it uses, and may end the call with `?`:

```rust
use concord_api::{json, Json};
# use serde::{Deserialize, Serialize};
# #[derive(Clone, Serialize)] pub struct NewIssue { pub title: String }
# #[derive(Deserialize)] pub struct Issue { pub number: u64 }

pub struct Created { pub issue: Issue, pub location: String }

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;

        POST create(owner: String, repo: String, issue: NewIssue) -> Created {
            path "repos/{owner}/{repo}/issues";
            body json(issue);
            status {
                2xx { body, headers } => Created {
                    issue: body,
                    location: headers.require("location")?.to_owned(),
                },
            }
        }
    }
}
# fn main() {}
```

# Errors

Every endpoint of a client fails with one type, such as `github::Error`. Its
[`kind`](crate::error::Kind) says what went wrong:

| Kind | What happened |
|---|---|
| `Build` | The request could not be built. Nothing was sent. |
| `Transport` | No complete response: a connection, a timeout, a body that broke off. |
| `Refused` | A status outside `2xx` that no arm handles, or the API's own problem returned by an arm. |
| `Mismatch` | A response that does not fit the description, such as a body that does not decode. |

`Refused` is about the status and not about a reason. A `404`, a redirect that was not followed and a
`500` from a server that crashed all have this kind: look at `status()` before you tell a user that
the API said no.

Declare the API's own error body once with `problem`, and every refusal carries it, decoded:

```rust
use concord_api::{error::Kind, fake, reply, Json};

#[derive(Debug, serde::Deserialize)]
pub struct Repository { pub full_name: String }

/// The body of GitHub's errors.
#[derive(Debug, serde::Deserialize)]
pub struct GithubProblem { pub message: String }

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;
        problem GithubProblem;

        GET repo(owner: String, name: String) -> Repository { path "repos/{owner}/{name}"; }
    }
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
let github = Github::new().with_transport(fake(|_| {
    Ok(reply(403, r#"{ "message": "API rate limit exceeded" }"#))
}));

let error = github.repo("rust-lang", "rust").await.unwrap_err();
assert_eq!(error.kind(), Kind::Refused);
assert!(error.is_status(403));
assert_eq!(error.problem().unwrap().message, "API rate limit exceeded");
assert_eq!(error.to_string(), "refused: status 403, in github.repo");
# }
```

Printing an error is safe in any log: it names the endpoint, the status and the place in the body
that did not decode, never a URL, a credential or a value. [`details()`](crate::Error::details)
is the version that shows the headers and the body, for when you decide to. It hides the value of
headers that usually carry credentials. [Observability](crate::guide::observability#why-did-this-call-fail)
lists what else an error can tell you.

# Streams

With `read concord_api::read::Stream;` the call returns once a successful head has arrived. The idle
timeout keeps watching while you read, and the call timeout, when set, covers the whole download.

[`JsonLines`](crate::read::JsonLines) and [`Sse`](crate::read::Sse) split a body into records, each
held to a size you choose. `try_map` gives those records a type, and lets an error that the API
reports inside its `200` become the client's own error:

```rust
use concord_api::read::{RecordFail, RecordStream, Sse, SseEvent, Step};
use concord_api::{fake, reply, Json};

#[derive(Debug, serde::Deserialize)]
pub struct BuildProblem { pub message: String }

concord_api::api! {
    pub client Builds {
        base "https://ci.example.com";
        read Json;
        problem BuildProblem;

        GET log(id: u64) -> RecordStream<String, builds::Error> {
            path "builds/{id}/log";
            read Sse::new(16 * concord_api::KIB).try_map(line).until_last_record();
        }
    }
}

fn line(event: SseEvent) -> Result<Step<String>, RecordFail<BuildProblem>> {
    Ok(match event.event.as_str() {
        "error" => return Err(RecordFail::problem(event.json()?)),
        "done" => Step::End,
        "queue" => Step::Skip,
        _ => Step::Next(event.data),
    })
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> builds::Result<()> {
let builds = Builds::new().with_transport(fake(|_| {
    Ok(reply(200, "data: compiling\n\ndata: linking\n\nevent: done\ndata:\n\n"))
}));

let mut log = builds.log(7).await?;
assert_eq!(log.try_next().await?.as_deref(), Some("compiling"));
assert_eq!(log.try_next().await?.as_deref(), Some("linking"));
assert_eq!(log.try_next().await?, None);
# Ok(())
# }
```

A reader of your own is one method; see [extending](crate::guide::extending#a-reader).
