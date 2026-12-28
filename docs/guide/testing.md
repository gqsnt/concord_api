# Testing a client

*[Concord](../../README.md) · [docs](../README.md) · guide · previous: [Pages](pages.md) · next: [What Concord promises](promises.md)*

This page shows how to test a client without a network: a fake transport for a plain response, a scripted transport on virtual time for a retry or a timeout, and a local server for the exact bytes that are sent.

| To test | Use | From |
|---|---|---|
| What a call sends, and what it makes of a response | `concord::fake(…)` | `concord-api` itself |
| A retry, a timeout, a body that stalls, on virtual time | `concord_testkit::Script` | `concord-testkit` |
| The bytes on the wire, with Concord's own HTTP client | `concord_testkit::Server` | `concord-testkit` |

The examples use three clients: `Tasks` ([an API is a tree](tour.md#an-api-is-a-tree-write-it-as-one)) and `Riot` ([what is shared is written once](tour.md#what-is-shared-is-written-once)), both from the tour, and `Files`, a client with a key and a signing middleware, whose `readme(repo)` is `GET {repo}/readme` with `read Text;`. All three are in `tests/tour` in the repository. The retry example defines its own client, `Stations`.

## A fake transport

```rust
let riot = Riot::new("test-key").with_transport(concord::fake(|request| {
    assert_eq!(request.url().host_str(), Some("europe.api.riotgames.com"));
    Ok(concord::reply(200, r#"{"puuid":"abc","gameName":"Faker","tagLine":"KR1"}"#))
}));

let account = riot.account(Europe).by_riot_id("Faker", "KR1").await?;
```

The fake replaces the transport. It receives the request as it is sent, after the middleware: for a signed API, the signed request. It returns a response (`concord::reply(status, body)`, or `concord::reply_with(status, headers, body)`), or a failure with its class. All of Concord runs for real on that response: retry, the status rule, the arms, the reader, the timeouts. Only the network is replaced. `reply` and `reply_with` panic on a status outside 100 to 999 or on an invalid header, because they are test helpers.

To simulate a failure before any head arrives, make the fake return an error:

```rust
use concord::error::{Class, Kind};
use concord::transport::TransportError;

let fake = concord::fake(|_| Err(TransportError::connect()));
let error = Tasks::new().with_transport(fake).get(7).await.unwrap_err();
assert_eq!(error.kind(), Kind::Transport);
assert_eq!(error.class(), Some(Class::Connect));
```

Behind `fake` is a trait with one method:

```rust
pub trait Transport: Send + Sync + 'static {
    async fn send(&self, request: reqwest::Request, info: TryInfo) -> Result<reqwest::Response, TransportError>;
}
```

`concord::Http` and `reqwest::Client` implement it, a function wrapped by `concord::fake` implements it, and your own type can implement it ([a transport](extending.md#a-transport); a server that never responds takes one line there). `info` tells the transport the name of the endpoint and the attempt number.

Your own reader is tested on its own, without a client, on a response made by `concord::reply` ([reading a success](responses-and-errors.md#reading-a-success)). A client whose description signs each request passes the signed request to the fake ([middleware or transport](middleware.md#middleware-or-transport)).

## What to add to `Cargo.toml`

`fake` and `reply` are in `concord-api`. The test kit is a separate crate, for your tests only: a dev-dependency, never a dependency of your library. Use the same release as the client. Until registry publication, follow the adjacent source path instructions in the [quick start](../../README.md#install).

```toml
[dev-dependencies]
concord-testkit = "5.0.0"
tokio = { version = "1", features = ["macros", "rt", "test-util"] }
```

`test-util` is the Tokio feature that `start_paused` needs.

## A script: a transport with virtual time

For common replies, use `script.ok_text(bytes)`, `ok_json(bytes)`, `created_json(bytes)` or `no_content()`. Pass encoded JSON bytes. Call `script.request_count()` to count received requests and `script.assert_exhausted()` to fail a test on unused steps. A recorded request exposes its `path()`, optional `query()` and `body_text()` for a buffered UTF-8 body.

`Script` plays back the attempts that a test scripts, one per send, in the order they were written, and records every request it receives. Under `#[tokio::test(start_paused = true)]`, time advances only when the test or the engine sleeps, so a one-hour wait takes no real time.

```rust
use concord_testkit::Script;
use std::time::Duration;
use tokio::time::Instant;

#[tokio::test(start_paused = true)]
async fn a_silent_server_ends_the_call_after_30_seconds() {
    let script = Script::new();
    script.never();                                  // this attempt never gets a response
    let tasks = Tasks::new().with_transport(script.clone());

    let start = Instant::now();
    let error = tasks.get(7).await.unwrap_err();
    assert_eq!(start.elapsed(), Duration::from_secs(30));
    assert_eq!(
        error.to_string(),
        "transport error: no response for 30 s (with_idle_timeout changes it), in tasks.get"
    );
}
```

| | |
|---|---|
| `script.answer(status: u16) -> Answer` | The next attempt gets a response with this status. Then, chained in one statement, each method taking the `Answer` and returning it: `.after(Duration)` (the head arrives later), `.header(name: &str, value: &str)`, `.body(piece: impl Into<Bytes>)` (one chunk per call), `.pause(Duration)` between chunks, `.stall()` (after its chunks, the body never ends and gives no more bytes), `.cut()` (after its chunks, reading the body fails, as when a connection is lost), `.declare_length(u64)` (a `content-length`: see below), `.read_upload()` and `.read_upload_paced(Duration)` (the request body is read first). |
| `script.fail(error: TransportError) -> Failure` | The next attempt fails before any head, with this error; `.after(Duration)`, `.read_upload()` and `.read_upload_paced(Duration)` work here too. |
| `script.never() -> Never` | The next attempt never gets a response. |
| `script.requests() -> Vec<Request>` | A copy of every request the script received, in order (below). |
| `script.unused() -> usize` | How many scripted attempts were not played. An attempt that finds nothing scripted gets a response with the status `599`, whose body names the attempt and the endpoint. When nothing else handles it, it is the final response: a call returns it as a Refused error, and `send_raw()` returns the response itself. An arm for that status handles it instead, and a retry rule of the test's own can ask for another attempt instead of returning it. So a test sees it only through what it asserts: check the result, and `unused()` or the number of `requests()`. |

**How a scripted body ends.** The chunks are given in order, with their pauses. Then the end decides: with nothing more, the body ends; with `.stall()`, it never ends; with `.cut()`, reading it fails with the error `concord_testkit::script::Cut`. A declared length (`.declare_length(n)`, or a `content-length` given to `.header`) comes first: the body gives at most `n` bytes, cutting the chunk that goes past them, and it ends as soon as `n` bytes are given, also with `.stall()` or `.cut()`. If the body closes before `n` bytes (its chunks are given, and it ends without `.stall()`), reading fails with `Cut`, as when a connection closes early; with `.stall()`, it stays pending.

**When an entry is added.** Each entry of a script, a response or a failure, answers one call of the transport: one attempt of the engine, unless a middleware of yours sends again inside it. `answer`, `fail` and `never` return a builder, and the entry is added to the script when that builder is dropped. A chain written as one statement is dropped at its `;`, so the entries are played in the order of the statements. A builder kept in a variable is added only when the variable goes out of scope: an entry scripted after it, while it is still alive, is played first. To add a header only in some cases, give the builder a block of its own (here `kind` is an `Option<&str>`):

```rust
{
    let answer = script.answer(429).body("{}");
    if let Some(kind) = kind {
        answer.header("x-rate-limit-type", kind);       // this statement drops the builder
    }
}                                                       // or here, when `kind` is `None`
script.answer(200).body("{}");                          // played after the `429`
```

**What a recorded request holds.** Each `Request` of `script.requests()` is the request as the transport received it, after the middleware:

| Method | Returns |
|---|---|
| `method()` | `&Method`: `Method::GET`, `Method::POST`, … |
| `url()` | `&Url` (`concord::reqwest::Url`): the whole URL, parsed, the same type as `request.url()` in a fake. Compare its text with `request.url().as_str()`; read its parts with `query_pairs()`, `path()` or `host_str()`. |
| `header(name: &str)` | `Option<&str>`: the first value of that header, or `None` when it is absent or when its value holds a byte other than visible ASCII or a tab (as `HeaderValue::to_str` decides: a value in UTF-8 beyond ASCII is `None` too; read it as bytes through `headers()`). `headers()` returns the whole `&HeaderMap`, repeated values and sensitive marks included. |
| `body()` | `Option<&[u8]>`: the bytes of a body held in memory; `None` for a request without a body and for a stream. `upload()` returns what the script read of a stream (`.read_upload()`): its `bytes()`, its `pieces()` and its `state()`. |
| `info()` | `&TryInfo`: `number()` is the attempt (1 for the first), `endpoint()` the name of the endpoint (`tasks.get`). |
| `at()` | `tokio::time::Instant`: when the request was handed to the transport, on virtual time. |

Clones of a script share its state: give one to the client, and keep one to inspect. A `Script` also works on a multi-thread runtime (`#[tokio::test(flavor = "multi_thread")]`, tasks that share one client): the attempts are played in the order in which the sends reach it, and its waits are then in real time, since only a current-thread runtime can pause the clock.

## Retry on virtual time

Suppose an API says: "a `5xx` on a `GET` may be retried at most 4 more times, after 1, 2, 4 and 8 seconds". The author writes that rule once, as a function beside the description, and a test checks it, including the time of each attempt:

```rust
use concord::Json;
use concord_testkit::Script;
use std::time::Duration;
use tokio::time::Instant;

concord::api! {
    pub client Stations {
        base "https://api.test";
        read Json;
        GET list() -> Vec<String>;
        HEAD exists() -> bool { status { 2xx => true, 404 => false } idempotent false; }
    }
}

/// Every 5xx, 5 tries in all, after 1 s, 2 s, 4 s and 8 s.
pub fn retry() -> stations::Retry {
    stations::Retry::none().tries(5).when(|tried| {
        let server_error = tried.status()?.is_server_error();
        server_error.then(|| Duration::from_secs(1 << (tried.number() - 1)))
    })
}

#[tokio::test(start_paused = true)]
async fn the_policy_waits_1_2_4_8_seconds() -> stations::Result<()> {
    let script = Script::new();
    for status in [500, 502, 503, 500] {
        script.answer(status);
    }
    script.answer(200).body("[]");
    let api = Stations::new().with_transport(script.clone()).with_retry(retry());

    let start = Instant::now();
    api.list().await?;
    let sent = script.requests();
    let at: Vec<Duration> = sent.iter().map(|request| request.at() - start).collect();
    let tries: Vec<u32> = sent.iter().map(|request| request.info().number()).collect();
    assert_eq!(at, [0, 1, 3, 7, 15].map(Duration::from_secs)); // waits of 1, 2, 4, 8 s
    assert_eq!(tries, [1, 2, 3, 4, 5]);

    script.answer(503);
    let error = api.exists().await.unwrap_err();   // `idempotent false;`: not retried
    assert_eq!((error.tries(), error.is_status(503)), (1, true));
    Ok(())
}
```

`Retry::none()` allows one attempt and has no table; `.tries(5)` allows five, and then only the rules decide. A wait from `when` is a minimum: the attempt waits for the longest of that wait, the `Retry-After` of the response, and a random part (up to 1 s before attempt 2, then 2, 4, 8 s…, at most 60 s). This rule requests at least that much, so the waits are exact. The method is checked first: `exists` declares `idempotent false;`, so it is not retried, whatever the rule says ([retries](retries.md)).

## A local server

`Server` is a real HTTP/1.1 server on `127.0.0.1`, scripted by the test. It records every request exactly as it arrived: header names with their case and in their order, and a repeated name as many times as it was sent. Use it with Concord's own HTTP client to test exactly what is sent:

```rust
use concord_testkit::Server;

#[tokio::test]
async fn http_does_not_decompress() {
    let server = Server::start().await;
    server
        .on("GET", "/repo/readme")
        .reply(200)
        .header("content-encoding", "gzip")
        .body("as it came");
    let http = concord::Http::with(|builder| builder.no_proxy()).unwrap();

    let text = Files::new("key")
        .with_transport(http)
        .with_base(server.url())
        .readme("repo")
        .await
        .unwrap();

    assert_eq!(text, "as it came");
}
```

`with_base(server.url())` sends every request of the client to the server. `no_proxy()` keeps any proxy configured in the environment out of a local test, because `concord::Http` reads the environment's proxy settings ([the client](calling.md#the-client)). `server.requests()` returns what arrived: `method()`, `target()`, `path()`, `query()`, `header(name)`, `header_all(name)`, `body()`. `server.on(method, path)` scripts the response to the next request with that method and path; several rules for one route respond in the order they were written (a `503`, then a `200`). `.close()`, used instead of a reply, reads the request and closes the connection before sending any byte of a response.

The server has bounds of its own, and rejects a request that exceeds one instead of holding it in memory. A request head is at most 64 KiB, not counting the `\r\n\r\n` that ends it: a longer one is answered `400`, and the request is not recorded. A line of chunked framing (a chunk size, or a trailer) is at most 4 KiB, not counting its `\r\n`, and the trailers together at most 64 KiB, counting the `\r\n` of each: past either bound, the request is recorded with what arrived of its body, `body_state()` is `BodyState::Broken`, and the answer is `400`. A request body is at most 64 MiB (`concord_testkit::server::MAX_REQUEST_BODY`): a larger one, whether its `content-length` says so or its chunks add up to more, is recorded as `BodyState::Broken` (with the chunks that fitted, for a chunked body) and answered `413`. After each of these answers, the server shuts down the writing side of the connection, then reads and discards what the client still sends until the client closes it. No rule is used.

## Where each tool comes from

| Tool | |
|---|---|
| `concord::fake`, `concord::reply`, `concord::reply_with` | `concord-api`, in every build. |
| `Script`, `Server` | `concord-testkit`, a dev-dependency. Its documentation will be on docs.rs once it is published; until then, run `cargo doc -p concord-testkit --open`. |
| `start_paused = true` | Tokio, with its `test-util` feature, on a current-thread runtime (the default flavor of `#[tokio::test]`). |

No test of Concord calls a real API: every test runs against a fake, a script or a local server.
