Testing a client without its server.

# A function instead of a network

[`fake`](crate::fake) turns a function into a transport. It receives the request as it would be
sent, after middleware, and returns the response. Everything in between runs for real.

```rust
use concord_api::{fake, reply, Json};
# #[derive(serde::Deserialize)] pub struct Repository { pub full_name: String }
# concord_api::api! { pub client Github { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; }
#     GET repo(owner: String, name: String) -> Repository { path "repos/{owner}/{name}"; } } }

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
// In a test: `#[tokio::test]`
let github = Github::new().with_transport(fake(|request| {
    assert_eq!(request.url().path(), "/repos/rust-lang/rust");
    Ok(reply(200, r#"{ "full_name": "rust-lang/rust" }"#))
}));

let repo = github.repo("rust-lang", "rust").await?;
assert_eq!(repo.full_name, "rust-lang/rust");
# Ok(())
# }
```

Return `Err(TransportError::connect())` to play a network failure. To check only what would be
sent, skip the transport and look at `call.request()?`.

# Time

The crate `concord-testkit` is for tests that depend on time or on exact bytes:

```toml
[dev-dependencies]
concord-testkit = "1.1"
tokio = { version = "1", features = ["macros", "rt", "test-util"] }
```

It is **strict by default**: a test fails when the client sends a request that nothing was scripted
for, and when a scripted response was never used. A test that forgot something says so.

[`Script`] plays back a list of responses and records what it received. Under paused time, an hour
passes at once:

```rust
use concord_api::{Json, Retry};
use concord_testkit::Script;
use std::time::Duration;
use tokio::time::Instant;
# #[derive(serde::Deserialize)] pub struct Repository { pub stargazers_count: u64 }
# concord_api::api! { pub client Github { base "https://api.github.com"; read Json;
#     headers { "user-agent" = "my-app"; }
#     GET repo(owner: String, name: String) -> Repository { path "repos/{owner}/{name}"; } } }

# #[tokio::main(flavor = "current_thread", start_paused = true)]
# async fn main() -> github::Result<()> {
// In a test: `#[tokio::test(start_paused = true)]`
let script = Script::new();
script.answer(503).header("retry-after", "40");
script.ok_json(r#"{ "stargazers_count": 7 }"#);

let github = Github::new().with_transport(script.clone()).with_retry(Retry::standard());

let start = Instant::now();
assert_eq!(github.repo("me", "app").await?.stargazers_count, 7);
assert!(start.elapsed() >= Duration::from_secs(40));

let sent = script.requests();
assert_eq!(sent.len(), 2);
assert_eq!(sent[1].info().number(), 2); // the second attempt
script.assert_exhausted();
# Ok(())
# }
```

When the order of the calls is not fixed, script by route: `script.on("GET", "/repos/me/app")` takes
only that request, `.times(n)` or `.always()` takes several, and `.with_query`, `.with_header` and
`.with_json` ask for more.

A request that finds nothing scripted gets a `599`, and a line on stderr that names it and the
closest attempts. The check runs when the original script is dropped, so keep it in the test until
every call has finished, and give the client a clone. `script.assert_exhausted()` makes the second
half of the check earlier. Use `Script::new().lenient()` when a test queues spare responses on
purpose, or looks at the `599` itself.

A response can also arrive late (`.after`), pause between chunks (`.pause`), stall (`.stall`) or
break off (`.cut`), and `script.never()` is a server that says nothing at all.

# Bytes

[`Server`] is a small HTTP/1.1 server on `127.0.0.1` that keeps each request exactly as it
arrived. Point a client at it with `with_base`:

```rust,no_run
use concord_testkit::Server;
# concord_api::api! { pub client Github { base "https://api.github.com"; headers { "user-agent" = "my-app"; } GET ping() { path "zen"; } } }

# async fn example() -> Result<(), Box<dyn std::error::Error>> {
let server = Server::start().await;
server.on("GET", "/zen").reply(200).body("ok");

let http = concord_api::Http::with(|builder| builder.no_proxy())?;
Github::new().with_transport(http).with_base(server.url()).ping().await?;

assert_eq!(server.requests()[0].header("accept"), Some("*/*"));
# Ok(()) }
```

A server checks the same rules on drop. Use `Server::start().await.lenient()` to opt out.
The same conditions, `.times(n)` and `.always()` work here, and
`requests[0].json::<T>()` reads a body. Printing a recorded request leaves out its body and the
values that usually carry credentials; `full_debug()` prints everything.

[`Script`]: https://docs.rs/concord-testkit/latest/concord_testkit/struct.Script.html
[`Server`]: https://docs.rs/concord-testkit/latest/concord_testkit/struct.Server.html
