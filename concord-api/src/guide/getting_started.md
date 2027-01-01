From an empty project to a typed call to a real API.

# Add the crate

```sh
cargo add concord-api
cargo add serde --features derive
cargo add tokio --features macros,rt-multi-thread
```

The package is `concord-api`, and Rust code imports it as `concord_api`. The package named `concord`
on crates.io is an unrelated program. The minimum supported Rust version is 1.88.

JSON, forms and HTTPS work as installed. Everything else is an optional [feature](crate#feature-flags),
named in the chapter that needs it:

```toml
[dependencies]
concord-api = { version = "1.1", features = ["auth", "limit"] }
```

# A first client

This is a complete program. Paste it into `src/main.rs` and run it: it reads a repository and its
newest issues from GitHub, without an account.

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

# What you wrote, and what is sent

A line applies to everything below it. The endpoint `issues` says only what is its own, and its
request is put together from three levels of the tree:

```rust
# use concord_api::{by_link, Json};
# #[derive(serde::Deserialize)] pub struct Issue { pub number: u64 }
# concord_api::api! { pub client Github { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; }
#     scope repo(owner: String, name: String) { path "repos/{owner}/{name}";
#         GET issues(state?: String, per_page?: u32) -> Vec<Issue> {
#             path "issues"; query { state; per_page; } paginate by_link(); } } } }
# fn main() -> github::Result<()> {
let github = Github::new();
let call = github.repo("tokio-rs", "tokio").issues().state("open").per_page(10);

let request = call.request()?; // builds the request, sends nothing
assert_eq!(
    request.url().as_str(),
    "https://api.github.com/repos/tokio-rs/tokio/issues?state=open&per_page=10",
);
assert_eq!(request.headers()["user-agent"], "my-app");
# Ok(())
# }
```

| Part of the request | Written on |
|---|---|
| `https://api.github.com`, `user-agent` | the client |
| `/repos/tokio-rs/tokio` | `scope repo` |
| `GET`, `/issues`, `?state=open&per_page=10` | the endpoint |

**The `user-agent` is not decoration.** Concord adds none of its own, and GitHub answers a request
without one with a `403`. Other APIs ask for a contact address in it.

The next chapter, [describing an API](crate::guide::describing), goes through the language step by
step.

# Where to put the client

`client Github` generates two names where the description stands: the type `Github`, and a module
`github` for what belongs to it, such as `github::Result` and `github::Error`. In a file that is
itself called `github.rs`, that makes `github::github::Result`. Name the file for its role instead,
and re-export both names once:

```rust
// src/client.rs
mod client {
    concord_api::api! {
        pub client Github {
            base "https://api.github.com";
            headers { "user-agent" = "my-app"; }
            GET zen() -> String { path "zen"; read concord_api::Text; }
        }
    }
}

// src/main.rs or src/lib.rs, next to `mod client;`
pub use client::{github, Github};

async fn motto(github: &Github) -> github::Result<String> {
    github.zen().await
}
# fn main() {}
```

| Your project | Layout |
|---|---|
| A few endpoints | The description in `src/client.rs`, re-exported as above. |
| Many resources | The client in one file and [a file for each resource](crate::guide::describing#one-client-in-several-files), with `github::extend!`. |
| A crate for others to use | The description in `src/lib.rs`: see [publishing a client](crate::guide::recipes#publishing-a-client-as-a-crate). |

# When the first call fails

An error names the endpoint and the status, and nothing that could be secret. The API's own
explanation is one method away:

```rust
# use concord_api::{fake, reply};
# concord_api::api! { pub client Github { base "https://api.github.com"; headers { "user-agent" = "my-app"; }
#     GET zen() -> String { path "zen"; read concord_api::Text; } } }
# #[tokio::main(flavor = "current_thread")]
# async fn main() {
# let github = Github::new().with_transport(fake(|_| Ok(reply(403, "Request forbidden by administrative rules."))));
if let Err(error) = github.zen().await {
    println!("{error}");             // refused: status 403, in github.zen
    println!("{}", error.details()); // the same, with the headers and the body
#   assert_eq!(error.to_string(), "refused: status 403, in github.zen");
#   assert!(error.details().to_string().contains("administrative rules"));
}
# }
```

[Observability](crate::guide::observability) has the rest: logs, metrics, and the request as built.
